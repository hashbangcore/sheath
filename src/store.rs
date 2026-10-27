use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};
use crate::fs as fsutil;

/// A validated profile name relative to the store root.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ProfileName(String);

impl ProfileName {
    /// Validates a user-supplied profile name.
    pub fn parse(input: &str) -> Result<Self> {
        if input.is_empty() || input.contains('\0') {
            return Err(Error::InvalidProfile(input.to_owned()));
        }

        let name = input.strip_suffix(".age").unwrap_or(input);

        if name.is_empty()
            || name.starts_with('/')
            || name.ends_with('/')
            || name.contains("//")
            || name.split('/').any(str::is_empty)
        {
            return Err(Error::InvalidProfile(input.to_owned()));
        }

        let path = Path::new(name);

        for component in path.components() {
            match component {
                Component::Normal(part) => {
                    let text = part.to_string_lossy();

                    if text.starts_with('.') || text.chars().any(char::is_control) {
                        return Err(Error::InvalidProfile(input.to_owned()));
                    }
                }
                _ => return Err(Error::InvalidProfile(input.to_owned())),
            }
        }

        Ok(Self(name.to_owned()))
    }

    /// Returns the normalized profile name.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the encrypted file path inside `root`.
    fn path_in(&self, root: &Path) -> PathBuf {
        root.join(format!("{}.age", self.0))
    }
}

impl fmt::Display for ProfileName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Filesystem-backed profile store.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Creates a store rooted at `root`.
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Returns the store root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Validates that the store exists and has private permissions.
    pub fn ensure(&self) -> Result<()> {
        if !self.root.exists() {
            return Err(Error::msg(format!(
                "store not found: {}; run `sheath init` first",
                self.root.display()
            )));
        }

        fsutil::check_private_dir(&self.root)
    }

    /// Lists all profiles, sorted lexicographically.
    pub fn list(&self) -> Result<Vec<ProfileName>> {
        self.ensure()?;
        let mut profiles = Vec::new();
        walk(&self.root, &self.root, &mut profiles)?;
        profiles.sort();
        Ok(profiles)
    }

    /// Resolves a profile path and rejects symlink escapes.
    pub fn path_for(&self, name: &ProfileName) -> Result<PathBuf> {
        self.ensure()?;

        let root = self
            .root
            .canonicalize()
            .map_err(|err| Error::io(&self.root, err))?;

        let path = name.path_in(&self.root);
        let relative = path
            .strip_prefix(&self.root)
            .map_err(|_| Error::InvalidProfile(name.as_str().to_owned()))?;
        let mut current = self.root.clone();

        for component in relative.components() {
            current.push(component.as_os_str());

            if current.exists() {
                let canonical = current
                    .canonicalize()
                    .map_err(|err| Error::io(&current, err))?;

                if !canonical.starts_with(&root) {
                    return Err(Error::InvalidProfile(name.as_str().to_owned()));
                }
            }
        }

        Ok(path)
    }

    /// Reads the encrypted bytes of a profile.
    pub fn read_encrypted(&self, name: &ProfileName) -> Result<Vec<u8>> {
        let path = self.path_for(name)?;

        match fsutil::read_private_file(&path) {
            Ok(contents) => Ok(contents),
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                Err(Error::ProfileNotFound(name.to_string()))
            }
            Err(err) => Err(err),
        }
    }

    /// Writes encrypted bytes atomically.
    pub fn write_encrypted(&self, name: &ProfileName, contents: &[u8]) -> Result<()> {
        let path = self.path_for(name)?;
        fsutil::write_private_file_atomic(&path, contents)
    }

    /// Permanently removes a profile and returns its path.
    pub fn remove_encrypted(&self, name: &ProfileName) -> Result<PathBuf> {
        let path = self.path_for(name)?;
        fsutil::check_private_file(&path).map_err(|error| map_missing_profile(error, name))?;

        fs::remove_file(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::ProfileNotFound(name.to_string())
            } else {
                Error::io(&path, error)
            }
        })?;

        Ok(path)
    }

    /// Returns whether a profile exists.
    pub fn exists(&self, name: &ProfileName) -> bool {
        name.path_in(&self.root).exists()
    }
}

fn map_missing_profile(error: Error, name: &ProfileName) -> Error {
    match error {
        Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            Error::ProfileNotFound(name.to_string())
        }
        error => error,
    }
}

fn walk(root: &Path, directory: &Path, profiles: &mut Vec<ProfileName>) -> Result<()> {
    let entries = fs::read_dir(directory).map_err(|err| Error::io(directory, err))?;

    for entry in entries {
        let entry = entry.map_err(|err| Error::io(directory, err))?;
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();

        if file_name.starts_with('.') {
            continue;
        }

        let file_type = entry
            .file_type()
            .map_err(|err| Error::io(entry.path(), err))?;

        if file_type.is_dir() {
            walk(root, &entry.path(), profiles)?;
        } else if file_type.is_file() {
            let Some(profile) = file_name.strip_suffix(".age") else {
                continue;
            };

            if profile.is_empty() {
                continue;
            }

            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|_| Error::msg("profile escaped the store"))?;
            let relative = relative.to_string_lossy();
            let relative = relative.strip_suffix(".age").unwrap_or(&relative);

            if let Ok(profile) = ProfileName::parse(relative) {
                profiles.push(profile);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    fn chmod_private(path: &Path) {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("chmod");
    }

    #[cfg(not(unix))]
    fn chmod_private(_path: &Path) {}

    #[test]
    fn accepts_valid_profile_names() {
        for name in ["dev", "prod/cliente01", "a/b/c"] {
            assert_eq!(
                ProfileName::parse(name)
                    .expect("name should be valid")
                    .as_str(),
                name
            );
        }
    }

    #[test]
    fn strips_the_age_suffix() {
        let name = ProfileName::parse("prod/app.age").expect("name should be valid");
        assert_eq!(name.as_str(), "prod/app");
    }

    #[test]
    fn rejects_unsafe_profile_names() {
        for name in [
            "",
            "/absolute",
            "../outside",
            "a/../b",
            "a//b",
            "a/",
            ".hidden",
            "a/.hidden",
            "a.age/.hidden",
        ] {
            assert!(
                ProfileName::parse(name).is_err(),
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn rejects_nul_in_profile_names() {
        assert!(ProfileName::parse("a\0b").is_err());
    }

    #[test]
    fn lists_sorted_profiles_and_skips_non_profiles() {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        chmod_private(root);

        for path in ["prod/b.age", "dev.age", "prod/a.age", ".hidden.age"] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            fs::write(&path, b"encrypted").expect("write");
        }

        fs::write(root.join("README"), b"not a profile").expect("write");
        fs::write(root.join("temp.tmp"), b"temporary").expect("write");
        fs::write(root.join("bad\nname.age"), b"control").expect("write");

        let store = Store::new(root.to_path_buf());
        let names: Vec<String> = store
            .list()
            .expect("list should succeed")
            .into_iter()
            .map(|name| name.to_string())
            .collect();

        assert_eq!(names, vec!["dev", "prod/a", "prod/b"]);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escapes() {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path().join("store");
        let outside = directory.path().join("outside");
        fs::create_dir(&root).expect("mkdir store");
        fs::create_dir(&outside).expect("mkdir outside");
        chmod_private(&root);

        std::os::unix::fs::symlink(&outside, root.join("escape")).expect("symlink");

        let store = Store::new(root);
        let name = ProfileName::parse("escape/app").expect("name");

        assert!(store.path_for(&name).is_err());
    }
}
