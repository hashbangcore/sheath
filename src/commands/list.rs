use crate::config::Config;
use crate::error::Result;
use crate::store::Store;

/// Lists profiles without decrypting them.
pub fn run(config: &Config) -> Result<()> {
    let store = Store::new(config.store.clone());

    for profile in store.list()? {
        println!("{profile}");
    }

    Ok(())
}
