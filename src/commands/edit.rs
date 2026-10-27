use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::NamedTempFile;
use zeroize::Zeroizing;

use crate::config::Config;
use crate::crypto;
use crate::dotenv::{self, MAX_PROFILE_SIZE};
use crate::error::{Error, Result};
use crate::fs as fsutil;
use crate::identity;
use crate::store::{ProfileName, Store};

/// Creates or edits a profile through the user's editor.
pub fn run(config: &Config, profile: &str) -> Result<()> {
    let name = ProfileName::parse(profile)?;
    let store = Store::new(config.store.clone());
    store.ensure()?;

    let recipient = identity::load_recipient(config)?;
    let initial = if store.exists(&name) {
        let ciphertext = store.read_encrypted(&name)?;
        let identity = identity::load_identity(config)?;
        crypto::decrypt_profile(&identity, &ciphertext)?
    } else {
        Zeroizing::new(format!("# Profile: {name}\n# Format: KEY=VALUE\n").into_bytes())
    };

    let temporary = create_temporary(&name, &initial)?;

    loop {
        let status = edit_file(config, temporary.path())?;

        if !status.success() {
            return Err(Error::EditorFailed(status.to_string()));
        }

        let contents = read_temporary(temporary.path())?;
        let text = std::str::from_utf8(contents.as_slice())
            .map_err(|_| Error::Parse(format!("{name}: profile is not valid UTF-8")))?;

        match dotenv::parse(text) {
            Ok(_) => {
                let ciphertext = crypto::encrypt_profile(&recipient, contents.as_slice())?;
                store.write_encrypted(&name, &ciphertext)?;
                println!("Saved profile {name}.");
                return Ok(());
            }
            Err(err) => {
                eprintln!("{name}: {err}");

                if !io::stdin().is_terminal() || !confirm("Reopen editor? [Y/n] ")? {
                    return Err(Error::Parse(format!("{name}: {err}")));
                }
            }
        }
    }
}

fn create_temporary(name: &ProfileName, contents: &[u8]) -> Result<NamedTempFile> {
    let directory = temporary_directory();
    let mut temporary = tempfile::Builder::new()
        .prefix(&format!("sheath-{}-", name.as_str().replace('/', "-")))
        .suffix(".env")
        .tempfile_in(&directory)
        .map_err(|err| Error::io(&directory, err))?;

    set_private_permissions(temporary.path())?;
    temporary
        .write_all(contents)
        .map_err(|err| Error::io(temporary.path(), err))?;
    temporary
        .as_file_mut()
        .flush()
        .map_err(|err| Error::io(temporary.path(), err))?;

    Ok(temporary)
}

fn temporary_directory() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(value) => {
            let path = PathBuf::from(value);

            if path.is_absolute() && fsutil::is_private_dir(&path) {
                path
            } else {
                std::env::temp_dir()
            }
        }
        None => std::env::temp_dir(),
    }
}

fn edit_file(config: &Config, path: &Path) -> Result<std::process::ExitStatus> {
    let editor = config.editor.as_deref().unwrap_or("vi");
    let mut words = shell_words::split(editor)
        .map_err(|err| Error::msg(format!("invalid editor command: {err}")))?;

    if words.is_empty() {
        return Err(Error::msg("editor command is empty"));
    }

    let program = words.remove(0);
    Command::new(&program)
        .args(words)
        .arg(path)
        .status()
        .map_err(|err| Error::msg(format!("could not run editor {program}: {err}")))
}

fn read_temporary(path: &Path) -> Result<Zeroizing<Vec<u8>>> {
    let metadata = fs::metadata(path).map_err(|err| Error::io(path, err))?;

    if metadata.len() > MAX_PROFILE_SIZE as u64 {
        return Err(Error::Parse("profile is larger than 1 MiB".to_owned()));
    }

    fs::read(path)
        .map(Zeroizing::new)
        .map_err(|err| Error::io(path, err))
}

fn confirm(prompt: &str) -> Result<bool> {
    eprint!("{prompt}");
    io::stderr()
        .flush()
        .map_err(|err| Error::msg(format!("could not write prompt: {err}")))?;

    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|err| Error::msg(format!("could not read answer: {err}")))?;

    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "" | "y" | "yes"
    ))
}

#[cfg(unix)]
fn set_private_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|err| Error::io(path, err))
}

#[cfg(not(unix))]
fn set_private_permissions(_path: &Path) -> Result<()> {
    Ok(())
}
