use std::io::Write;

use crate::config::Config;
use crate::crypto;
use crate::dotenv;
use crate::error::{Error, Result};
use crate::identity;
use crate::store::{ProfileName, Store};

/// Decrypts and prints a profile's contents to stdout.
pub fn run(config: &Config, profile: &str) -> Result<()> {
    let name = ProfileName::parse(profile)?;
    let store = Store::new(config.store.clone());
    let ciphertext = store.read_encrypted(&name)?;
    let identity = identity::load_identity(config)?;
    let plaintext = crypto::decrypt_profile(&identity, &ciphertext)?;
    let contents = std::str::from_utf8(plaintext.as_slice())
        .map_err(|_| Error::Parse(format!("{name}: profile is not valid UTF-8")))?;

    drop(dotenv::parse(contents).map_err(|error| Error::Parse(format!("{name}: {error}")))?);

    std::io::stdout()
        .write_all(plaintext.as_slice())
        .map_err(|error| Error::msg(format!("could not write profile to stdout: {error}")))
}
