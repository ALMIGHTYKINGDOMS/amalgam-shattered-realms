//! NOTE: Some of these arguments are used by airshipper, so those needs to be
//! kept fairly stable (probably with some sort of migration period if we need
//! to modify the name or semantics).
//!
//! The arguments used by airshipper are:
//! * `server`
//!
//! Airshipper should only use arguments listed above! Since we will not try to
//! be careful about their stability otherwise.
//!
//! Likewise Airshipper should only use the following subcommands:
//! * `ListWgpuBackends`
use std::str::FromStr;

use clap::{Parser, Subcommand};
use common_net::msg::ClientType;

#[derive(Parser, Clone)]
#[command(
    name = "amalgam",
    version = common::util::DISPLAY_VERSION.as_str(),
    about = "Amalgam: The Shattered Realms — a multiplayer voxel RPG",
    author = "The Amalgam project; based on Veloren by its contributors"
)]
pub struct Args {
    /// Value to auto-fill into the server field.
    ///
    /// This allows passing in server selection performed in airshipper.
    #[clap(short, long)]
    pub server: Option<String>,

    /// The [`ClientType`] the Amalgam engine will use to initialize the client.
    ///
    /// The only supported values are currently `game` and `silent_spectator`,
    /// the latter one only being usable by moderators. The legacy
    /// `VELOREN_CLIENT_TYPE` environment variable is still read when
    /// `AMALGAM_CLIENT_TYPE` is not set.
    #[clap(short, long, default_value_t = VoxygenClientType::default())]
    pub client_type: VoxygenClientType,

    /// Run headless startup checks, write a report to the logs folder and exit.
    #[clap(long)]
    pub selfcheck: bool,

    #[clap(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Clone)]
pub enum Commands {
    /// List available wgpu backends. This is called by Airshipper to show a
    /// dropbox of available backends.
    ListWgpuBackends,
    /// List available wgpu devices. This is called by Airshipper to show a
    /// dropbox of available devices.
    ListWgpuDevices,
}

#[derive(Clone)]
pub struct VoxygenClientType(pub ClientType);

impl Default for VoxygenClientType {
    fn default() -> Self {
        std::env::var("AMALGAM_CLIENT_TYPE")
            .or_else(|_| std::env::var("VELOREN_CLIENT_TYPE"))
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(Self(ClientType::Game))
    }
}

impl FromStr for VoxygenClientType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(match s.to_lowercase().as_str() {
            "game" => ClientType::Game,
            "silent_spectator" => ClientType::SilentSpectator,
            c_type => return Err(format!("Invalid client type for the Amalgam engine: {c_type}")),
        }))
    }
}

impl std::fmt::Display for VoxygenClientType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", match self.0 {
            ClientType::Game => "game",
            ClientType::ChatOnly => "chat_only",
            ClientType::SilentSpectator => "silent_spectator",
            ClientType::Bot { .. } => "bot",
        })
    }
}
