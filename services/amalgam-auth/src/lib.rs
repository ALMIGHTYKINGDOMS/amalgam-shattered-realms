//! Amalgam account and authentication service.
//!
//! The service speaks the same HTTP JSON protocol as the Veloren auth server
//! the game client and server already use:
//!
//! - `POST /register` (`username`, client password prehash)
//! - `POST /generate_token` (`username`, client password prehash) -> token
//! - `POST /verify` (token) -> UUID
//! - `POST /username_to_uuid` (username) -> UUID
//! - `POST /uuid_to_username` (UUID) -> username
//!
//! It also serves a small server-rendered account portal at `/account/`
//! (register, sign in, change password, sign out, delete account).
//!
//! Passwords arrive from the game client already prehashed with the shared
//! client-side `net_prehash`. The service hashes that value again with its own
//! random salt before storage, so the database never holds a value that can be
//! replayed to the API.

pub mod http;
pub mod portal;
pub mod store;

/// Default address the service listens on when no configuration is given.
pub const DEFAULT_BIND: &str = "127.0.0.1:8081";
/// Default SQLite database path, relative to the working directory.
pub const DEFAULT_DB_PATH: &str = "userdata/auth/auth.sqlite";
/// Default lifetime of a game login token, in seconds (30 days).
pub const DEFAULT_TOKEN_SECS: i64 = 30 * 24 * 60 * 60;
/// Lifetime of a browser account session, in seconds (14 days).
pub const SESSION_SECS: i64 = 14 * 24 * 60 * 60;
