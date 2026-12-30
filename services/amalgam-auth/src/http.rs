//! Minimal HTTP/1.1 server for the Amalgam auth API and account portal.
//!
//! One request is handled per connection and the connection is closed after
//! the response. The service is small enough for an alpha deployment and is
//! meant to sit behind a TLS reverse proxy (Caddy, nginx) in production.

use crate::{
    portal,
    store::{
        AuthStore, MAX_PASSWORD_LEN, SessionInfo, StoreError, is_valid_prehash, prehash_password,
        validate_new_password, validate_username,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{IpAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use uuid::Uuid;

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 32 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(15);
const LOGIN_MAX_FAILURES: usize = 10;
const LOGIN_WINDOW: Duration = Duration::from_secs(10 * 60);
const REGISTER_MAX_ATTEMPTS: usize = 20;
const REGISTER_WINDOW: Duration = Duration::from_secs(60 * 60);

/// Runtime configuration of the HTTP service.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    /// Lifetime of a game login token in seconds.
    pub token_secs: i64,
    /// Lifetime of a browser session in seconds.
    pub session_secs: i64,
    /// Add `Secure` to the session cookie. Keep this on except for plain-HTTP
    /// localhost testing.
    pub secure_cookies: bool,
    /// Trust the first `X-Forwarded-For` entry for rate limiting (only behind
    /// a reverse proxy that sets it).
    pub trust_proxy: bool,
    /// Allow new accounts through the API and the portal.
    pub allow_registration: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            token_secs: crate::DEFAULT_TOKEN_SECS,
            session_secs: crate::SESSION_SECS,
            secure_cookies: true,
            trust_proxy: false,
            allow_registration: true,
        }
    }
}

/// Sliding-window attempt limiter keyed by client address.
pub struct RateLimiter {
    entries: Mutex<HashMap<String, Vec<Instant>>>,
    max: usize,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            max,
            window,
        }
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<Instant>>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn prune(&self, entries: &mut Vec<Instant>) {
        let now = Instant::now();
        entries.retain(|time| now.duration_since(*time) < self.window);
    }

    /// True when the key has used up its allowed attempts in the window.
    pub fn is_limited(&self, key: &str) -> bool {
        let mut all = self.locked();
        let Some(entries) = all.get_mut(key) else {
            return false;
        };
        self.prune(entries);
        let limited = entries.len() >= self.max;
        if entries.is_empty() {
            all.remove(key);
        }
        limited
    }

    /// Record one attempt for the key.
    pub fn record(&self, key: &str) {
        let mut all = self.locked();
        let entries = all.entry(key.to_owned()).or_default();
        entries.push(Instant::now());
        self.prune(entries);
    }

    /// Check the limit and record an attempt when it is allowed.
    pub fn check_and_record(&self, key: &str) -> bool {
        if self.is_limited(key) {
            return false;
        }
        self.record(key);
        true
    }

    /// Forget the attempts of a key (for example after a successful sign-in).
    pub fn clear(&self, key: &str) { self.locked().remove(key); }
}

/// Shared application state.
pub struct App {
    store: Arc<AuthStore>,
    config: ServerConfig,
    login_limiter: RateLimiter,
    register_limiter: RateLimiter,
}

impl App {
    pub fn new(store: Arc<AuthStore>, config: ServerConfig) -> Self {
        Self {
            store,
            config,
            login_limiter: RateLimiter::new(LOGIN_MAX_FAILURES, LOGIN_WINDOW),
            register_limiter: RateLimiter::new(REGISTER_MAX_ATTEMPTS, REGISTER_WINDOW),
        }
    }

    pub fn config(&self) -> &ServerConfig { &self.config }

    pub fn store(&self) -> &Arc<AuthStore> { &self.store }
}

/// Start the accept loop on a bound listener. Returns the accept thread.
pub fn serve(listener: TcpListener, app: Arc<App>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("amalgam-auth-http".to_owned())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let app = Arc::clone(&app);
                        let spawned = std::thread::Builder::new()
                            .name("amalgam-auth-conn".to_owned())
                            .spawn(move || {
                                if let Err(error) = handle_connection(stream, &app) {
                                    eprintln!("amalgam-auth: connection error: {error}");
                                }
                            });
                        if let Err(error) = spawned {
                            eprintln!("amalgam-auth: cannot spawn worker: {error}");
                        }
                    },
                    Err(error) => {
                        eprintln!("amalgam-auth: accept error: {error}");
                        std::thread::sleep(Duration::from_millis(50));
                    },
                }
            }
        })
}

