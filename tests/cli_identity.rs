#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::{TestHome, assert_failure, assert_success, chmod, stderr, stdout};

#[test]
fn init_no_passphrase_creates_a_plaintext_identity() {
    let test = TestHome::new();
    let output = test.run(&["init", "--no-passphrase"]);

    assert_success(&output);
    assert!(test.home.join("identity.txt").exists());
    assert!(!test.home.join("identity.age").exists());
    assert_eq!(
        fs::metadata(test.home.join("identity.txt"))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(test.home.join("config.toml"))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(test.store())
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}

#[test]
fn init_refuses_to_overwrite_an_identity_without_force() {
    let test = TestHome::new();
    test.init();

    let output = test.run(&["init", "--no-passphrase"]);
    assert_failure(&output);

    let output = test.run(&["init", "--no-passphrase", "--force"]);
    assert_success(&output);
}

#[test]
fn init_without_a_passphrase_or_terminal_fails() {
    let test = TestHome::new();
    let output = test.run(&["init"]);

    assert_failure(&output);
    assert!(stderr(&output).contains("no passphrase available"));
    assert!(!test.home.join("identity.age").exists());
    assert!(!test.home.join("identity.txt").exists());
}

#[test]
fn locked_identity_works_for_profile_unlock_and_lock() {
    let test = TestHome::new();
    let passphrase = test.directory.path().join("passphrase");
    test.write_private(&passphrase, b"correct horse battery staple\n");

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args(["init"])
        .output()
        .expect("run init");
    assert_success(&output);
    assert!(test.home.join("identity.age").exists());
    assert!(!test.home.join("identity.txt").exists());

    test.edit_ok("prod", "FOO=bar\n");

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args([
            "profile",
            "prod",
            "--",
            "/bin/sh",
            "-c",
            "printf '%s' \"$FOO\"",
        ])
        .output()
        .expect("run profile");
    assert_success(&output);
    assert_eq!(stdout(&output), "bar");
    assert!(
        !test.home.join("identity.txt").exists(),
        "profile must not write the plaintext identity"
    );

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args(["unlock"])
        .output()
        .expect("run unlock");
    assert_success(&output);
    assert!(test.home.join("identity.txt").exists());
    assert_eq!(
        fs::metadata(test.home.join("identity.txt"))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args(["lock"])
        .output()
        .expect("run lock");
    assert_success(&output);
    assert!(!test.home.join("identity.txt").exists());
    assert!(test.home.join("identity.age").exists());
}

#[test]
fn wrong_passphrases_do_not_execute_the_program() {
    let test = TestHome::new();
    let passphrase = test.directory.path().join("passphrase");
    test.write_private(&passphrase, b"correct horse battery staple\n");

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args(["init"])
        .output()
        .expect("run init");
    assert_success(&output);
    test.edit_ok("prod", "FOO=bar\n");

    let wrong = test.directory.path().join("wrong");
    test.write_private(&wrong, b"wrong passphrase\n");
    let marker = test.directory.path().join("marker");

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &wrong)
        .args([
            "profile",
            "prod",
            "--",
            "/bin/sh",
            "-c",
            &format!("touch {}", marker.display()),
        ])
        .output()
        .expect("run profile");

    assert_failure(&output);
    assert!(!marker.exists());
}

#[test]
fn locked_identity_reports_missing_prompts_and_insecure_files() {
    let test = TestHome::new();
    let passphrase = test.directory.path().join("passphrase");
    test.write_private(&passphrase, b"correct horse battery staple\n");

    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args(["init"])
        .output()
        .expect("run init");
    assert_success(&output);
    test.edit_ok("prod", "FOO=bar\n");

    let marker = test.directory.path().join("marker");
    let output = test
        .command()
        .env("SHEATH_NO_PROMPT", "1")
        .args([
            "profile",
            "prod",
            "--",
            "/bin/sh",
            "-c",
            &format!("touch {}", marker.display()),
        ])
        .output()
        .expect("run profile");

    assert_failure(&output);
    assert!(!marker.exists());
    assert!(stderr(&output).contains("no passphrase available"));

    chmod(&passphrase, 0o644);
    let output = test
        .command()
        .env("SHEATH_IDENTITY_PASSPHRASE_FILE", &passphrase)
        .args([
            "profile",
            "prod",
            "--",
            "/bin/sh",
            "-c",
            &format!("touch {}", marker.display()),
        ])
        .output()
        .expect("run profile");

    assert_failure(&output);
    assert!(!marker.exists());
    assert!(stderr(&output).contains("insecure permissions"));
}
