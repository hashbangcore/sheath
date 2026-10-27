#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::{TestHome, assert_failure, assert_success, stderr};

#[test]
fn removes_a_profile_after_explicit_confirmation() {
    let test = TestHome::new();
    test.init();
    let profile = test.profile_path("borrar/demo03");
    test.write_private(&profile, b"encrypted");

    let output = test
        .command()
        .args(["remove", "borrar/demo03"])
        .write_stdin("y\n")
        .output()
        .expect("run remove");

    assert_success(&output);
    assert!(!profile.exists());
    assert!(String::from_utf8_lossy(&output.stdout).contains("removed"));
}

#[test]
fn keeps_a_profile_when_confirmation_is_declined() {
    let test = TestHome::new();
    test.init();
    let profile = test.profile_path("borrar/demo03");
    test.write_private(&profile, b"encrypted");

    let output = test
        .command()
        .args(["remove", "borrar/demo03"])
        .write_stdin("n\n")
        .output()
        .expect("run remove");

    assert_success(&output);
    assert!(profile.exists());
    assert!(stderr(&output).contains("[y/N]"));
}

#[test]
fn empty_confirmation_defaults_to_no() {
    let test = TestHome::new();
    test.init();
    let profile = test.profile_path("borrar/demo03");
    test.write_private(&profile, b"encrypted");

    let output = test.run(&["remove", "borrar/demo03"]);

    assert_success(&output);
    assert!(profile.exists());
}

#[test]
fn removes_a_profile_without_prompt_when_force_is_set() {
    let test = TestHome::new();
    test.init();
    let profile = test.profile_path("borrar/demo03");
    test.write_private(&profile, b"encrypted");

    let output = test.run(&["remove", "borrar/demo03", "--force"]);

    assert_success(&output);
    assert!(!profile.exists());
}

#[cfg(unix)]
#[test]
fn refuses_to_remove_a_profile_symlinked_outside_the_store() {
    let test = TestHome::new();
    test.init();
    let outside = test.directory.path().join("outside.age");
    test.write_private(&outside, b"encrypted");
    std::os::unix::fs::symlink(&outside, test.profile_path("outside"))
        .expect("create profile symlink");

    let output = test.run(&["remove", "outside", "--force"]);

    assert_failure(&output);
    assert!(outside.exists());
}

#[test]
fn force_reports_a_profile_that_does_not_exist() {
    let test = TestHome::new();
    test.init();

    let output = test.run(&["remove", "missing", "--force"]);

    assert_failure(&output);
    assert!(stderr(&output).contains("profile not found: missing"));
}
