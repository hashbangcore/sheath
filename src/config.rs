use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml_edit::{DocumentMut, value};

use crate::error::{Error, Result};
use crate::fs as fsutil;
use crate::paths;

/// Contents of `config.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    pub store: Option<PathBuf>,
    pub identity: Option<PathBuf>,
    pub identity_passphrase_file: Option<PathBuf>,
    pub recipient: Option<String>,
    pub editor: Option<String>,
}

/// Fully resolved runtime configuration.
#[derive(Debug)]
pub struct Config {
    pub home: PathBuf,
    pub config_path: PathBuf,
    pub store: PathBuf,
    pub identity: Option<PathBuf>,
    pub identity_passphrase_file: Option<PathBuf>,
    pub recipient: Option<String>,
    pub editor: Option<String>,
    pub no_prompt: bool,
}

impl Config {
    /// Loads configuration, combining environment variables and `config.toml`.
    pub fn load(cli_config: Option<&Path>) -> Result<Self> {
        let home = paths::home()?;
        let config_path = paths::config_path(&home, cli_config)?;
        let file = load_file(&config_path)?;

        let store = match env::var_os("SHEATH_STORE") {
            Some(value) => paths::resolve_from(&home, Path::new(&value))?,
            None => match file.store.as_deref() {
                Some(path) => paths::resolve_from(&home, path)?,
                None => home.join("store"),
            },
        };

        let identity = match env::var_os("SHEATH_IDENTITY") {
            Some(value) => Some(paths::resolve_from(&home, Path::new(&value))?),
            None => file
                .identity
                .as_deref()
                .map(|path| paths::resolve_from(&home, path))
                .transpose()?,
        };

        let identity_passphrase_file = match env::var_os("SHEATH_IDENTITY_PASSPHRASE_FILE") {
            Some(value) => Some(paths::resolve_from(&home, Path::new(&value))?),
            None => file
                .identity_passphrase_file
                .as_deref()
                .map(|path| paths::resolve_from(&home, path))
                .transpose()?,
        };

        let recipient = env::var("SHEATH_RECIPIENT")
            .ok()
            .filter(|value| !value.is_empty())
            .or(file.recipient);

        let editor = env::var("SHEATH_EDITOR")
            .ok()
            .filter(|value| !value.is_empty())
            .or(file.editor)
            .or_else(|| env::var("VISUAL").ok().filter(|value| !value.is_empty()))
            .or_else(|| env::var("EDITOR").ok().filter(|value| !value.is_empty()))
            .or_else(|| Some("vi".to_owned()));

        let no_prompt = paths::env_bool("SHEATH_NO_PROMPT")?.unwrap_or(false);

        Ok(Self {
            home,
            config_path,
            store,
            identity,
            identity_passphrase_file,
            recipient,
            editor,
            no_prompt,
        })
    }
}

fn load_file(path: &Path) -> Result<FileConfig> {
    if !path.exists() {
        return Ok(FileConfig::default());
    }

    fsutil::check_private_file(path)?;
    let contents = fs::read_to_string(path).map_err(|err| Error::io(path, err))?;

    toml::from_str(&contents).map_err(|err| Error::toml(path, err))
}

/// Writes the recipient to `config.toml` without discarding user formatting.
pub fn set_recipient(path: &Path, recipient: &str) -> Result<()> {
    let mut document = if path.exists() {
        fsutil::check_private_file(path)?;
        let contents = fs::read_to_string(path).map_err(|err| Error::io(path, err))?;
        contents
            .parse::<DocumentMut>()
            .map_err(|err| Error::msg(format!("{}: {err}", path.display())))?
    } else {
        DocumentMut::new()
    };

    document["recipient"] = value(recipient);
    fsutil::write_private_file_atomic(path, document.to_string().as_bytes())
}
