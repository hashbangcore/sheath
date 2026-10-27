#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;

use common::{TestHome, assert_failure, assert_success, chmod, stderr, stdout};
use sheath::config::FileConfig;
use sheath::crypto;

#[test]
fn injects_profile_environment_and_filters_control_variables() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=bar\nAPI_URL=https://example.test\n");

    let mut command = test.command();
    command
        .env("SHEATH_CONFIG", test.home.join("config.toml"))
        .env("SHEATH_STORE", test.store())
        .env("SHEATH_IDENTITY", test.home.join("identity.txt"))
        .env(
            "SHEATH_IDENTITY_PASSPHRASE_FILE",
            test.home.join("missing-passphrase"),
        )
        .env("SHEATH_EDITOR", "true")
        .env("SHEATH_NO_PROMPT", "1")
        .args([
            "profile",
            "prod",
            "--",
            "/bin/sh",
            "-c",
            concat!(
                "printf '%s|%s|%s|%s|%s|%s|%s|%s|%s' ",
                "\"$FOO\" \"$API_URL\" ",
                "\"${SHEATH_HOME-unset}\" \"${SHEATH_CONFIG-unset}\" ",
                "\"${SHEATH_STORE-unset}\" \"${SHEATH_IDENTITY-unset}\" ",
                "\"${SHEATH_IDENTITY_PASSPHRASE_FILE-unset}\" ",
                "\"${SHEATH_EDITOR-unset}\" \"${SHEATH_NO_PROMPT-unset}\""
            ),
        ]);

    let output = command.output().expect("run profile");
    assert_success(&output);
    assert_eq!(
        stdout(&output),
        "bar|https://example.test|unset|unset|unset|unset|unset|unset|unset"
    );
}

#[test]
fn a_profile_can_define_a_control_variable() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("control", "SHEATH_HOME=from-profile\n");

    let output = test.run(&[
        "profile",
        "control",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s' \"$SHEATH_HOME\"",
    ]);

    assert_success(&output);
    assert_eq!(stdout(&output), "from-profile");
}

#[test]
fn clean_mode_removes_the_parent_environment() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("clean", "ONLY=profile\nPATH=/usr/bin:/bin\n");

    let output = test.run(&[
        "profile",
        "--clean",
        "clean",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s|%s|%s|%s' \"$ONLY\" \"$PATH\" \"${HOME-unset}\" \"${SHEATH_HOME-unset}\"",
    ]);

    assert_success(&output);
    assert_eq!(stdout(&output), "profile|/usr/bin:/bin|unset|unset");
}

#[test]
fn resolves_programs_with_the_profile_path() {
    let test = TestHome::new();
    test.init();

    let bin = test.directory.path().join("bin");
    fs::create_dir(&bin).expect("mkdir bin");
    let program = bin.join("hello");
    fs::write(&program, "#!/bin/sh\nprintf 'from-profile-path\\n'\n").expect("write program");
    chmod(&program, 0o700);

    test.edit_ok("path", &format!("PATH={}\n", bin.display()));

    let output = test.run(&["profile", "--clean", "path", "hello"]);

    assert_success(&output);
    assert_eq!(stdout(&output), "from-profile-path\n");
}