#[derive(Debug)]
struct Request {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: vec![
                ("Content-Type".to_owned(), content_type.to_owned()),
                ("Connection".to_owned(), "close".to_owned()),
                ("X-Content-Type-Options".to_owned(), "nosniff".to_owned()),
                ("Referrer-Policy".to_owned(), "no-referrer".to_owned()),
                (
                    "Content-Security-Policy".to_owned(),
                    "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri \
                     'none'; frame-ancestors 'none'"
                        .to_owned(),
                ),
                ("Cache-Control".to_owned(), "no-store".to_owned()),
            ],
            body: body.into(),
        }
    }

    fn text(status: u16, body: &str) -> Self {
        Self::new(
            status,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
    }

    fn html(status: u16, body: String) -> Self {
        Self::new(status, "text/html; charset=utf-8", body.into_bytes())
    }

    fn json<T: Serialize>(status: u16, value: &T) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Self::new(status, "application/json", body),
            Err(_) => Self::text(500, "internal error"),
        }
    }

    fn redirect(location: &str) -> Self {
        Self::new(303, "text/plain; charset=utf-8", Vec::new()).with_header("Location", location)
    }

    fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    fn write_to(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Length: {}\r\n",
            self.status,
            reason_phrase(self.status),
            self.body.len()
        );
        for (name, value) in &self.headers {
            head.push_str(name);
            head.push_str(": ");
            head.push_str(value);
            head.push_str("\r\n");
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.write_all(&self.body)?;
        stream.flush()
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        _ => "Unknown",
    }
}

fn invalid_data(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(position) = find_bytes(&buf, b"\r\n\r\n") {
            break position;
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err(invalid_data("request header too large"));
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            if buf.is_empty() {
                return Ok(None);
            }
            return Err(invalid_data("connection closed inside the request header"));
        }
        buf.extend_from_slice(&chunk[..read]);
    };

    let head = std::str::from_utf8(&buf[..header_end])
        .map_err(|_| invalid_data("request header is not UTF-8"))?;
    let mut lines = head.split("\r\n");
    let request_line = lines
        .next()
        .ok_or_else(|| invalid_data("missing request line"))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or_else(|| invalid_data("missing method"))?;
    let target = parts.next().ok_or_else(|| invalid_data("missing target"))?;
    let version = parts
        .next()
        .ok_or_else(|| invalid_data("missing version"))?;
    if !version.starts_with("HTTP/1.") {
        return Err(invalid_data("unsupported HTTP version"));
    }
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| invalid_data("malformed header"))?;
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }
    if headers.contains_key("transfer-encoding") {
        return Err(invalid_data("chunked request bodies are not supported"));
    }
    let content_length = match headers.get("content-length") {
        Some(value) => value
            .parse::<usize>()
            .map_err(|_| invalid_data("invalid Content-Length"))?,
        None => 0,
    };
    if content_length > MAX_BODY_BYTES {
        return Err(invalid_data("request body too large"));
    }
    let mut body = buf[header_end + 4..].to_vec();
    if body.len() < content_length {
        let already = body.len();
        body.resize(content_length, 0);
        stream.read_exact(&mut body[already..])?;
    }
    body.truncate(content_length);

    let (raw_path, query) = target.split_once('?').unwrap_or((target, ""));
    if !raw_path.starts_with('/') {
        return Err(invalid_data("target must be an absolute path"));
    }
    let path = if raw_path.len() > 1 {
        raw_path.trim_end_matches('/').to_owned()
    } else {
        raw_path.to_owned()
    };

    Ok(Some(Request {
        method: method.to_ascii_uppercase(),
        path,
        query: query.to_owned(),
        headers,
        body,
    }))
}

