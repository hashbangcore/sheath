use std::env;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Resolves the user's home directory.
pub fn home_dir() -> Result<PathBuf> {
    home::home_dir().ok_or_else(|| Error::msg("could not resolve the home directory"))
}

/// Expands a leading `~` using the current user's home directory.
pub fn expand_tilde(path: &Path) -> Result<PathBuf> {
    let text = path.to_string_lossy();

    if text == "~" {
        return home_dir();
    }

    if let Some(rest) = text.strip_prefix("~/") {
        return Ok(home_dir()?.join(rest));
    }

    Ok(path.to_path_buf())
}

/// Returns a path relative to the current directory as an absolute path.
pub fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(|err| Error::io(path, err))
}

/// Resolves `path` against `base` unless it is already absolute.
pub fn resolve_from(base: &Path, path: &Path) -> Result<PathBuf> {
    let path = expand_tilde(path)?;

    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(base.join(path))
    }
}

/// Resolves `SHEATH_HOME`, falling back to `~/.config/sheath`.
pub fn home() -> Result<PathBuf> {
    match env::var_os("SHEATH_HOME") {
        Some(value) => {
            let path = expand_tilde(Path::new(&value))?;

            if path.is_absolute() {
                Ok(path)
            } else {
                absolute(&path)
            }
        }
        None => Ok(home_dir()?.join(".config").join("sheath")),
    }
}

/// Resolves the config file. A CLI path wins over `SHEATH_CONFIG`.
pub fn config_path(home: &Path, cli_config: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = cli_config {
        return absolute(path);
    }

    match env::var_os("SHEATH_CONFIG") {
        Some(value) => {
            let path = expand_tilde(Path::new(&value))?;

            if path.is_absolute() {
                Ok(path)
            } else {
                absolute(&path)
            }
        }
        None => Ok(home.join("config.toml")),
    }
}

/// Reads a boolean-like environment variable.
pub fn env_bool(name: &str) -> Result<Option<bool>> {
    match env::var(name) {
        Ok(value) => parse_bool(&value)
            .map(Some)
            .ok_or_else(|| Error::msg(format!("{name} must be a boolean"))),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(Error::msg(format!("{name} is not valid UTF-8"))),
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn expands_tilde_paths() {
        let home = home_dir().expect("home");

        assert_eq!(expand_tilde(Path::new("~")).expect("expand"), home);
        assert_eq!(
            expand_tilde(Path::new("~/secrets")).expect("expand"),
            home.join("secrets")
        );
    }

    #[test]
    fn resolves_relative_paths_against_a_base() {
        let base = Path::new("/srv/sheath");

        assert_eq!(
            resolve_from(base, Path::new("store")).expect("resolve"),
            base.join("store")
        );
        assert_eq!(
            resolve_from(base, Path::new("/tmp/store")).expect("resolve"),
            PathBuf::from("/tmp/store")
        );
    }

    #[test]
    fn parses_boolean_values() {
        for value in ["1", "true", "YES", "on"] {
            assert_eq!(parse_bool(value), Some(true));
        }

        for value in ["0", "false", "NO", "off"] {
            assert_eq!(parse_bool(value), Some(false));
        }

        assert_eq!(parse_bool("maybe"), None);
    }
}
