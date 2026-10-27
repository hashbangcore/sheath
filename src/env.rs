use std::ffi::{OsStr, OsString};
use std::process::Command;

use zeroize::Zeroizing;

use crate::dotenv::Entry;

const CONTROL_PREFIX: &str = "SHEATH_";

/// Environment entries loaded from a profile. Values are wiped on drop.
pub struct SecretEnv {
    entries: Vec<(String, Zeroizing<String>)>,
}

impl SecretEnv {
    /// Creates an empty environment.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Builds an environment from parsed profile entries.
    pub fn from_entries(entries: Vec<Entry>) -> Self {
        Self {
            entries: entries
                .into_iter()
                .map(|entry| (entry.key, entry.value))
                .collect(),
        }
    }

    /// Adds or replaces an entry.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();

        if let Some(existing) = self.entries.iter_mut().find(|entry| entry.0 == key) {
            existing.1 = Zeroizing::new(value.into());
        } else {
            self.entries.push((key, Zeroizing::new(value.into())));
        }
    }

    /// Returns a value by key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.0 == key)
            .map(|entry| entry.1.as_str())
    }

    /// Iterates over key/value pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|entry| (entry.0.as_str(), entry.1.as_str()))
    }

    /// Returns whether the environment is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for SecretEnv {
    fn default() -> Self {
        Self::new()
    }
}

/// A plan for building the child environment.
pub struct EnvPlan<'a> {
    profile: &'a SecretEnv,
    clean: bool,
}

impl<'a> EnvPlan<'a> {
    /// Creates an environment plan.
    pub fn new(profile: &'a SecretEnv, clean: bool) -> Self {
        Self { profile, clean }
    }

    /// Builds the child environment without leaking `SHEATH_*` control variables.
    pub fn apply(&self, command: &mut Command) {
        command.env_clear();

        if !self.clean {
            for (key, value) in std::env::vars_os() {
                if !is_control_var(&key) {
                    command.env(key, value);
                }
            }
        }

        for (key, value) in self.profile.iter() {
            command.env(key, value);
        }
    }

    /// Resolves an effective variable: profile first, then the parent.
    pub fn effective_var(&self, name: &str) -> Option<OsString> {
        if let Some(value) = self.profile.get(name) {
            return Some(OsString::from(value));
        }

        if self.clean {
            None
        } else {
            std::env::var_os(name)
        }
    }

    /// Returns the effective `PATH`, if any.
    pub fn effective_path(&self) -> Option<OsString> {
        self.effective_var("PATH")
    }

    /// Returns whether the plan runs without inherited variables.
    pub fn is_clean(&self) -> bool {
        self.clean
    }
}

/// Returns whether an environment variable is a sheath control variable.
pub fn is_control_var(key: &OsStr) -> bool {
    key.to_string_lossy().starts_with(CONTROL_PREFIX)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn last_insert_wins() {
        let mut environment = SecretEnv::new();
        environment.insert("FOO", "first");
        environment.insert("FOO", "second");

        assert_eq!(environment.get("FOO"), Some("second"));
    }

    #[test]
    fn clean_plan_only_exposes_profile_values() {
        let mut environment = SecretEnv::new();
        environment.insert("PATH", "/profile/bin");
        let plan = EnvPlan::new(&environment, true);

        assert_eq!(plan.effective_path(), Some(OsString::from("/profile/bin")));
        assert_eq!(plan.effective_var("MISSING"), None);
        assert!(plan.is_clean());
    }

    #[test]
    fn apply_clears_inherited_values_in_clean_mode() {
        let mut environment = SecretEnv::new();
        environment.insert("FOO", "bar");
        let plan = EnvPlan::new(&environment, true);
        let mut command = Command::new("true");

        plan.apply(&mut command);

        let variables: Vec<(OsString, Option<OsString>)> = command
            .get_envs()
            .map(|(key, value)| (key.to_owned(), value.map(ToOwned::to_owned)))
            .collect();

        assert_eq!(
            variables,
            vec![(OsString::from("FOO"), Some(OsString::from("bar")))]
        );
    }

    #[test]
    fn recognizes_control_variables() {
        assert!(is_control_var(OsStr::new("SHEATH_HOME")));
        assert!(is_control_var(OsStr::new("SHEATH_NO_PROMPT")));
        assert!(!is_control_var(OsStr::new("PATH")));
        assert!(!is_control_var(OsStr::new("sheath_home")));
    }
}
