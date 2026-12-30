//! End-to-end tests for the Amalgam auth service.

use amalgam_auth::{
    http::{App, ServerConfig, serve},
    store::{AuthStore, prehash_password},
};
use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::Arc,
};

fn start_server(config: ServerConfig) -> SocketAddr {
    let store = Arc::new(AuthStore::open_in_memory().expect("store"));
    let app = Arc::new(App::new(store, config));
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    serve(listener, app).expect("serve");
    address
}

fn test_config() -> ServerConfig {
    ServerConfig {
        secure_cookies: false,
        ..ServerConfig::default()
    }
}

struct HttpResult {
    status: u16,
    headers: HashMap<String, String>,
    body: String,
    set_cookies: Vec<String>,
}

fn http(
    address: SocketAddr,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &str,
) -> HttpResult {
    let mut stream = TcpStream::connect(address).expect("connect");
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: \
         {}\r\n",
        body.len()
    );
    for (name, value) in extra_headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).expect("write request");
    let mut response = Vec::new();
    stream.read_to_end(&mut response).expect("read response");
    let text = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((text.as_str(), ""));
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .expect("status line");
    let mut headers = HashMap::new();
    let mut set_cookies = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim().to_owned();
            if name == "set-cookie" {
                set_cookies.push(value.clone());
            }
            headers.insert(name, value);
        }
    }
    HttpResult {
        status,
        headers,
        body: body.to_owned(),
        set_cookies,
    }
}

fn session_cookie(result: &HttpResult) -> String {
    let cookie = result
        .set_cookies
        .iter()
        .find(|value| value.starts_with("amalgam_session="))
        .expect("session cookie");
    cookie.split(';').next().unwrap().to_owned()
}

fn extract_csrf(html: &str) -> String {
    let marker = "name=\"csrf\" value=\"";
    let start = html.find(marker).expect("csrf field") + marker.len();
    let end = start + html[start..].find('"').expect("csrf end");
    html[start..end].to_owned()
}

/// The game client (authc) sends these exact JSON shapes to these paths.
/// The test mirrors them with raw HTTP so the service stays compatible with
/// the client without needing the client crate's TLS setup.
#[test]
fn game_protocol_payloads_round_trip() {
    let address = start_server(test_config());
    let prehash = prehash_password("correct horse battery");

    let register = http(
        address,
        "POST",
        "/register",
        &[("Content-Type", "application/json")],
        &format!("{{\"username\":\"testplayer\",\"password\":\"{prehash}\"}}"),
    );
    assert_eq!(register.status, 200, "body: {}", register.body);

    // Registering a duplicate must fail and must not replace the password.
    let duplicate = http(
        address,
        "POST",
        "/register",
        &[("Content-Type", "application/json")],
        &format!(
            "{{\"username\":\"TestPlayer\",\"password\":\"{}\"}}",
            prehash_password("another password")
        ),
    );
    assert_eq!(duplicate.status, 409);

    let wrong = http(
        address,
        "POST",
        "/generate_token",
        &[("Content-Type", "application/json")],
        &format!(
            "{{\"username\":\"testplayer\",\"password\":\"{}\"}}",
            prehash_password("wrong password")
        ),
    );
    assert_eq!(wrong.status, 401);

    let sign_in = http(
        address,
        "POST",
        "/generate_token",
        &[("Content-Type", "application/json")],
        &format!("{{\"username\":\"testplayer\",\"password\":\"{prehash}\"}}"),
    );
    assert_eq!(sign_in.status, 200, "body: {}", sign_in.body);
    let sign_in_json: serde_json::Value = serde_json::from_str(&sign_in.body).expect("json");
    let token = sign_in_json["token"]["unique"]
        .as_u64()
        .expect("token.unique is an unsigned number");
    assert_ne!(token, 0);

    let verify = http(
        address,
        "POST",
        "/verify",
        &[("Content-Type", "application/json")],
        &format!("{{\"token\":{{\"unique\":{token}}}}}"),
    );
    assert_eq!(verify.status, 200, "body: {}", verify.body);
    let verify_json: serde_json::Value = serde_json::from_str(&verify.body).expect("json");
    let uuid = verify_json["uuid"]
        .as_str()
        .expect("uuid string")
        .to_owned();
    assert_eq!(uuid.len(), 36);

    let bad_token = http(
        address,
        "POST",
        "/verify",
        &[("Content-Type", "application/json")],
        &format!("{{\"token\":{{\"unique\":{}}}}}", token.wrapping_add(1)),
    );
    assert_eq!(bad_token.status, 401);

    let by_name = http(
        address,
        "POST",
        "/username_to_uuid",
        &[("Content-Type", "application/json")],
        "{\"username\":\"TestPlayer\"}",
    );
    assert_eq!(by_name.status, 200);
    let by_name_json: serde_json::Value = serde_json::from_str(&by_name.body).expect("json");
    assert_eq!(by_name_json["uuid"].as_str(), Some(uuid.as_str()));

    let by_uuid = http(
        address,
        "POST",
        "/uuid_to_username",
        &[("Content-Type", "application/json")],
        &format!("{{\"uuid\":\"{uuid}\"}}"),
    );
    assert_eq!(by_uuid.status, 200);
    let by_uuid_json: serde_json::Value = serde_json::from_str(&by_uuid.body).expect("json");
    assert_eq!(by_uuid_json["username"].as_str(), Some("testplayer"));

    let unknown = http(
        address,
        "POST",
        "/uuid_to_username",
        &[("Content-Type", "application/json")],
        "{\"uuid\":\"00000000-0000-0000-0000-000000000000\"}",
    );
    assert_eq!(unknown.status, 404);

    let bad_json = http(
        address,
        "POST",
        "/generate_token",
        &[("Content-Type", "application/json")],
        "not json",
    );
    assert_eq!(bad_json.status, 400);
}