#[test]
fn missing_profiles_do_not_execute_the_program() {
    let test = TestHome::new();
    test.init();
    let marker = test.directory.path().join("marker");

    let output = test.run(&[
        "profile",
        "missing",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn corrupt_profiles_do_not_execute_the_program() {
    let test = TestHome::new();
    test.init();
    let marker = test.directory.path().join("marker");
    test.write_private(&test.profile_path("corrupt"), b"not an age file");

    let output = test.run(&[
        "profile",
        "corrupt",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn invalid_profiles_do_not_execute_the_program() {
    let test = TestHome::new();
    test.init();
    let config: FileConfig =
        toml::from_str(&fs::read_to_string(test.home.join("config.toml")).expect("read config"))
            .expect("parse config");
    let recipient = crypto::parse_recipient(
        config
            .recipient
            .as_deref()
            .expect("recipient should be configured"),
    )
    .expect("parse recipient");
    let ciphertext =
        crypto::encrypt_profile(&recipient, b"INVALID LINE\n").expect("encrypt profile");
    test.write_private(&test.profile_path("invalid"), &ciphertext);
    let marker = test.directory.path().join("marker");

    let output = test.run(&[
        "profile",
        "invalid",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
    assert!(stderr(&output).contains("line 1"));
}

#[test]
fn profile_files_must_be_private() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=bar\n");
    let marker = test.directory.path().join("marker");
    chmod(&test.profile_path("prod"), 0o644);

    let output = test.run(&[
        "profile",
        "prod",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn identity_files_must_be_private() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=bar\n");
    chmod(&test.home.join("identity.txt"), 0o644);
    let marker = test.directory.path().join("marker");

    let output = test.run(&[
        "profile",
        "prod",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn propagates_the_child_exit_code() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "");

    let output = test.run(&["profile", "prod", "--", "/bin/sh", "-c", "exit 42"]);

    assert_eq!(output.status.code(), Some(42));
}

#[test]
fn reports_a_missing_program() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "PATH=/nonexistent\n");

    let output = test.run(&["profile", "prod", "definitely-not-a-program"]);

    assert_failure(&output);
    assert!(stderr(&output).contains("program not found"));
}

#[test]
fn clean_mode_resolves_a_program_from_parent_path_without_passing_path() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=bar\n");

    let bin = test.directory.path().join("parent-bin");
    fs::create_dir(&bin).expect("mkdir bin");
    let env_program = std::env::split_paths(&std::env::var_os("PATH").expect("parent PATH"))
        .map(|directory| directory.join("env"))
        .find(|path| path.is_file())
        .expect("find env executable");
    std::os::unix::fs::symlink(env_program, bin.join("env")).expect("symlink env");

    let output = test
        .command()
        .env("PATH", &bin)
        .args(["profile", "--clean", "prod", "--", "env"])
        .output()
        .expect("run profile");

    assert_success(&output);
    let environment = stdout(&output);
    assert!(environment.contains("FOO=bar"));
    assert!(!environment.lines().any(|line| line.starts_with("PATH=")));
}

#[test]
fn clean_mode_does_not_fall_back_to_parent_path_when_profile_path_is_set() {
    let test = TestHome::new();
    test.init();
    let empty_bin = test.directory.path().join("empty-bin");
    fs::create_dir(&empty_bin).expect("mkdir empty bin");
    test.edit_ok("prod", &format!("PATH={}\n", empty_bin.display()));

    let output = test
        .command()
        .args(["profile", "--clean", "prod", "--", "env"])
        .output()
        .expect("run profile");

    assert_failure(&output);
    assert!(stderr(&output).contains("program not found: env"));
}

#[test]
fn rejects_path_traversal_and_hidden_profiles() {
    let test = TestHome::new();
    test.init();
    let marker = test.directory.path().join("marker");

    for name in ["../outside", "/absolute", ".hidden", "prod/../outside"] {
        let output = test.run(&[
            "profile",
            name,
            "--",
            "/bin/sh",
            "-c",
            &format!("touch {}", marker.display()),
        ]);

        assert_failure(&output);
        assert!(!marker.exists(), "{name} should not execute");
    }
}

#[test]
fn rejects_symlink_escapes_from_the_store() {
    let test = TestHome::new();
    test.init();
    let outside = test.directory.path().join("outside");
    fs::create_dir(&outside).expect("mkdir outside");
    std::os::unix::fs::symlink(&outside, test.store().join("escape")).expect("symlink");
    let marker = test.directory.path().join("marker");

    let output = test.run(&[
        "profile",
        "escape/app",
        "--",
        "/bin/sh",
        "-c",
        &format!("touch {}", marker.display()),
    ]);

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn does_not_create_dotenv_files() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=bar\n");

    let mut command = test.command();
    command.current_dir(test.directory.path()).args([
        "profile",
        "prod",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s' \"$FOO\"",
    ]);

    let output = command.output().expect("run profile");
    assert_success(&output);
    assert_eq!(stdout(&output), "bar");

    assert!(!test.home.join(".env").exists());
    assert!(!test.store().join(".env").exists());
    assert!(!Path::new(test.directory.path()).join(".env").exists());
}
