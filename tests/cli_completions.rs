#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{TestHome, assert_success, stdout};

#[test]
fn generates_bash_completions_without_loading_store_configuration() {
    let test = TestHome::new();
    let missing_home = test.home.join("missing");
    let invalid_config = test.directory.path().join("invalid.toml");
    test.write_private(&invalid_config, b"invalid = [");

    let output = test
        .command()
        .env("SHEATH_HOME", missing_home)
        .env("SHEATH_CONFIG", invalid_config)
        .args(["completions", "bash"])
        .output()
        .expect("run completions");

    assert_success(&output);
    let completions = stdout(&output);
    assert!(completions.contains("COMPLETE=bash sheath"));
}

#[test]
fn completes_profile_names_for_store_commands() {
    let test = TestHome::new();
    test.init();
    test.write_private(&test.profile_path("perfil"), b"encrypted");
    test.write_private(&test.profile_path("prod/cliente01"), b"encrypted");

    for subcommand in ["list", "profile", "show", "edit", "remove"] {
        let output = test
            .command()
            .env("COMPLETE", "bash")
            .env("_CLAP_COMPLETE_INDEX", "2")
            .args(["--", "sheath", subcommand, "per"])
            .output()
            .expect("run dynamic completion");

        assert_success(&output);
        assert_eq!(stdout(&output), "perfil");
    }
}

#[test]
fn completes_nested_store_entries_one_directory_at_a_time() {
    let test = TestHome::new();
    test.init();
    test.write_private(&test.profile_path("prod/app"), b"encrypted");
    test.write_private(&test.profile_path("prod/inner/profile"), b"encrypted");

    let output = test
        .command()
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", "2")
        .args(["--", "sheath", "edit", "prod/"])
        .output()
        .expect("run dynamic completion");

    assert_success(&output);
    assert_eq!(stdout(&output), "prod/app\nprod/inner/");
}
