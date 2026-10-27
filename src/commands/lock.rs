use crate::config::Config;
use crate::error::Result;
use crate::identity;

/// Locks the identity with a passphrase.
pub fn run(config: &Config) -> Result<()> {
    identity::lock(config)
}
