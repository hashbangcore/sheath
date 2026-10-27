#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use assert_cmd::Command;
use common::{TestHome, assert_failure, assert_success, chmod, stderr};

#[test]
fn the_cli_config_argument_wins_over_the_environment() {
    let test = TestHome::new();
    let cli_config = test.home.join("cli.toml");
    let env_config = test.home.join("env.toml");
    test.write_private(&cli_config, b"store = \"cli-store\"\n");
    test.write_private(&env_config, b"store = \"env-store\"\n");

    let output = test
        .command()
        .env("SHEATH_CONFIG", &env_config)
        .args([
            "init",
            "--no-passphrase",
            "-c",
            cli_config.to_str().expect("path"),
        ])
        .output()
        .expect("run init");

    assert_success(&output);
    assert!(test.home.join("cli-store").exists());
    assert!(!test.home.join("env-store").exists());
}

#[test]
fn a_relative_sheath_home_is_resolved_against_the_working_directory() {
    let test = TestHome::new();
    let mut command = Command::cargo_bin("sheath").expect("binary");
    command
        .current_dir(test.directory.path())
        .env("SHEATH_HOME", "relative-home")
        .env_remove("SHEATH_CONFIG")
        .env_remove("SHEATH_STORE")
        .env_remove("SHEATH_IDENTITY")
        .args(["init", "--no-passphrase"]);

    let output = command.output().expect("run init");

    assert_success(&output);
    let home = test.directory.path().join("relative-home");
    assert!(home.join("store").exists());
    assert_eq!(
        fs::metadata(&home).expect("metadata").permissions().mode() & 0o777,
        0o700
    );
}

#[test]
fn config_paths_are_relative_to_the_sheath_home() {
    let test = TestHome::new();
    let config = test.home.join("config.toml");
    test.write_private(
        &config,
        b"store = \"alt/store\"\nidentity = \"keys/main\"\n",
    );

    let output = test.run(&["init", "--no-passphrase"]);

    assert_success(&output);
    assert!(test.home.join("alt/store").exists());
    assert!(test.home.join("keys/main.txt").exists());
    assert!(!test.home.join("identity.txt").exists());
}

#[test]
fn store_and_identity_environment_variables_override_the_config() {
    let test = TestHome::new();
    let store = test.home.join("env-store");
    let identity = test.home.join("custom/key");

    let output = test
        .command()
        .env("SHEATH_STORE", &store)
        .env("SHEATH_IDENTITY", &identity)
        .args(["init", "--no-passphrase"])
        .output()
        .expect("run init");

    assert_success(&output);
    assert!(store.exists());
    assert!(!test.store().exists());
    assert!(test.home.join("custom/key.txt").exists());
    assert!(!test.home.join("identity.txt").exists());
}

#[test]
fn rejects_an_insecure_config_file() {
    let test = TestHome::new();
    let config = test.home.join("config.toml");
    fs::write(&config, b"store = \"store\"\n").expect("write config");
    chmod(&config, 0o644);

    let output = test.run(&["init", "--no-passphrase"]);

    assert_failure(&output);
    assert!(stderr(&output).contains("insecure permissions"));
}
