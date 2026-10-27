use crate::config::Config;
use crate::error::Result;
use crate::fs as fsutil;
use crate::identity::{self, identity_pair};

/// Initializes the home directory, store and identity.
pub fn run(config: &Config, no_passphrase: bool, force: bool) -> Result<()> {
    fsutil::ensure_private_dir(&config.home)?;
    fsutil::ensure_private_dir(&config.store)?;

    let recipient = identity::initialize(config, no_passphrase, force)?;
    let pair = identity_pair(config);

    println!("Initialized sheath home: {}", config.home.display());
    println!("Store: {}", config.store.display());
    println!("Recipient: {recipient}");

    if no_passphrase {
        println!(
            "Identity stored in plaintext at {}",
            pair.plaintext.display()
        );
    } else {
        println!("Identity stored encrypted at {}", pair.encrypted.display());
        println!("Run `sheath unlock` to avoid the passphrase prompt on each run.");
    }

    Ok(())
}
