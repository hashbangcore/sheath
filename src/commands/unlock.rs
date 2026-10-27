use crate::config::Config;
use crate::error::Result;
use crate::identity;

/// Unlocks the identity into a plaintext file.
pub fn run(config: &Config) -> Result<()> {
    identity::unlock(config)
}
