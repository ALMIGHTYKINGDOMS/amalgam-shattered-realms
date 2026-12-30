//! SQLite-backed account store for the Amalgam auth service.

use argon2::{Config, Variant};
use chrono::Utc;
use rand::{RngCore, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    path::Path,
    sync::{Mutex, MutexGuard},
};
use subtle::ConstantTimeEq;
use uuid::Uuid;

/// Minimum username length.
pub const MIN_USERNAME_LEN: usize = 3;
/// Maximum username length. Matches the client's maximum player alias length.
pub const MAX_USERNAME_LEN: usize = 32;
/// Minimum browser password length before prehashing.
pub const MIN_PASSWORD_LEN: usize = 8;
/// Maximum browser password length (bytes) accepted by the portal.
pub const MAX_PASSWORD_LEN: usize = 128;
/// Length of the hex-encoded client password prehash.
pub const PREHASH_LEN: usize = 64;

/// Client-side password prehash.
///
/// This MUST stay byte-identical to the game client's `net_prehash` (authc):
/// Argon2i, time cost 3, memory cost 4096 KiB, salt = FXHash64 of the password
/// as little-endian bytes, 32-byte output, lowercase hex.
pub fn prehash_password(password: &str) -> String {
    let salt = fxhash::hash64(password);
    let config = Config {
        variant: Variant::Argon2i,
        time_cost: 3,
        mem_cost: 4096,
        ..Default::default()
    };
    let bytes = argon2::hash_raw(password.as_bytes(), &salt.to_le_bytes(), &config)
        .expect("argon2 prehash of a bounded password cannot fail");
    hex::encode(bytes)
}

/// Server-side password hash (Argon2id over the client prehash, random salt).
fn hash_secret(prehash: &str) -> String {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let config = Config {
        variant: Variant::Argon2id,
        time_cost: 3,
        mem_cost: 19_456,
        hash_length: 32,
        ..Default::default()
    };
    let hash = argon2::hash_raw(prehash.as_bytes(), &salt, &config)
        .expect("argon2id hashing of a bounded prehash cannot fail");
    format!("argon2id${}${}", hex::encode(salt), hex::encode(hash))
}

fn verify_secret(prehash: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let (Some("argon2id"), Some(salt_hex), Some(hash_hex), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(salt), Ok(expected)) = (hex::decode(salt_hex), hex::decode(hash_hex)) else {
        return false;
    };
    let config = Config {
        variant: Variant::Argon2id,
        time_cost: 3,
        mem_cost: 19_456,
        hash_length: 32,
        ..Default::default()
    };
    match argon2::hash_raw(prehash.as_bytes(), &salt, &config) {
        Ok(actual) => bool::from(actual.ct_eq(&expected)),
        Err(_) => false,
    }
}

fn random_token_u64() -> u64 {
    loop {
        let value = OsRng.next_u64();
        if value != 0 {
            return value;
        }
    }
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

fn sha256_hex(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    hex::encode(digest)
}

/// Errors returned by the account store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    UsernameTooShort,
    UsernameTooLong,
    UsernameInvalidChars,
    PasswordTooShort,
    PasswordTooLong,
    InvalidPrehash,
    UsernameTaken,
    InvalidCredentials,
    InvalidToken,
    NotFound,
    Database(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::UsernameTooShort => {
                write!(
                    f,
                    "Username must be at least {MIN_USERNAME_LEN} characters long."
                )
            },
            StoreError::UsernameTooLong => {
                write!(
                    f,
                    "Username must be at most {MAX_USERNAME_LEN} characters long."
                )
            },
            StoreError::UsernameInvalidChars => write!(
                f,
                "Username may only contain letters, digits, '_' and '-', and must start with a \
                 letter or digit."
            ),
            StoreError::PasswordTooShort => {
                write!(
                    f,
                    "Password must be at least {MIN_PASSWORD_LEN} characters long."
                )
            },
            StoreError::PasswordTooLong => {
                write!(
                    f,
                    "Password must be at most {MAX_PASSWORD_LEN} characters long."
                )
            },
            StoreError::InvalidPrehash => write!(f, "Malformed password value."),
            StoreError::UsernameTaken => write!(f, "That username is already taken."),
            StoreError::InvalidCredentials => write!(f, "Invalid username or password."),
            StoreError::InvalidToken => write!(f, "Invalid or expired token."),
            StoreError::NotFound => write!(f, "No such user."),
            StoreError::Database(message) => write!(f, "Database error: {message}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self { StoreError::Database(error.to_string()) }
}

/// Check a username against the Amalgam account rules.
pub fn validate_username(username: &str) -> Result<(), StoreError> {
    if username.len() < MIN_USERNAME_LEN {
        return Err(StoreError::UsernameTooShort);
    }
    if username.len() > MAX_USERNAME_LEN {
        return Err(StoreError::UsernameTooLong);
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(StoreError::UsernameInvalidChars);
    }
    if !username
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return Err(StoreError::UsernameInvalidChars);
    }
    Ok(())
}

/// Check a plain browser password before it is prehashed.
pub fn validate_new_password(password: &str) -> Result<(), StoreError> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(StoreError::PasswordTooShort);
    }
    if password.len() > MAX_PASSWORD_LEN {
        return Err(StoreError::PasswordTooLong);
    }
    Ok(())
}

