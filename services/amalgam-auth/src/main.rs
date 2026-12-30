//! Amalgam account and authentication service binary.

use amalgam_auth::{
    DEFAULT_BIND, DEFAULT_DB_PATH, DEFAULT_TOKEN_SECS, SESSION_SECS,
    http::{App, ServerConfig, serve},
    store::{AuthStore, prehash_password, validate_new_password},
};
use clap::{Parser, Subcommand};
use std::{
    io::{BufRead, Write},
    net::TcpListener,
    path::PathBuf,
    sync::Arc,
};

#[derive(Parser)]
#[command(
    name = "amalgam-auth",
    version,
    about = "Amalgam account and authentication service: game login API plus browser account \
             portal."
)]
struct Cli {
    /// Address to listen on
    #[arg(long, env = "AMALGAM_AUTH_BIND", default_value = DEFAULT_BIND)]
    bind: String,
    /// SQLite database file
    #[arg(long, env = "AMALGAM_AUTH_DB", default_value = DEFAULT_DB_PATH)]
    db: PathBuf,
    /// Lifetime of game login tokens in days
    #[arg(long, env = "AMALGAM_AUTH_TOKEN_DAYS", default_value_t = 30)]
    token_days: i64,
    /// Do not mark the browser cookie as Secure (only for plain-HTTP localhost
    /// testing)
    #[arg(long, env = "AMALGAM_AUTH_INSECURE_COOKIES")]
    insecure_cookies: bool,
    /// Trust X-Forwarded-For from a local reverse proxy for rate limiting
    #[arg(long, env = "AMALGAM_AUTH_TRUST_PROXY")]
    trust_proxy: bool,
    /// Close new account registration
    #[arg(long, env = "AMALGAM_AUTH_CLOSE_REGISTRATION")]
    close_registration: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the HTTP service (default)
    Serve,
    /// Set a new password for an existing account and sign out all of its
    /// sessions
    ResetPassword {
        /// Account username
        username: String,
        /// New password; read from standard input when omitted
        #[arg(long, env = "AMALGAM_NEW_PASSWORD")]
        password: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    let store = match AuthStore::open(&cli.db) {
        Ok(store) => Arc::new(store),
        Err(error) => fail(&format!(
            "cannot open database {}: {error}",
            cli.db.display()
        )),
    };

    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            let config = ServerConfig {
                token_secs: cli.token_days.max(1) * 24 * 60 * 60,
                session_secs: SESSION_SECS,
                secure_cookies: !cli.insecure_cookies,
                trust_proxy: cli.trust_proxy,
                allow_registration: !cli.close_registration,
            };
            let listener = match TcpListener::bind(&cli.bind) {
                Ok(listener) => listener,
                Err(error) => fail(&format!("cannot listen on {}: {error}", cli.bind)),
            };
            let address = listener
                .local_addr()
                .map(|addr| addr.to_string())
                .unwrap_or_else(|_| cli.bind.clone());
            println!("amalgam-auth: database {}", cli.db.display());
            println!("amalgam-auth: listening on http://{address}");
            println!("amalgam-auth: account portal at http://{address}/account/");
            if config.secure_cookies {
                println!("amalgam-auth: cookie Secure flag is on (serve behind HTTPS)");
            }
            let app = Arc::new(App::new(store, config));
            match serve(listener, app) {
                Ok(handle) => {
                    let _ = handle.join();
                },
                Err(error) => fail(&format!("cannot start server: {error}")),
            }
        },
        Command::ResetPassword { username, password } => {
            let password = match password {
                Some(password) => password,
                None => match read_password_line() {
                    Ok(password) => password,
                    Err(error) => fail(&format!("cannot read password: {error}")),
                },
            };
            if let Err(error) = validate_new_password(&password) {
                fail(&error.to_string());
            }
            match store.reset_password_by_username(&username, &prehash_password(&password)) {
                Ok(()) => println!(
                    "amalgam-auth: password updated for {username}; all game and browser sessions \
                     were signed out"
                ),
                Err(error) => fail(&format!("cannot reset password: {error}")),
            }
        },
    }
}

fn read_password_line() -> std::io::Result<String> {
    let mut stderr = std::io::stderr();
    write!(stderr, "New password (input is visible): ")?;
    stderr.flush()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

fn fail(message: &str) -> ! {
    eprintln!("amalgam-auth: error: {message}");
    std::process::exit(1)
}

// Keep the default token lifetime linked to the crate constant.
const _: () = assert!(DEFAULT_TOKEN_SECS == 30 * 24 * 60 * 60);
