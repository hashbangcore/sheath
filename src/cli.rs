use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use clap_complete::{ArgValueCompleter, Shell};

use crate::completion::profile_candidates;

/// Command-line interface.
#[derive(Debug, Parser)]
#[command(
    name = "sheath",
    version,
    about = "Run commands with secrets from age-encrypted profiles",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Path to config.toml.
    #[arg(short = 'c', long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

/// Available subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize the store and identity.
    Init {
        /// Store the identity in plaintext for CI.
        #[arg(long)]
        no_passphrase: bool,

        /// Overwrite an existing identity.
        #[arg(long)]
        force: bool,
    },

    /// List profiles in the store.
    List {
        /// Only list profiles matching this prefix.
        #[arg(value_name = "PREFIX", add = ArgValueCompleter::new(profile_candidates))]
        prefix: Option<String>,
    },

    /// Print a profile's decrypted contents to stdout.
    Show {
        /// Profile name, for example `prod/cliente01`.
        #[arg(value_name = "PROFILE", add = ArgValueCompleter::new(profile_candidates))]
        profile: String,
    },

    /// Create or edit a profile.
    Edit {
        /// Profile name, for example `prod/cliente01`.
        #[arg(value_name = "PROFILE", add = ArgValueCompleter::new(profile_candidates))]
        profile: String,
    },

    /// Permanently remove a profile from the store.
    Remove {
        /// Profile name, for example `prod/cliente01`.
        #[arg(value_name = "PROFILE", add = ArgValueCompleter::new(profile_candidates))]
        profile: String,

        /// Remove without asking for confirmation.
        #[arg(long)]
        force: bool,
    },

    /// Run a command with a profile's environment.
    Profile {
        /// Do not inherit the parent environment.
        #[arg(long)]
        clean: bool,

        /// Profile name, for example `prod/cliente01`.
        #[arg(value_name = "PROFILE", add = ArgValueCompleter::new(profile_candidates))]
        profile: String,

        /// Program and arguments to execute.
        #[arg(
            value_name = "PROGRAM",
            trailing_var_arg = true,
            allow_hyphen_values = true,
            num_args = 1..
        )]
        command: Vec<OsString>,
    },

    /// Encrypt the identity with a passphrase.
    Lock,

    /// Decrypt the identity to plaintext.
    Unlock,

    /// Generate shell completions.
    Completions {
        /// Target shell.
        shell: Shell,
    },
}