/// True when the value looks like a client password prehash.
pub fn is_valid_prehash(value: &str) -> bool {
    value.len() == PREHASH_LEN && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Public information about a live game login token (never the token itself).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenInfo {
    pub created_at: i64,
    pub expires_at: i64,
}

/// A browser account session. `token` is the raw cookie value and is only
/// available right after creation; the database stores its SHA-256 hash.
#[derive(Debug, Clone)]
pub struct NewSession {
    pub token: String,
    pub csrf: String,
    pub expires_at: i64,
}

/// A validated browser account session.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub uuid: Uuid,
    pub username: String,
    pub csrf: String,
    pub expires_at: i64,
}

/// SQLite-backed account, token, and portal session store.
pub struct AuthStore {
    conn: Mutex<Connection>,
}

impl AuthStore {
    /// Open (or create) the database at `path`. Parent directories are created.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| {
                StoreError::Database(format!("cannot create {}: {e}", parent.display()))
            })?;
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// Open a private in-memory database (used by tests).
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
            CREATE TABLE IF NOT EXISTS users (
                uuid TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                username_lower TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                disabled INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS tokens (
                token TEXT PRIMARY KEY,
                uuid TEXT NOT NULL REFERENCES users(uuid) ON DELETE CASCADE,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                revoked INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS tokens_uuid ON tokens(uuid);
            CREATE TABLE IF NOT EXISTS sessions (
                token_hash TEXT PRIMARY KEY,
                uuid TEXT NOT NULL REFERENCES users(uuid) ON DELETE CASCADE,
                csrf TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS sessions_uuid ON sessions(uuid);",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Create a new account with a client password prehash.
    pub fn register(&self, username: &str, prehash: &str) -> Result<Uuid, StoreError> {
        validate_username(username)?;
        if !is_valid_prehash(prehash) {
            return Err(StoreError::InvalidPrehash);
        }
        let password_hash = hash_secret(prehash);
        let uuid = Uuid::new_v4();
        let now = Utc::now().timestamp();
        let conn = self.lock();
        let existing: Option<String> = conn
            .query_row(
                "SELECT uuid FROM users WHERE username_lower = ?1",
                params![username.to_ascii_lowercase()],
                |row| row.get(0),
            )
            .optional()?;
        if existing.is_some() {
            return Err(StoreError::UsernameTaken);
        }
        match conn.execute(
            "INSERT INTO users (uuid, username, username_lower, password_hash, created_at, \
             disabled)
             VALUES (?1, ?2, ?3, ?4, ?5, 0)",
            params![
                uuid.to_string(),
                username,
                username.to_ascii_lowercase(),
                password_hash,
                now
            ],
        ) {
            Ok(_) => Ok(uuid),
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(StoreError::UsernameTaken)
            },
            Err(error) => Err(error.into()),
        }
    }

    fn authenticate(conn: &Connection, username: &str, prehash: &str) -> Result<Uuid, StoreError> {
        if !is_valid_prehash(prehash) {
            return Err(StoreError::InvalidCredentials);
        }
        let record: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT uuid, password_hash, disabled FROM users WHERE username_lower = ?1",
                params![username.to_ascii_lowercase()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        // Always run one hash check so unknown usernames cost about the same as
        // known ones.
        let stored = record
            .as_ref()
            .map(|(_, hash, _)| hash.as_str())
            .unwrap_or("argon2id$0000000000000000$0000000000000000000000000000000000000000000000000000000000000000");
        let ok = verify_secret(prehash, stored);
        match record {
            Some((uuid, _, 0)) if ok => {
                Ok(Uuid::parse_str(&uuid).map_err(|_| StoreError::NotFound)?)
            },
            _ => Err(StoreError::InvalidCredentials),
        }
    }

    /// Check a username and prehash without creating a token (portal login).
    pub fn verify_password(&self, username: &str, prehash: &str) -> Result<Uuid, StoreError> {
        let conn = self.lock();
        Self::authenticate(&conn, username, prehash)
    }

    /// Check credentials and issue a game login token valid for
    /// `lifetime_secs`.
    pub fn sign_in(
        &self,
        username: &str,
        prehash: &str,
        lifetime_secs: i64,
    ) -> Result<u64, StoreError> {
        let conn = self.lock();
        let uuid = Self::authenticate(&conn, username, prehash)?;
        let now = Utc::now().timestamp();
        let expires_at = now.saturating_add(lifetime_secs.max(1));
        conn.execute(
            "DELETE FROM tokens WHERE uuid = ?1 AND (revoked != 0 OR expires_at <= ?2)",
            params![uuid.to_string(), now],
        )?;
        let token = random_token_u64();
        conn.execute(
            "INSERT INTO tokens (token, uuid, created_at, expires_at, revoked)
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![token.to_string(), uuid.to_string(), now, expires_at],
        )?;
        Ok(token)
    }

    /// Validate a game token and return the owning account UUID.
    pub fn validate_token(&self, token: u64) -> Result<Uuid, StoreError> {
        let now = Utc::now().timestamp();
        let conn = self.lock();
        let uuid: Option<String> = conn
            .query_row(
                "SELECT users.uuid FROM tokens
                 JOIN users ON users.uuid = tokens.uuid
                 WHERE tokens.token = ?1 AND tokens.revoked = 0 AND tokens.expires_at > ?2
                   AND users.disabled = 0",
                params![token.to_string(), now],
                |row| row.get(0),
            )
            .optional()?;
        match uuid {
            Some(uuid) => Uuid::parse_str(&uuid).map_err(|_| StoreError::NotFound),
            None => Err(StoreError::InvalidToken),
        }
    }

    /// Look up an account UUID by username (case-insensitive).
    pub fn username_to_uuid(&self, username: &str) -> Result<Uuid, StoreError> {
        let conn = self.lock();
        let uuid: Option<String> = conn
            .query_row(
                "SELECT uuid FROM users WHERE username_lower = ?1 AND disabled = 0",
                params![username.to_ascii_lowercase()],
                |row| row.get(0),
            )
            .optional()?;
        match uuid {
            Some(uuid) => Uuid::parse_str(&uuid).map_err(|_| StoreError::NotFound),
            None => Err(StoreError::NotFound),
        }
    }

    /// Look up a username by account UUID.
    pub fn uuid_to_username(&self, uuid: Uuid) -> Result<String, StoreError> {
        let conn = self.lock();
        conn.query_row(
            "SELECT username FROM users WHERE uuid = ?1 AND disabled = 0",
            params![uuid.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(StoreError::NotFound)
    }

    /// Replace the password (client prehash) and sign out every session.
    pub fn set_password(&self, uuid: Uuid, new_prehash: &str) -> Result<(), StoreError> {
        if !is_valid_prehash(new_prehash) {
            return Err(StoreError::InvalidPrehash);
        }
        let password_hash = hash_secret(new_prehash);
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE users SET password_hash = ?1 WHERE uuid = ?2",
            params![password_hash, uuid.to_string()],
        )?;
        if changed == 0 {
            return Err(StoreError::NotFound);
        }
        tx.execute("UPDATE tokens SET revoked = 1 WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        tx.execute("DELETE FROM sessions WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        tx.commit()?;
        Ok(())
    }

    /// Operator helper: set a new password by username (CLI reset).
    pub fn reset_password_by_username(
        &self,
        username: &str,
        new_prehash: &str,
    ) -> Result<(), StoreError> {
        let uuid = self.username_to_uuid(username)?;
        self.set_password(uuid, new_prehash)
    }

    /// Delete an account with its tokens and browser sessions.
    pub fn delete_account(&self, uuid: Uuid) -> Result<(), StoreError> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tokens WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        tx.execute("DELETE FROM sessions WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        let removed = tx.execute("DELETE FROM users WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        tx.commit()?;
        if removed == 0 {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    /// Create a browser account session and return the raw cookie token once.
    pub fn create_session(&self, uuid: Uuid, lifetime_secs: i64) -> Result<NewSession, StoreError> {
        let raw = random_hex(32);
        let csrf = random_hex(16);
        let now = Utc::now().timestamp();
        let expires_at = now.saturating_add(lifetime_secs.max(1));
        let hash = sha256_hex(&raw);
        let conn = self.lock();
        conn.execute(
            "DELETE FROM sessions WHERE uuid = ?1 AND expires_at <= ?2",
            params![uuid.to_string(), now],
        )?;
        conn.execute(
            "INSERT INTO sessions (token_hash, uuid, csrf, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![hash, uuid.to_string(), csrf, now, expires_at],
        )?;
        Ok(NewSession {
            token: raw,
            csrf,
            expires_at,
        })
    }

    /// Look up a browser session by raw cookie token.
    pub fn session(&self, raw_token: &str) -> Result<Option<SessionInfo>, StoreError> {
        let now = Utc::now().timestamp();
        let hash = sha256_hex(raw_token);
        let conn = self.lock();
        let row: Option<(String, String, String, i64)> = conn
            .query_row(
                "SELECT users.uuid, users.username, sessions.csrf, sessions.expires_at
                 FROM sessions JOIN users ON users.uuid = sessions.uuid
                 WHERE sessions.token_hash = ?1 AND sessions.expires_at > ?2 AND users.disabled = 0",
                params![hash, now],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        match row {
            Some((uuid, username, csrf, expires_at)) => Ok(Some(SessionInfo {
                uuid: Uuid::parse_str(&uuid).map_err(|_| StoreError::NotFound)?,
                username,
                csrf,
                expires_at,
            })),
            None => Ok(None),
        }
    }

    /// Remove one browser session.
    pub fn delete_session(&self, raw_token: &str) -> Result<(), StoreError> {
        let conn = self.lock();
        conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![
            sha256_hex(raw_token)
        ])?;
        Ok(())
    }

    /// Revoke every game token of an account (browser sessions stay).
    pub fn revoke_tokens(&self, uuid: Uuid) -> Result<(), StoreError> {
        let conn = self.lock();
        conn.execute("UPDATE tokens SET revoked = 1 WHERE uuid = ?1", params![
            uuid.to_string()
        ])?;
        Ok(())
    }

    /// List live game tokens of an account (newest first), without secrets.
    pub fn list_tokens(&self, uuid: Uuid) -> Result<Vec<TokenInfo>, StoreError> {
        let now = Utc::now().timestamp();
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT created_at, expires_at FROM tokens
             WHERE uuid = ?1 AND revoked = 0 AND expires_at > ?2
             ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![uuid.to_string(), now], |row| {
                Ok(TokenInfo {
                    created_at: row.get(0)?,
                    expires_at: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "correct horse battery";

    fn store() -> AuthStore { AuthStore::open_in_memory().expect("in-memory store") }

    #[test]
    fn prehash_is_stable_hex_and_client_shaped() {
        let first = prehash_password(PASSWORD);
        let second = prehash_password(PASSWORD);
        assert_eq!(first, second);
        assert!(is_valid_prehash(&first));
        assert_ne!(first, prehash_password("another password"));
        // Argon2i with a fixed salt is deterministic, so pin one vector so an
        // accidental change to the client prehash breaks this test.
        assert_eq!(
            first,
            "fe2dbb42a8a37f8ffc5b8091bf16d31c4400f697ac696d74c82de141f2347a98"
        );
    }

    #[test]
    fn validates_usernames_and_passwords() {
        assert!(validate_username("player_one").is_ok());
        assert!(validate_username("Player-2").is_ok());
        assert_eq!(validate_username("ab"), Err(StoreError::UsernameTooShort));
        assert_eq!(
            validate_username("_bad"),
            Err(StoreError::UsernameInvalidChars)
        );
        assert_eq!(
            validate_username("bad name"),
            Err(StoreError::UsernameInvalidChars)
        );
        assert_eq!(
            validate_username(&"a".repeat(33)),
            Err(StoreError::UsernameTooLong)
        );
        assert_eq!(
            validate_new_password("short"),
            Err(StoreError::PasswordTooShort)
        );
        assert!(validate_new_password("long enough").is_ok());
    }

    #[test]
    fn register_sign_in_and_validate() {
        let store = store();
        let prehash = prehash_password(PASSWORD);
        let uuid = store.register("explorer", &prehash).expect("register");
        let token = store.sign_in("Explorer", &prehash, 3600).expect("sign in");
        assert_eq!(store.validate_token(token).unwrap(), uuid);
        assert_eq!(store.username_to_uuid("EXPLORER").unwrap(), uuid);
        assert_eq!(store.uuid_to_username(uuid).unwrap(), "explorer");
        assert!(
            store
                .sign_in("explorer", &prehash_password("wrong password"), 3600)
                .is_err()
        );
        assert_eq!(
            store.validate_token(token + 1),
            Err(StoreError::InvalidToken)
        );
    }

    #[test]
    fn rejects_duplicate_usernames_case_insensitively_and_bad_prehash() {
        let store = store();
        let prehash = prehash_password(PASSWORD);
        store.register("dupe", &prehash).unwrap();
        assert_eq!(
            store.register("Dupe", &prehash),
            Err(StoreError::UsernameTaken)
        );
        assert_eq!(
            store.register("other", "not-a-prehash"),
            Err(StoreError::InvalidPrehash)
        );
    }

    #[test]
    fn expired_tokens_do_not_validate() {
        let store = store();
        let prehash = prehash_password(PASSWORD);
        let uuid = store.register("sleeper", &prehash).unwrap();
        assert!(store.sign_in("sleeper", &prehash, 1).is_ok());
        // Lifetime is clamped to at least one second; expire it directly.
        {
            let conn = store.lock();
            conn.execute("UPDATE tokens SET expires_at = 1 WHERE uuid = ?1", params![
                uuid.to_string()
            ])
            .unwrap();
        }
        let token_row: String = store
            .lock()
            .query_row("SELECT token FROM tokens LIMIT 1", [], |row| row.get(0))
            .unwrap();
        let token: u64 = token_row.parse().unwrap();
        assert_eq!(store.validate_token(token), Err(StoreError::InvalidToken));
    }

    #[test]
    fn password_change_and_delete_sign_out_everything() {
        let store = store();
        let prehash = prehash_password(PASSWORD);
        let uuid = store.register("smith", &prehash).unwrap();
        let token = store.sign_in("smith", &prehash, 3600).unwrap();
        let session = store.create_session(uuid, 3600).unwrap();
        assert!(store.session(&session.token).unwrap().is_some());

        let new_prehash = prehash_password("a brand new password");
        store.set_password(uuid, &new_prehash).unwrap();
        assert_eq!(store.validate_token(token), Err(StoreError::InvalidToken));
        assert!(store.session(&session.token).unwrap().is_none());
        assert!(store.sign_in("smith", &prehash, 3600).is_err());
        let token2 = store.sign_in("smith", &new_prehash, 3600).unwrap();
        assert_eq!(store.validate_token(token2).unwrap(), uuid);

        store.delete_account(uuid).unwrap();
        assert_eq!(store.validate_token(token2), Err(StoreError::InvalidToken));
        assert_eq!(store.username_to_uuid("smith"), Err(StoreError::NotFound));
    }

    #[test]
    fn sessions_and_token_listing() {
        let store = store();
        let prehash = prehash_password(PASSWORD);
        let uuid = store.register("runner", &prehash).unwrap();
        store.sign_in("runner", &prehash, 3600).unwrap();
        store.sign_in("runner", &prehash, 3600).unwrap();
        assert_eq!(store.list_tokens(uuid).unwrap().len(), 2);
        store.revoke_tokens(uuid).unwrap();
        assert!(store.list_tokens(uuid).unwrap().is_empty());

        let session = store.create_session(uuid, 3600).unwrap();
        let info = store
            .session(&session.token)
            .unwrap()
            .expect("session exists");
        assert_eq!(info.username, "runner");
        assert_eq!(info.csrf, session.csrf);
        assert!(store.session("unknown-token").unwrap().is_none());
        store.delete_session(&session.token).unwrap();
        assert!(store.session(&session.token).unwrap().is_none());
    }
}
