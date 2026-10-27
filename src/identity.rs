use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use age::x25519;
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroizing;

use crate::config::{self, Config};
use crate::crypto;
use crate::error::{Error, Result};
use crate::fs as fsutil;

const IDENTITY_SIZE_LIMIT: usize = 64 * 1024;
const PASSPHRASE_SIZE_LIMIT: usize = 64 * 1024;

/// Plaintext and encrypted locations for the identity.
#[derive(Debug)]
pub struct IdentityPair {
    pub plaintext: PathBuf,
    pub encrypted: PathBuf,
}

/// Resolves the identity pair from configuration.
pub fn identity_pair(config: &Config) -> IdentityPair {
    let base = config
        .identity
        .clone()
        .unwrap_or_else(|| config.home.join("identity"));

    pair_from_path(&base)
}

fn pair_from_path(path: &Path) -> IdentityPair {
    let text = path.to_string_lossy();

    if text.ends_with(".txt") {
        IdentityPair {
            plaintext: path.to_path_buf(),
            encrypted: path.with_extension("age"),
        }
    } else if text.ends_with(".age") {
        IdentityPair {
            plaintext: path.with_extension("txt"),
            encrypted: path.to_path_buf(),
        }
    } else {
        IdentityPair {
            plaintext: path.with_extension("txt"),
            encrypted: path.with_extension("age"),
        }
    }
}

/// Loads the identity, decrypting it in memory when it is locked.
pub fn load_identity(config: &Config) -> Result<x25519::Identity> {
    let pair = identity_pair(config);

    if pair.plaintext.exists() {
        let contents = read_limited_private(&pair.plaintext, IDENTITY_SIZE_LIMIT)?;
        return crypto::parse_identity(&contents);
    }

    if pair.encrypted.exists() {
        let ciphertext = read_limited_private(&pair.encrypted, IDENTITY_SIZE_LIMIT)?;
        let passphrase = passphrase(config, false)?;
        let plaintext = crypto::decrypt_identity(passphrase, &ciphertext)?;
        return crypto::parse_identity(&plaintext);
    }

    Err(Error::IdentityNotFound)
}

/// Loads the recipient from configuration or derives it from the identity.
pub fn load_recipient(config: &Config) -> Result<x25519::Recipient> {
    match config.recipient.as_deref() {
        Some(value) => crypto::parse_recipient(value),
        None => Ok(crypto::recipient_for(&load_identity(config)?)),
    }
}

/// Creates a new identity and stores it in the requested state.
pub fn initialize(config: &Config, no_passphrase: bool, force: bool) -> Result<String> {
    let pair = identity_pair(config);

    if !force && (pair.plaintext.exists() || pair.encrypted.exists()) {
        return Err(Error::msg(
            "identity already exists; pass --force to overwrite it",
        ));
    }

    let (identity, recipient) = crypto::generate_identity();
    let recipient_text = recipient.to_string();

    if let Some(existing) = config.recipient.as_deref()
        && !force
        && existing != recipient_text
    {
        return Err(Error::msg(
            "config.toml already has a different recipient; pass --force to replace it",
        ));
    }

    if no_passphrase {
        write_plaintext_identity(&pair.plaintext, &identity)?;
        fsutil::remove_file_if_exists(&pair.encrypted)?;
    } else {
        let passphrase = passphrase(config, true)?;
        let secret = crypto::identity_secret(&identity);
        let contents = Zeroizing::new(format!(
            "# public key: {recipient_text}\n{}\n",
            secret.expose_secret()
        ));
        let ciphertext = crypto::encrypt_identity(passphrase, contents.as_bytes())?;
        fsutil::write_private_file_atomic(&pair.encrypted, &ciphertext)?;
        fsutil::remove_file_if_exists(&pair.plaintext)?;
    }

    config::set_recipient(&config.config_path, &recipient_text)?;

    Ok(recipient_text)
}