fn handle_connection(mut stream: TcpStream, app: &App) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let peer = stream.peer_addr().ok().map(|addr| addr.ip());
    let request = match read_request(&mut stream) {
        Ok(Some(request)) => request,
        Ok(None) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            let response = Response::text(400, "bad request");
            response.write_to(&mut stream)?;
            return Ok(());
        },
        Err(error) => return Err(error),
    };
    let response = route(app, &request, peer);
    response.write_to(&mut stream)
}

fn route(app: &App, req: &Request, peer: Option<IpAddr>) -> Response {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/health") => Response::text(200, "ok"),

        ("POST", "/register") => api_register(app, req, peer),
        ("POST", "/generate_token") => api_generate_token(app, req, peer),
        ("POST", "/verify") => api_verify(app, req),
        ("POST", "/username_to_uuid") => api_username_to_uuid(app, req),
        ("POST", "/uuid_to_username") => api_uuid_to_username(app, req),

        ("GET", "/") => Response::redirect("/account/"),
        ("GET", "/account") => portal_home(app, req),
        ("GET", "/account/login") => portal_login_get(app, req),
        ("POST", "/account/login") => portal_login_post(app, req, peer),
        ("POST", "/account/logout") => portal_logout(app, req),
        ("GET", "/account/register") => portal_register_get(app, req),
        ("POST", "/account/register") => portal_register_post(app, req, peer),
        ("POST", "/account/password") => portal_password(app, req),
        ("POST", "/account/sessions/revoke-all") => portal_revoke_all(app, req),
        ("POST", "/account/delete") => portal_delete(app, req),

        _ if is_known_path(req.path.as_str()) => Response::text(405, "method not allowed"),
        _ => Response::text(404, "not found"),
    }
}

fn is_known_path(path: &str) -> bool {
    matches!(
        path,
        "/health"
            | "/register"
            | "/generate_token"
            | "/verify"
            | "/username_to_uuid"
            | "/uuid_to_username"
            | "/account"
            | "/account/login"
            | "/account/logout"
            | "/account/register"
            | "/account/password"
            | "/account/sessions/revoke-all"
            | "/account/delete"
    )
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn json_body<T: serde::de::DeserializeOwned>(req: &Request) -> Option<T> {
    serde_json::from_slice(&req.body).ok()
}

fn internal_error(error: StoreError) -> Response {
    eprintln!("amalgam-auth: internal error: {error}");
    Response::text(500, "internal error")
}

fn client_key(app: &App, req: &Request, peer: Option<IpAddr>) -> String {
    if app.config.trust_proxy
        && let Some(forwarded) = req.headers.get("x-forwarded-for")
        && let Some(first) = forwarded.split(',').next()
    {
        let first = first.trim();
        if !first.is_empty() {
            return first.to_owned();
        }
    }
    peer.map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn same_origin(req: &Request) -> bool {
    let Some(origin) = req.headers.get("origin") else {
        return true;
    };
    let Some(host) = req.headers.get("host") else {
        return false;
    };
    let Some((_, origin_host)) = origin.split_once("://") else {
        return false;
    };
    !origin_host.is_empty() && origin_host.eq_ignore_ascii_case(host)
}

fn percent_decode(input: &str) -> Result<String, ()> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            },
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err(());
                }
                let high = (bytes[index + 1] as char).to_digit(16).ok_or(())?;
                let low = (bytes[index + 2] as char).to_digit(16).ok_or(())?;
                out.push((high * 16 + low) as u8);
                index += 3;
            },
            byte => {
                out.push(byte);
                index += 1;
            },
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

fn parse_form(body: &[u8]) -> Result<HashMap<String, String>, ()> {
    let text = std::str::from_utf8(body).map_err(|_| ())?;
    let mut form = HashMap::new();
    for pair in text.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        form.insert(percent_decode(key)?, percent_decode(value)?);
    }
    Ok(form)
}

fn form_text(form: &HashMap<String, String>, key: &str) -> String {
    form.get(key).cloned().unwrap_or_default()
}

fn query_param(req: &Request, name: &str) -> Option<String> {
    for pair in req.query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if percent_decode(key).ok().as_deref() == Some(name) {
            return percent_decode(value).ok();
        }
    }
    None
}

