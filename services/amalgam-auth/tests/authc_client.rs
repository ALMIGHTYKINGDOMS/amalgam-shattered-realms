//! Runs the real game client auth library (`authc`) against the Amalgam auth
//! service.
//!
//! `authc::AuthClient::new` reads the operating system certificate store, which
//! fails in restricted environments. This test builds the same hyper client
//! with an empty rustls trust store and plain HTTP, then calls
//! `AuthClient::with_client` so the real request paths, JSON payloads, password
//! prehash, and response parsing are exercised end to end.

use amalgam_auth::{
    http::{App, ServerConfig, serve},
    store::AuthStore,
};
use authc::{AuthClient, AuthClientError, AuthToken, Scheme};
use bytes::Bytes;
use http_body_util::Full;
use hyper_rustls::HttpsConnector;
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::Arc,
};

fn start_server() -> SocketAddr {
    let store = Arc::new(AuthStore::open_in_memory().expect("store"));
    let app = Arc::new(App::new(store, ServerConfig {
        secure_cookies: false,
        ..ServerConfig::default()
    }));
    // Bind the same host name the client dials, so the test works whether
    // `localhost` resolves to IPv4, IPv6, or both.
    let listener = TcpListener::bind(("localhost", 0)).expect("bind");
    let address = listener.local_addr().expect("address");
    serve(listener, app).expect("serve");
    address
}

/// Build an `authc` client that talks plain HTTP to the local test server.
/// The authority uses `localhost` so release builds accept the HTTP scheme.
fn authc_client(address: SocketAddr) -> AuthClient {
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("TLS versions")
    .with_root_certificates(rustls::RootCertStore::empty())
    .with_no_client_auth();
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_tls_config(tls)
        .https_or_http()
        .enable_http1()
        .build();
    let client: Client<HttpsConnector<HttpConnector>, Full<Bytes>> =
        Client::builder(TokioExecutor::new()).build(https);
    let authority = format!("localhost:{}", address.port())
        .parse()
        .expect("authority");
    AuthClient::with_client(Scheme::HTTP, authority, client).expect("authc client")
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
}

/// Raw form POST for the account portal, to cross-check passwords. Callers
/// pass URL-safe passwords only; this helper does not URL-encode the body.
fn portal_form(address: SocketAddr, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(address).expect("connect");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: \
         application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read response");
    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .expect("status line");
    (status, response)
}

#[test]
fn real_client_library_registers_signs_in_and_validates() {
    let rt = runtime();
    let address = start_server();
    let auth = authc_client(address);
    let password = "S3cret-Passw0rd";

    rt.block_on(async {
        // The client prehashes the password with the shared net_prehash.
        // `authc::AuthClient::register` ignores the HTTP status, so the sign-in
        // call below is what confirms the account really exists.
        auth.register("realplayer", password)
            .await
            .expect("register request through authc");

        let wrong = auth
            .sign_in("realplayer", "wrong-password")
            .await
            .expect_err("wrong password must fail");
        assert!(
            matches!(wrong, AuthClientError::ServerError(401, _)),
            "unexpected error: {wrong:?}"
        );

        let token = auth
            .sign_in("realplayer", password)
            .await
            .expect("sign in through authc");
        assert_ne!(token.unique, 0);

        // The client sends this string form to the game server when joining.
        let serialized = token.serialize();
        let reparsed: AuthToken = serialized.parse().expect("token text parses back");
        assert_eq!(reparsed, token);

        let uuid = auth.validate(token).await.expect("validate token");
        assert_eq!(uuid.to_string().len(), 36);

        let bad_token = AuthToken {
            unique: token.unique.wrapping_add(1),
        };
        let invalid = auth
            .validate(bad_token)
            .await
            .expect_err("unknown token must fail");
        assert!(
            matches!(invalid, AuthClientError::ServerError(401, _)),
            "unexpected error: {invalid:?}"
        );

        // Name lookup is case-insensitive, like the game login.
        let by_name = auth
            .username_to_uuid("RealPlayer")
            .await
            .expect("username_to_uuid");
        assert_eq!(by_name, uuid);
        let by_uuid = auth.uuid_to_username(uuid).await.expect("uuid_to_username");
        assert_eq!(by_uuid, "realplayer");

        let missing = auth
            .username_to_uuid("missing-player")
            .await
            .expect_err("unknown user must fail");
        assert!(
            matches!(missing, AuthClientError::ServerError(404, _)),
            "unexpected error: {missing:?}"
        );
    });

    // The portal computes its own prehash. Logging in with the plain password
    // only works if authc's net_prehash and our prehash are identical.
    let (status, response) = portal_form(
        address,
        "/account/login",
        &format!("username=realplayer&password={password}"),
    );
    assert_eq!(status, 303, "portal login after authc register: {response}");
}

#[test]
fn portal_account_signs_in_through_real_client() {
    let rt = runtime();
    let address = start_server();
    let password = "Portal-Passw0rd";

    let (status, response) = portal_form(
        address,
        "/account/register",
        &format!("username=webplayer&password={password}&confirm={password}"),
    );
    assert_eq!(status, 303, "portal register: {response}");

    let auth = authc_client(address);
    rt.block_on(async {
        let token = auth
            .sign_in("webplayer", password)
            .await
            .expect("portal account signs in through authc");
        let uuid = auth.validate(token).await.expect("validate token");
        let name = auth.uuid_to_username(uuid).await.expect("uuid_to_username");
        assert_eq!(name, "webplayer");
        let lookup = auth
            .username_to_uuid("webplayer")
            .await
            .expect("username_to_uuid");
        assert_eq!(lookup, uuid);
    });
}
