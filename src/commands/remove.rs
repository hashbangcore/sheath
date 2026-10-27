use std::io::{self, Write};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::store::{ProfileName, Store};

/// Permanently removes a profile after confirmation unless `force` is set.
pub fn run(config: &Config, profile: &str, force: bool) -> Result<()> {
    let name = ProfileName::parse(profile)?;
    let store = Store::new(config.store.clone());
    store.ensure()?;
    let path = store.path_for(&name)?;
    store.read_encrypted(&name)?;

    if !force && !confirm(&name)? {
        println!("not removed '{}'", path.display());
        return Ok(());
    }

    store.remove_encrypted(&name)?;
    println!("removed '{}'", path.display());
    Ok(())
}

fn confirm(name: &ProfileName) -> Result<bool> {
    eprint!("Are you sure you would like to delete {name}? [y/N] ");
    io::stderr()
        .flush()
        .map_err(|error| Error::msg(format!("could not write confirmation prompt: {error}")))?;

    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|error| Error::msg(format!("could not read confirmation: {error}")))?;

    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}
