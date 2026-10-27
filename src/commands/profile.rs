use std::ffi::OsString;
use std::process::ExitCode;

use crate::config::Config;
use crate::crypto;
use crate::dotenv;
use crate::env::{EnvPlan, SecretEnv};
use crate::error::{Error, Result};
use crate::exec;
use crate::identity;
use crate::store::{ProfileName, Store};

/// Decrypts a profile and executes a command with its environment.
pub fn run(
    config: &Config,
    clean: bool,
    profile: &str,
    command: Vec<OsString>,
) -> Result<ExitCode> {
    let name = ProfileName::parse(profile)?;
    let store = Store::new(config.store.clone());
    let ciphertext = store.read_encrypted(&name)?;
    let identity = identity::load_identity(config)?;
    let plaintext = crypto::decrypt_profile(&identity, &ciphertext)?;

    let text = std::str::from_utf8(plaintext.as_slice())
        .map_err(|_| Error::Parse(format!("{name}: profile is not valid UTF-8")))?;

    let entries = dotenv::parse(text).map_err(|err| Error::Parse(format!("{name}: {err}")))?;

    let environment = SecretEnv::from_entries(entries);
    let plan = EnvPlan::new(&environment, clean);

    let program = command
        .first()
        .ok_or_else(|| Error::msg("no program specified"))?;

    exec::run(program, &command[1..], &plan)
}
