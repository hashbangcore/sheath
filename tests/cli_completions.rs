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
    assert!(completions.contains("completions"));
    assert!(completions.contains("profile"));
}