#[test]
fn portal_register_login_logout_and_game_login_match() {
    let address = start_server(test_config());
    let health = http(address, "GET", "/health", &[], "");
    assert_eq!(health.status, 200);

    let anonymous = http(address, "GET", "/account/", &[], "");
    assert_eq!(anonymous.status, 303);
    assert_eq!(
        anonymous.headers.get("location").map(String::as_str),
        Some("/account/login")
    );

    let register = http(
        address,
        "POST",
        "/account/register",
        &[("Content-Type", "application/x-www-form-urlencoded")],
        "username=webplayer&password=strongpass1&confirm=strongpass1",
    );
    assert_eq!(register.status, 303, "body: {}", register.body);
    assert_eq!(
        register.headers.get("location").map(String::as_str),
        Some("/account/")
    );
    let cookie = session_cookie(&register);
    assert!(cookie.starts_with("amalgam_session="));

    let account = http(address, "GET", "/account/", &[("Cookie", &cookie)], "");
    assert_eq!(account.status, 200);
    assert!(account.body.contains("webplayer"));
    assert!(account.body.contains("No active game sessions."));
    let csrf = extract_csrf(&account.body);

    // Cross-site form posts and missing CSRF tokens are refused.
    let cross_site = http(
        address,
        "POST",
        "/account/sessions/revoke-all",
        &[
            ("Cookie", &cookie),
            ("Origin", "https://evil.example"),
            ("Host", &address.to_string()),
        ],
        &format!("csrf={csrf}"),
    );
    assert_eq!(cross_site.status, 403);
    let no_csrf = http(
        address,
        "POST",
        "/account/sessions/revoke-all",
        &[("Cookie", &cookie)],
        "",
    );
    assert_eq!(no_csrf.status, 403);

    // A portal account can sign in with the game API prehash.
    let game_login = http(
        address,
        "POST",
        "/generate_token",
        &[("Content-Type", "application/json")],
        &format!(
            "{{\"username\":\"webplayer\",\"password\":\"{}\"}}",
            prehash_password("strongpass1")
        ),
    );
    assert_eq!(game_login.status, 200, "body: {}", game_login.body);
    assert!(game_login.body.contains("\"token\":{\"unique\":"));

    // Revoke all game sessions from the portal.
    let revoke = http(
        address,
        "POST",
        "/account/sessions/revoke-all",
        &[("Cookie", &cookie)],
        &format!("csrf={csrf}"),
    );
    assert_eq!(revoke.status, 303);
    assert_eq!(
        revoke.headers.get("location").map(String::as_str),
        Some("/account/?notice=revoked")
    );

    let logout = http(
        address,
        "POST",
        "/account/logout",
        &[("Cookie", &cookie)],
        &format!("csrf={csrf}"),
    );
    assert_eq!(logout.status, 303);
    let after_logout = http(address, "GET", "/account/", &[("Cookie", &cookie)], "");
    assert_eq!(after_logout.status, 303);

    let bad_login = http(
        address,
        "POST",
        "/account/login",
        &[("Content-Type", "application/x-www-form-urlencoded")],
        "username=webplayer&password=wrong-password",
    );
    assert_eq!(bad_login.status, 401);
    let good_login = http(
        address,
        "POST",
        "/account/login",
        &[("Content-Type", "application/x-www-form-urlencoded")],
        "username=webplayer&password=strongpass1",
    );
    assert_eq!(good_login.status, 303);
    let cookie = session_cookie(&good_login);
    let account = http(address, "GET", "/account/", &[("Cookie", &cookie)], "");
    assert_eq!(account.status, 200);
}

