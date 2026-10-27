#![allow(dead_code)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicUsize, Ordering};

use assert_cmd::Command;
use tempfile::TempDir;

static EDITOR_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Isolated `SHEATH_HOME` for one test.
pub struct TestHome {
    pub directory: TempDir,
    pub home: PathBuf,
}

impl TestHome {
    pub fn new() -> Self {
        let directory = tempfile::tempdir().expect("tempdir");
        let home = directory.path().join("home");
        fs::create_dir(&home).expect("create home");
        chmod(&home, 0o700);

        Self { directory, home }
    }

    pub fn command(&self) -> Command {
        let mut command = Command::cargo_bin("sheath").expect("binary");
        command.env("SHEATH_HOME", &self.home);
        command.env_remove("SHEATH_CONFIG");
        command.env_remove("SHEATH_STORE");
        command.env_remove("SHEATH_IDENTITY");
        command.env_remove("SHEATH_IDENTITY_PASSPHRASE_FILE");
        command.env_remove("SHEATH_RECIPIENT");
        command.env_remove("SHEATH_EDITOR");
        command.env_remove("SHEATH_NO_PROMPT");
        command
    }

    pub fn run(&self, arguments: &[&str]) -> Output {
        self.command().args(arguments).output().expect("run sheath")
    }

    pub fn run_ok(&self, arguments: &[&str]) -> Output {
        let output = self.run(arguments);
        assert_success(&output);
        output
    }

    pub fn init(&self) {
        self.run_ok(&["init", "--no-passphrase"]);
    }

    pub fn store(&self) -> PathBuf {
        self.home.join("store")
    }

    pub fn profile_path(&self, name: &str) -> PathBuf {
        self.store().join(format!("{name}.age"))
    }

    pub fn edit(&self, name: &str, content: &str) -> Output {
        let editor = self.editor_script(content);
        self.command()
            .env("SHEATH_EDITOR", &editor)
            .args(["edit", name])
            .output()
            .expect("run edit")
    }

    pub fn edit_ok(&self, name: &str, content: &str) {
        let output = self.edit(name, content);
        assert_success(&output);
    }

    pub fn editor_script(&self, content: &str) -> PathBuf {
        let id = EDITOR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = self.directory.path().join(format!("editor-{id}.sh"));
        let script = format!("#!/bin/sh\ncat > \"$1\" <<'SHEATH_EOF'\n{content}\nSHEATH_EOF\n");
        fs::write(&path, script).expect("write editor");
        chmod(&path, 0o700);
        path
    }

    pub fn failing_editor(&self) -> PathBuf {
        let id = EDITOR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = self
            .directory
            .path()
            .join(format!("failing-editor-{id}.sh"));
        fs::write(&path, "#!/bin/sh\nexit 7\n").expect("write editor");
        chmod(&path, 0o700);
        path
    }

    pub fn noop_editor(&self) -> PathBuf {
        let id = EDITOR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = self.directory.path().join(format!("noop-editor-{id}.sh"));
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write editor");
        chmod(&path, 0o700);
        path
    }

    pub fn write_private(&self, path: &Path, contents: &[u8]) {
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, contents).expect("write");
        chmod(path, 0o600);
    }
}

pub fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
}

pub fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "status: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn assert_failure(output: &Output) {
    assert!(
        !output.status.success(),
        "expected failure\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
