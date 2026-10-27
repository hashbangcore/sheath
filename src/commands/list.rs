use crate::config::Config;
use crate::error::Result;
use crate::store::Store;

/// Lists profiles without decrypting them.
pub fn run(config: &Config, prefix: Option<&str>) -> Result<()> {
    let store = Store::new(config.store.clone());

    for profile in store.list()? {
        if prefix.is_none_or(|prefix| profile.as_str().starts_with(prefix)) {
            println!("{profile}");
        }
    }

    Ok(())
}