/// Encrypts the plaintext identity and removes it.
pub fn lock(config: &Config) -> Result<()> {
    let pair = identity_pair(config);

    if !pair.plaintext.exists() {
        if pair.encrypted.exists() {
            println!("Identity is already locked.");
            return Ok(());
        }

        return Err(Error::IdentityNotFound);
    }

    let contents = read_limited_private(&pair.plaintext, IDENTITY_SIZE_LIMIT)?;
    let identity = crypto::parse_identity(&contents)?;
    let secret = crypto::identity_secret(&identity);
    let passphrase = passphrase(config, true)?;
    let ciphertext = crypto::encrypt_identity(passphrase, secret.expose_secret().as_bytes())?;

    fsutil::write_private_file_atomic(&pair.encrypted, &ciphertext)?;
    fsutil::remove_file_if_exists(&pair.plaintext)?;

    println!("Identity locked.");
    Ok(())
}

/// Decrypts the identity to plaintext for subsequent runs.
pub fn unlock(config: &Config) -> Result<()> {
    let pair = identity_pair(config);

    if pair.plaintext.exists() {
        println!("Identity is already unlocked.");
        return Ok(());
    }

    if !pair.encrypted.exists() {
        return Err(Error::IdentityNotFound);
    }

    let ciphertext = read_limited_private(&pair.encrypted, IDENTITY_SIZE_LIMIT)?;
    let passphrase = passphrase(config, false)?;
    let plaintext = crypto::decrypt_identity(passphrase, &ciphertext)?;
    let identity = crypto::parse_identity(&plaintext)?;

    write_plaintext_identity(&pair.plaintext, &identity)?;
    println!(
        "Identity unlocked at {}. It is stored in plaintext.",
        pair.plaintext.display()
    );

    Ok(())
}

fn write_plaintext_identity(path: &Path, identity: &x25519::Identity) -> Result<()> {
    let recipient = crypto::recipient_for(identity).to_string();
    let secret = crypto::identity_secret(identity);
    let contents = Zeroizing::new(format!(
        "# public key: {recipient}\n{}\n",
        secret.expose_secret()
    ));

    fsutil::write_private_file_atomic(path, contents.as_bytes())
}

fn passphrase(config: &Config, confirm: bool) -> Result<SecretString> {
    if let Some(path) = config.identity_passphrase_file.as_deref() {
        return read_passphrase_file(path);
    }

    if config.no_prompt {
        return Err(Error::NoPassphrase);
    }

    if !std::io::stdin().is_terminal() {
        return Err(Error::NoPassphrase);
    }

    let first = rpassword::prompt_password("Passphrase: ")
        .map_err(|err| Error::msg(format!("could not read passphrase: {err}")))?;

    if first.is_empty() {
        return Err(Error::msg("passphrase must not be empty"));
    }

    if confirm {
        let second = rpassword::prompt_password("Confirm passphrase: ")
            .map_err(|err| Error::msg(format!("could not read passphrase: {err}")))?;

        if first != second {
            return Err(Error::msg("passphrases do not match"));
        }
    }

    Ok(SecretString::from(first))
}

fn read_passphrase_file(path: &Path) -> Result<SecretString> {
    let contents = read_limited_private(path, PASSPHRASE_SIZE_LIMIT)?;
    let text = std::str::from_utf8(&contents)
        .map_err(|_| Error::msg("passphrase file is not valid UTF-8"))?;
    let value = text.strip_suffix('\n').unwrap_or(text);
    let value = value.strip_suffix('\r').unwrap_or(value);

    if value.is_empty() {
        return Err(Error::msg("passphrase file is empty"));
    }

    Ok(SecretString::from(value.to_owned()))
}

fn read_limited_private(path: &Path, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
    let metadata = fs::metadata(path).map_err(|err| Error::io(path, err))?;

    if metadata.len() > limit as u64 {
        return Err(Error::msg(format!("{} is too large", path.display())));
    }

    fsutil::read_private_file(path).map(Zeroizing::new)
}