fn cookie_value(req: &Request, name: &str) -> Option<String> {
    let header = req.headers.get("cookie")?;
    for part in header.split(';') {
        if let Some((key, value)) = part.trim().split_once('=')
            && key.trim() == name
        {
            return Some(value.trim().to_owned());
        }
    }
    None
}

fn set_cookie(app: &App, raw_token: &str) -> String {
    let mut value = format!(
        "amalgam_session={raw_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        app.config.session_secs
    );
    if app.config.secure_cookies {
        value.push_str("; Secure");
    }
    value
}

fn clear_cookie(app: &App) -> String {
    let mut value = "amalgam_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0".to_owned();
    if app.config.secure_cookies {
        value.push_str("; Secure");
    }
    value
}

fn csrf_ok(session: &SessionInfo, form: &HashMap<String, String>) -> bool {
    let Some(csrf) = form.get("csrf") else {
        return false;
    };
    bool::from(session.csrf.as_bytes().ct_eq(csrf.as_bytes()))
}

fn bad_form_page(app: &App, error: &str) -> Response {
    Response::html(
        400,
        portal::login_page(Some(error), None, app.config.allow_registration),
    )
}

// ---------------------------------------------------------------------------
// Game API (Veloren-compatible JSON)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct CredentialsPayload {
    username: String,
    password: String,
}

#[derive(Serialize, Deserialize)]
struct TokenValue {
    unique: u64,
}

#[derive(Serialize)]
struct SignInResponse {
    token: TokenValue,
}

#[derive(Deserialize)]
struct VerifyPayload {
    token: TokenValue,
}

#[derive(Serialize)]
struct UuidResponse {
    uuid: Uuid,
}

#[derive(Deserialize)]
struct UsernamePayload {
    username: String,
}

#[derive(Serialize)]
struct UsernameResponse {
    username: String,
}

#[derive(Deserialize)]
struct UuidPayload {
    uuid: Uuid,
}

fn api_register(app: &App, req: &Request, peer: Option<IpAddr>) -> Response {
    if !app.config.allow_registration {
        return Response::text(403, "registration is closed");
    }
    let key = client_key(app, req, peer);
    if !app.register_limiter.check_and_record(&key) {
        return Response::text(429, "too many registration attempts; try again later");
    }
    let Some(payload) = json_body::<CredentialsPayload>(req) else {
        return Response::text(400, "invalid request");
    };
    match app.store.register(&payload.username, &payload.password) {
        Ok(_) => Response::text(200, "ok"),
        Err(error @ StoreError::UsernameTaken) => Response::text(409, &error.to_string()),
        Err(
            error @ (StoreError::UsernameTooShort
            | StoreError::UsernameTooLong
            | StoreError::UsernameInvalidChars
            | StoreError::InvalidPrehash),
        ) => Response::text(400, &error.to_string()),
        Err(error) => internal_error(error),
    }
}

fn api_generate_token(app: &App, req: &Request, peer: Option<IpAddr>) -> Response {
    let key = client_key(app, req, peer);
    if app.login_limiter.is_limited(&key) {
        return Response::text(429, "too many sign-in attempts; try again later");
    }
    let Some(payload) = json_body::<CredentialsPayload>(req) else {
        return Response::text(400, "invalid request");
    };
    if !is_valid_prehash(&payload.password) {
        app.login_limiter.record(&key);
        return Response::text(401, "invalid username or password");
    }
    match app
        .store
        .sign_in(&payload.username, &payload.password, app.config.token_secs)
    {
        Ok(token) => {
            app.login_limiter.clear(&key);
            Response::json(200, &SignInResponse {
                token: TokenValue { unique: token },
            })
        },
        Err(StoreError::InvalidCredentials) => {
            app.login_limiter.record(&key);
            Response::text(401, "invalid username or password")
        },
        Err(StoreError::Database(message)) => {
            eprintln!("amalgam-auth: sign-in database error: {message}");
            Response::text(500, "internal error")
        },
        Err(_) => Response::text(400, "invalid request"),
    }
}