#[test]
fn portal_password_change_and_delete_end_flow() {
    let address = start_server(test_config());
    let register = http(
        address,
        "POST",
        "/account/register",
        &[],
        "username=forgeuser&password=firstpass1&confirm=firstpass1",
    );
    assert_eq!(register.status, 303);
    let cookie = session_cookie(&register);
    let account = http(address, "GET", "/account/", &[("Cookie", &cookie)], "");
    let csrf = extract_csrf(&account.body);

    let wrong_current = http(
        address,
        "POST",
        "/account/password",
        &[("Cookie", &cookie)],
        &format!(
            "csrf={csrf}&current_password=not-the-password&new_password=secondpass2&\
             confirm_password=secondpass2"
        ),
    );
    assert_eq!(wrong_current.status, 400);

    let changed = http(
        address,
        "POST",
        "/account/password",
        &[("Cookie", &cookie)],
        &format!(
            "csrf={csrf}&current_password=firstpass1&new_password=secondpass2&\
             confirm_password=secondpass2"
        ),
    );
    assert_eq!(changed.status, 303, "body: {}", changed.body);
    assert_eq!(
        changed.headers.get("location").map(String::as_str),
        Some("/account/?notice=password")
    );
    // The old browser session was revoked and a new one was issued.
    let old_session = http(address, "GET", "/account/", &[("Cookie", &cookie)], "");
    assert_eq!(old_session.status, 303);
    let cookie = session_cookie(&changed);
    let account = http(
        address,
        "GET",
        "/account/?notice=password",
        &[("Cookie", &cookie)],
        "",
    );
    assert_eq!(account.status, 200);
    assert!(account.body.contains("Your password was changed"));
    let csrf = extract_csrf(&account.body);

    let old_password = http(
        address,
        "POST",
        "/account/login",
        &[],
        "username=forgeuser&password=firstpass1",
    );
    assert_eq!(old_password.status, 401);

    // Deleting requires the current password and the confirmation box.
    let no_confirm = http(
        address,
        "POST",
        "/account/delete",
        &[("Cookie", &cookie)],
        &format!("csrf={csrf}&current_password=secondpass2"),
    );
    assert_eq!(no_confirm.status, 400);
    let deleted = http(
        address,
        "POST",
        "/account/delete",
        &[("Cookie", &cookie)],
        &format!("csrf={csrf}&current_password=secondpass2&confirm=yes"),
    );
    assert_eq!(deleted.status, 303);
    assert_eq!(
        deleted.headers.get("location").map(String::as_str),
        Some("/account/login?notice=deleted")
    );
    let login_after_delete = http(
        address,
        "POST",
        "/account/login",
        &[],
        "username=forgeuser&password=secondpass2",
    );
    assert_eq!(login_after_delete.status, 401);
}

#[test]
fn registration_can_be_closed() {
    let address = start_server(ServerConfig {
        secure_cookies: false,
        allow_registration: false,
        ..ServerConfig::default()
    });
    let page = http(address, "GET", "/account/register", &[], "");
    assert_eq!(page.status, 200);
    assert!(page.body.contains("Registration is closed"));
    let post = http(
        address,
        "POST",
        "/account/register",
        &[],
        "username=lateuser&password=strongpass1&confirm=strongpass1",
    );
    assert_eq!(post.status, 403);
    let api = http(
        address,
        "POST",
        "/register",
        &[("Content-Type", "application/json")],
        &format!(
            "{{\"username\":\"lateuser\",\"password\":\"{}\"}}",
            prehash_password("strongpass1")
        ),
    );
    assert_eq!(api.status, 403);
}
