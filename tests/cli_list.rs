#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{TestHome, assert_failure, assert_success, chmod, stdout};

#[test]
fn lists_nested_profiles_in_order_and_ignores_other_files() {
    let test = TestHome::new();
    test.init();

    test.edit_ok("prod/b", "B=2\n");
    test.edit_ok("dev", "DEV=1\n");
    test.edit_ok("prod/a", "A=1\n");
    test.write_private(&test.store().join(".hidden.age"), b"hidden");
    test.write_private(&test.store().join("notes.txt"), b"not a profile");

    let output = test.run(&["list"]);
    assert_success(&output);
    assert_eq!(stdout(&output), "dev\nprod/a\nprod/b\n");
}

#[test]
fn list_fails_when_the_store_does_not_exist() {
    let test = TestHome::new();
    let output = test.run(&["list"]);

    assert_failure(&output);
    assert!(common::stderr(&output).contains("store not found"));
    assert!(common::stderr(&output).contains("sheath init"));
}

#[test]
fn lists_profiles_matching_a_prefix() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod/app", "APP=1\n");
    test.edit_ok("prod/worker", "WORKER=1\n");
    test.edit_ok("dev", "DEV=1\n");

    let output = test.run(&["list", "prod/"]);

    assert_success(&output);
    assert_eq!(stdout(&output), "prod/app\nprod/worker\n");
}

#[test]
fn list_rejects_a_store_with_insecure_permissions() {
    let test = TestHome::new();
    test.init();
    chmod(&test.store(), 0o755);

    let output = test.run(&["list"]);

    assert_failure(&output);
    assert!(common::stderr(&output).contains("insecure permissions"));
}
