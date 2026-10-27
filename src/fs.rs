use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

/// Reads a file after checking that only the owner can access it.
pub fn read_private_file(path: &Path) -> Result<Vec<u8>> {
    check_private_file(path)?;
    fs::read(path).map_err(|err| Error::io(path, err))
}

/// Checks that a file exists and is readable by its owner only.
pub fn check_private_file(path: &Path) -> Result<()> {
    let metadata = fs::metadata(path).map_err(|err| Error::io(path, err))?;

    if !metadata.is_file() {
        return Err(Error::msg(format!(
            "{} is not a regular file",
            path.display()
        )));
    }

    check_private_mode(path, &metadata, 0o600)
}

/// Checks that a directory exists and is accessible by its owner only.
pub fn check_private_dir(path: &Path) -> Result<()> {
    let metadata = fs::metadata(path).map_err(|err| Error::io(path, err))?;

    if !metadata.is_dir() {
        return Err(Error::msg(format!("{} is not a directory", path.display())));
    }

    check_private_mode(path, &metadata, 0o700)
}

/// Creates a private directory, or validates an existing one.
pub fn ensure_private_dir(path: &Path) -> Result<()> {
    if path.exists() {
        return check_private_dir(path);
    }

    create_private_dir_all(path)?;
    set_private_dir_permissions(path)
}

/// Writes a file atomically using a temporary file in the destination directory.
pub fn write_private_file_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::msg(format!("{} has no parent directory", path.display())))?;

    ensure_private_dir(parent)?;

    let mut temporary = tempfile::Builder::new()
        .prefix(".sheath-tmp-")
        .tempfile_in(parent)
        .map_err(|err| Error::io(parent, err))?;

    set_file_permissions(temporary.path(), 0o600)?;
    temporary
        .write_all(data)
        .map_err(|err| Error::io(temporary.path(), err))?;
    temporary
        .as_file_mut()
        .sync_all()
        .map_err(|err| Error::io(temporary.path(), err))?;

    let persisted = temporary
        .persist(path)
        .map_err(|err| Error::io(path, err.error))?;
    drop(persisted);

    set_file_permissions(path, 0o600)
}

/// Removes a file if it exists.
pub fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(Error::io(path, err)),
    }
}

/// Returns whether a directory exists and is private.
pub fn is_private_dir(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };

    if !metadata.is_dir() {
        return false;
    }

    #[cfg(unix)]
    {
        metadata.permissions().mode() & 0o077 == 0
    }

    #[cfg(not(unix))]
    {
        true
    }
}

/// Returns whether a file is executable.
pub fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };

    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        metadata.permissions().mode() & 0o111 != 0
    }

    #[cfg(not(unix))]
    {
        true
    }
}

fn check_private_mode(path: &Path, metadata: &fs::Metadata, expected: u32) -> Result<()> {
    #[cfg(unix)]
    {
        let found = metadata.permissions().mode() & 0o777;

        if found & 0o077 != 0 {
            return Err(Error::InsecurePermissions {
                path: path.to_path_buf(),
                expected,
                found,
            });
        }
    }

    #[cfg(not(unix))]
    {
        let _ = (metadata, expected);
    }

    Ok(())
}

#[cfg(unix)]
fn create_private_dir_all(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    builder.mode(0o700);
    builder.create(path).map_err(|err| Error::io(path, err))
}

#[cfg(not(unix))]
fn create_private_dir_all(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|err| Error::io(path, err))
}

#[cfg(unix)]
fn set_private_dir_permissions(path: &Path) -> Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|err| Error::io(path, err))
}

#[cfg(not(unix))]
fn set_private_dir_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn set_file_permissions(path: &Path, mode: u32) -> Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|err| Error::io(path, err))
}

#[cfg(not(unix))]
fn set_file_permissions(_path: &Path, _mode: u32) -> Result<()> {
    Ok(())
}

/// Creates a private directory and returns its path.
pub fn create_private_dir(path: &Path) -> Result<PathBuf> {
    ensure_private_dir(path)?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    #[test]
    fn creates_private_directories_and_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("private");

        ensure_private_dir(&path).expect("create directory");
        assert_eq!(
            fs::metadata(&path).expect("metadata").permissions().mode() & 0o777,
            0o700
        );

        let file = path.join("secret");
        write_private_file_atomic(&file, b"secret").expect("write file");
        assert_eq!(
            fs::metadata(&file).expect("metadata").permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(read_private_file(&file).expect("read file"), b"secret");
    }

    #[cfg(unix)]
    #[test]
    fn rejects_insecure_permissions() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("public");
        fs::create_dir(&path).expect("mkdir");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");

        assert!(check_private_dir(&path).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn atomic_write_replaces_symlinks_without_following_them() {
        let directory = tempfile::tempdir().expect("tempdir");
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).expect("chmod");
        let outside = directory.path().join("outside");
        let link = directory.path().join("link");
        fs::write(&outside, b"original").expect("write target");
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");

        write_private_file_atomic(&link, b"replacement").expect("write link");

        assert_eq!(fs::read(&outside).expect("read target"), b"original");
        assert_eq!(fs::read(&link).expect("read link"), b"replacement");
        assert!(
            !fs::symlink_metadata(&link)
                .expect("metadata")
                .file_type()
                .is_symlink()
        );
    }
}