fn api_verify(app: &App, req: &Request) -> Response {
    let Some(payload) = json_body::<VerifyPayload>(req) else {
        return Response::text(400, "invalid request");
    };
    match app.store.validate_token(payload.token.unique) {
        Ok(uuid) => Response::json(200, &UuidResponse { uuid }),
        Err(StoreError::InvalidToken) => Response::text(401, "invalid or expired token"),
        Err(error) => internal_error(error),
    }
}

fn api_username_to_uuid(app: &App, req: &Request) -> Response {
    let Some(payload) = json_body::<UsernamePayload>(req) else {
        return Response::text(400, "invalid request");
    };
    match app.store.username_to_uuid(&payload.username) {
        Ok(uuid) => Response::json(200, &UuidResponse { uuid }),
        Err(StoreError::NotFound) => Response::text(404, "unknown username"),
        Err(error) => internal_error(error),
    }
}

fn api_uuid_to_username(app: &App, req: &Request) -> Response {
    let Some(payload) = json_body::<UuidPayload>(req) else {
        return Response::text(400, "invalid request");
    };
    match app.store.uuid_to_username(payload.uuid) {
        Ok(username) => Response::json(200, &UsernameResponse { username }),
        Err(StoreError::NotFound) => Response::text(404, "unknown user"),
        Err(error) => internal_error(error),
    }
}

// ---------------------------------------------------------------------------
// Account portal
// ---------------------------------------------------------------------------

fn current_session(app: &App, req: &Request) -> Option<(String, SessionInfo)> {
    let raw = cookie_value(req, "amalgam_session")?;
    match app.store.session(&raw) {
        Ok(Some(session)) => Some((raw, session)),
        Ok(None) => None,
        Err(error) => {
            eprintln!("amalgam-auth: session lookup error: {error}");
            None
        },
    }
}

fn portal_home(app: &App, req: &Request) -> Response {
    let Some((_, session)) = current_session(app, req) else {
        return Response::redirect("/account/login");
    };
    let tokens = match app.store.list_tokens(session.uuid) {
        Ok(tokens) => tokens,
        Err(error) => return internal_error(error),
    };
    let notice = portal::notice_message(query_param(req, "notice").as_deref());
    Response::html(
        200,
        portal::account_page(
            &session.username,
            &session.uuid.to_string(),
            &session.csrf,
            &tokens,
            notice,
            None,
        ),
    )
}

fn portal_login_get(app: &App, req: &Request) -> Response {
    if current_session(app, req).is_some() {
        return Response::redirect("/account/");
    }
    let notice = portal::notice_message(query_param(req, "notice").as_deref());
    Response::html(
        200,
        portal::login_page(None, notice, app.config.allow_registration),
    )
}

fn portal_login_post(app: &App, req: &Request, peer: Option<IpAddr>) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let allow_registration = app.config.allow_registration;
    let key = client_key(app, req, peer);
    if app.login_limiter.is_limited(&key) {
        return Response::html(
            429,
            portal::login_page(
                Some("Too many sign-in attempts. Wait a few minutes and try again."),
                None,
                allow_registration,
            ),
        );
    }
    let Ok(form) = parse_form(&req.body) else {
        return bad_form_page(app, "Invalid form data.");
    };
    let username = form_text(&form, "username").trim().to_owned();
    let password = form_text(&form, "password");
    if username.is_empty() || password.is_empty() || password.len() > MAX_PASSWORD_LEN {
        app.login_limiter.record(&key);
        return Response::html(
            401,
            portal::login_page(
                Some("Invalid username or password."),
                None,
                allow_registration,
            ),
        );
    }
    let prehash = prehash_password(&password);
    match app.store.verify_password(&username, &prehash) {
        Ok(uuid) => {
            app.login_limiter.clear(&key);
            match app.store.create_session(uuid, app.config.session_secs) {
                Ok(session) => Response::redirect("/account/")
                    .with_header("Set-Cookie", set_cookie(app, &session.token)),
                Err(error) => internal_error(error),
            }
        },
        Err(StoreError::InvalidCredentials) => {
            app.login_limiter.record(&key);
            Response::html(
                401,
                portal::login_page(
                    Some("Invalid username or password."),
                    None,
                    allow_registration,
                ),
            )
        },
        Err(StoreError::Database(message)) => {
            eprintln!("amalgam-auth: portal sign-in database error: {message}");
            Response::text(500, "internal error")
        },
        Err(error) => Response::html(
            400,
            portal::login_page(Some(&error.to_string()), None, allow_registration),
        ),
    }
}

