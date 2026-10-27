#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{TestHome, assert_failure, assert_success, stdout};

#[test]
fn prints_the_decrypted_profile_contents() {
    let test = TestHome::new();
    test.init();
    let contents = "# Profile: prod/demo\nAPI_TOKEN=synthetic-secret\nEMPTY=";
    test.edit_ok("prod/demo", contents);

    let output = test.run(&["show", "prod/demo"]);

    assert_success(&output);
    assert_eq!(stdout(&output), format!("{contents}\n"));
    assert!(output.stderr.is_empty());
}

#[test]
fn show_rejects_a_missing_profile() {
    let test = TestHome::new();
    test.init();

    let output = test.run(&["show", "missing"]);

    assert_failure(&output);
    assert!(common::stderr(&output).contains("profile not found: missing"));
    assert!(output.stdout.is_empty());
}

#[test]
fn show_rejects_corrupt_ciphertext_without_printing_contents() {
    let test = TestHome::new();
    test.init();
    test.write_private(&test.profile_path("corrupt"), b"not age ciphertext");

    let output = test.run(&["show", "corrupt"]);

    assert_failure(&output);
    assert!(output.stdout.is_empty());
}

#[test]
fn show_supports_profiles_nested_in_the_store() {
    let test = TestHome::new();
    test.init();
    let contents = "NESTED=value";
    test.edit_ok("prod/team/demo", contents);

    let output = test.run(&["show", "prod/team/demo"]);

    assert_success(&output);
    assert_eq!(stdout(&output), format!("{contents}\n"));
}
