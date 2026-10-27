//! `sheath` runs commands with environment variables loaded from encrypted
//! profiles.
//!
//! Profiles live under the store as age-encrypted files. The identity used to
//! decrypt them can be kept in plaintext or protected with a passphrase.
//!
//! # Security model
//!
//! Profiles are encrypted with age X25519. A locked identity is encrypted with a
//! passphrase using scrypt; `profile` decrypts it only in memory and does not
//! write a plaintext identity. `lock` encrypts the plaintext identity and
//! `unlock` writes it back with owner-only permissions.
//!
//! The home directory and store must be `0700`. The config, identity,
//! passphrase file and profiles must be `0600`. Writes use a temporary file in
//! the destination directory and an atomic rename, so symlinks are not followed
//! when replacing a file. Paths are validated against the store and symlink
//! escapes are rejected.
//!
//! Decrypted profiles and parsed values are stored in zeroizing containers.
//! The child receives values through its environment, after every inherited
//! `SHEATH_*` control variable is removed. The parent shell environment is never
//! modified.
//!
//! # Limits
//!
//! `sheath` cannot prevent the child from reading or logging its own
//! environment, other processes from reading `/proc/<pid>/environ`, the editor
//! from creating swap or backup files, a `SIGKILL` from leaving a temporary file
//! in tmpfs, or root and malware with the user's session from reading secrets.
//! `unlink` does not guarantee physical erasure on SSD or copy-on-write
//! filesystems; full-disk encryption and an editor without swap are the user's
//! responsibility.

pub mod cli;
pub mod commands;
mod completion;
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

use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;

use crate::cli::{Cli, Command};
use crate::config::Config;
use crate::error::Result;

/// Parses the CLI and dispatches the selected command.
pub fn run() -> Result<ExitCode> {
    CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();

    match cli.command {
        Command::Completions { shell } => {
            completion::print_completion_setup(shell)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::List { prefix } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::list::run(&config, prefix.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Profile {
            clean,
            profile,
            command,
        } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::profile::run(&config, clean, &profile, command)
        }
        Command::Show { profile } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::show::run(&config, &profile)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Edit { profile } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::edit::run(&config, &profile)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Remove { profile, force } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::remove::run(&config, &profile, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Init {
            no_passphrase,
            force,
        } => {
            let config = Config::load(cli.config.as_deref())?;
            commands::init::run(&config, no_passphrase, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Lock => {
            let config = Config::load(cli.config.as_deref())?;
            commands::lock::run(&config)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Unlock => {
            let config = Config::load(cli.config.as_deref())?;
            commands::unlock::run(&config)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