fn portal_logout(app: &App, req: &Request) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let Some((raw, session)) = current_session(app, req) else {
        return Response::redirect("/account/login").with_header("Set-Cookie", clear_cookie(app));
    };
    let Ok(form) = parse_form(&req.body) else {
        return Response::text(400, "invalid form");
    };
    if !csrf_ok(&session, &form) {
        return Response::text(
            403,
            "invalid or missing form token; reload the page and try again",
        );
    }
    if let Err(error) = app.store.delete_session(&raw) {
        return internal_error(error);
    }
    Response::redirect("/account/login").with_header("Set-Cookie", clear_cookie(app))
}

fn portal_register_get(app: &App, req: &Request) -> Response {
    if current_session(app, req).is_some() {
        return Response::redirect("/account/");
    }
    Response::html(
        200,
        portal::register_page(None, app.config.allow_registration),
    )
}

fn portal_register_post(app: &App, req: &Request, peer: Option<IpAddr>) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let open = app.config.allow_registration;
    if !open {
        return Response::html(403, portal::register_page(None, false));
    }
    let key = client_key(app, req, peer);
    if !app.register_limiter.check_and_record(&key) {
        return Response::html(
            429,
            portal::register_page(
                Some("Too many sign-up attempts. Wait a while and try again."),
                open,
            ),
        );
    }
    let Ok(form) = parse_form(&req.body) else {
        return Response::html(400, portal::register_page(Some("Invalid form data."), open));
    };
    let username = form_text(&form, "username").trim().to_owned();
    let password = form_text(&form, "password");
    let confirm = form_text(&form, "confirm");
    if password != confirm {
        return Response::html(
            400,
            portal::register_page(Some("Passwords do not match."), open),
        );
    }
    if let Err(error) = validate_username(&username) {
        return Response::html(400, portal::register_page(Some(&error.to_string()), open));
    }
    if let Err(error) = validate_new_password(&password) {
        return Response::html(400, portal::register_page(Some(&error.to_string()), open));
    }
    let prehash = prehash_password(&password);
    match app.store.register(&username, &prehash) {
        Ok(uuid) => match app.store.create_session(uuid, app.config.session_secs) {
            Ok(session) => Response::redirect("/account/")
                .with_header("Set-Cookie", set_cookie(app, &session.token)),
            Err(error) => internal_error(error),
        },
        Err(error @ StoreError::UsernameTaken) => {
            Response::html(409, portal::register_page(Some(&error.to_string()), open))
        },
        Err(StoreError::Database(message)) => {
            eprintln!("amalgam-auth: portal register database error: {message}");
            Response::text(500, "internal error")
        },
        Err(error) => Response::html(400, portal::register_page(Some(&error.to_string()), open)),
    }
}

fn account_error_page(app: &App, session: &SessionInfo, status: u16, message: &str) -> Response {
    let tokens = app.store.list_tokens(session.uuid).unwrap_or_default();
    Response::html(
        status,
        portal::account_page(
            &session.username,
            &session.uuid.to_string(),
            &session.csrf,
            &tokens,
            None,
            Some(message),
        ),
    )
}

fn portal_password(app: &App, req: &Request) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let Some((_, session)) = current_session(app, req) else {
        return Response::redirect("/account/login");
    };
    let Ok(form) = parse_form(&req.body) else {
        return account_error_page(app, &session, 400, "Invalid form data.");
    };
    if !csrf_ok(&session, &form) {
        return Response::text(
            403,
            "invalid or missing form token; reload the page and try again",
        );
    }
    let current = form_text(&form, "current_password");
    let new = form_text(&form, "new_password");
    let confirm = form_text(&form, "confirm_password");
    if current.is_empty() || current.len() > MAX_PASSWORD_LEN {
        return account_error_page(app, &session, 400, "Current password is incorrect.");
    }
    match app
        .store
        .verify_password(&session.username, &prehash_password(&current))
    {
        Ok(_) => {},
        Err(StoreError::InvalidCredentials) => {
            return account_error_page(app, &session, 400, "Current password is incorrect.");
        },
        Err(error) => return internal_error(error),
    }
    if new != confirm {
        return account_error_page(app, &session, 400, "New passwords do not match.");
    }
    if let Err(error) = validate_new_password(&new) {
        return account_error_page(app, &session, 400, &error.to_string());
    }
    if let Err(error) = app
        .store
        .set_password(session.uuid, &prehash_password(&new))
    {
        return internal_error(error);
    }
    // Every old session was revoked; start a fresh one for this browser.
    match app
        .store
        .create_session(session.uuid, app.config.session_secs)
    {
        Ok(fresh) => Response::redirect("/account/?notice=password")
            .with_header("Set-Cookie", set_cookie(app, &fresh.token)),
        Err(error) => internal_error(error),
    }
}

