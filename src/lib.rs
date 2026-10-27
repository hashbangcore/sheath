//! `sheath` runs commands with environment variables loaded from encrypted
//! profiles.
//!
//! Profiles live under the store as age-encrypted files. The identity used to
//! decrypt them can be kept in plaintext or protected with a passphrase.

pub mod cli;
pub mod commands;
pub mod config;
pub mod crypto;
pub mod dotenv;
pub mod env;
pub mod error;
pub mod exec;
pub mod fs;
pub mod identity;
pub mod paths;
pub mod store;

use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, Command};
use crate::config::Config;
use crate::error::Result;

/// Parses the CLI and dispatches the selected command.
pub fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    let config = Config::load(cli.config.as_deref())?;

    match cli.command {
        Command::List => {
            commands::list::run(&config)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Profile {
            clean,
            profile,
            command,
        } => commands::profile::run(&config, clean, &profile, command),
        Command::Edit { profile } => {
            commands::edit::run(&config, &profile)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Init {
            no_passphrase,
            force,
        } => {
            commands::init::run(&config, no_passphrase, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Lock => {
            commands::lock::run(&config)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Unlock => {
            commands::unlock::run(&config)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