fn portal_revoke_all(app: &App, req: &Request) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let Some((_, session)) = current_session(app, req) else {
        return Response::redirect("/account/login");
    };
    let Ok(form) = parse_form(&req.body) else {
        return account_error_page(app, &session, 400, "Invalid form data.");
    };
    if !csrf_ok(&session, &form) {
        return Response::text(
            403,
            "invalid or missing form token; reload the page and try again",
        );
    }
    match app.store.revoke_tokens(session.uuid) {
        Ok(()) => Response::redirect("/account/?notice=revoked"),
        Err(error) => internal_error(error),
    }
}

fn portal_delete(app: &App, req: &Request) -> Response {
    if !same_origin(req) {
        return Response::text(403, "cross-origin form rejected");
    }
    let Some((_, session)) = current_session(app, req) else {
        return Response::redirect("/account/login");
    };
    let Ok(form) = parse_form(&req.body) else {
        return account_error_page(app, &session, 400, "Invalid form data.");
    };
    if !csrf_ok(&session, &form) {
        return Response::text(
            403,
            "invalid or missing form token; reload the page and try again",
        );
    }
    let current = form_text(&form, "current_password");
    if current.is_empty() || current.len() > MAX_PASSWORD_LEN {
        return account_error_page(app, &session, 400, "Current password is incorrect.");
    }
    match app
        .store
        .verify_password(&session.username, &prehash_password(&current))
    {
        Ok(_) => {},
        Err(StoreError::InvalidCredentials) => {
            return account_error_page(app, &session, 400, "Current password is incorrect.");
        },
        Err(error) => return internal_error(error),
    }
    if form.get("confirm").map(String::as_str) != Some("yes") {
        return account_error_page(
            app,
            &session,
            400,
            "Tick the confirmation box to delete the account.",
        );
    }
    if let Err(error) = app.store.delete_account(session.uuid) {
        return internal_error(error);
    }
    Response::redirect("/account/login?notice=deleted").with_header("Set-Cookie", clear_cookie(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_blocks_after_max_and_clears() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        assert!(!limiter.is_limited("a"));
        assert!(limiter.check_and_record("a"));
        assert!(limiter.check_and_record("a"));
        assert!(!limiter.check_and_record("a"));
        assert!(limiter.is_limited("a"));
        assert!(!limiter.is_limited("b"));
        limiter.clear("a");
        assert!(!limiter.is_limited("a"));
    }

    #[test]
    fn form_and_query_parsing() {
        let form = parse_form(b"username=a+b%40c&password=p%26w&empty=").unwrap();
        assert_eq!(form.get("username").map(String::as_str), Some("a b@c"));
        assert_eq!(form.get("password").map(String::as_str), Some("p&w"));
        assert_eq!(form.get("empty").map(String::as_str), Some(""));
        assert!(parse_form(b"bad=%zz").is_err());
    }

    #[test]
    fn origin_check_requires_matching_host() {
        let mut req = Request {
            method: "POST".into(),
            path: "/account/login".into(),
            query: String::new(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        assert!(same_origin(&req));
        req.headers
            .insert("origin".into(), "https://accounts.example".into());
        req.headers.insert("host".into(), "accounts.example".into());
        assert!(same_origin(&req));
        req.headers
            .insert("origin".into(), "https://evil.example".into());
        assert!(!same_origin(&req));
    }
}
