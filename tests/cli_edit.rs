#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::{TestHome, assert_failure, assert_success, chmod, stdout};

#[test]
fn edits_a_profile_and_creates_private_directories() {
    let test = TestHome::new();
    test.init();

    let output = test.edit("prod/cliente01", "FOO=bar\n");
    assert_success(&output);

    assert!(test.profile_path("prod/cliente01").exists());
    assert_eq!(
        fs::metadata(test.store().join("prod"))
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777,
        0o700
    );

    let output = test.run(&[
        "profile",
        "prod/cliente01",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s' \"$FOO\"",
    ]);
    assert_success(&output);
    assert_eq!(stdout(&output), "bar");
}

#[test]
fn editor_failure_does_not_change_the_profile() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=old\n");

    let runtime = test.directory.path().join("runtime");
    fs::create_dir(&runtime).expect("mkdir runtime");
    chmod(&runtime, 0o700);

    let editor = test.failing_editor();
    let output = test
        .command()
        .env("SHEATH_EDITOR", &editor)
        .env("XDG_RUNTIME_DIR", &runtime)
        .args(["edit", "prod"])
        .output()
        .expect("run edit");
    assert_failure(&output);
    assert_eq!(
        fs::read_dir(&runtime).expect("read runtime").count(),
        0,
        "temporary profile should be removed"
    );

    let output = test.run(&[
        "profile",
        "prod",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s' \"$FOO\"",
    ]);
    assert_success(&output);
    assert_eq!(stdout(&output), "old");
}

#[test]
fn invalid_content_does_not_change_the_profile_or_leave_a_temporary() {
    let test = TestHome::new();
    test.init();
    test.edit_ok("prod", "FOO=old\n");

    let runtime = test.directory.path().join("runtime");
    fs::create_dir(&runtime).expect("mkdir runtime");
    chmod(&runtime, 0o700);

    let editor = test.editor_script("INVALID LINE");
    let output = test
        .command()
        .env("SHEATH_EDITOR", &editor)
        .env("XDG_RUNTIME_DIR", &runtime)
        .args(["edit", "prod"])
        .output()
        .expect("run edit");

    assert_failure(&output);
    assert_eq!(
        fs::read_dir(&runtime).expect("read runtime").count(),
        0,
        "temporary profile should be removed"
    );

    let output = test.run(&[
        "profile",
        "prod",
        "--",
        "/bin/sh",
        "-c",
        "printf '%s' \"$FOO\"",
    ]);
    assert_success(&output);
    assert_eq!(stdout(&output), "old");
}

#[test]
fn invalid_content_for_a_new_profile_is_not_saved() {
    let test = TestHome::new();
    test.init();
    let editor = test.editor_script("FOO='unterminated");

    let output = test
        .command()
        .env("SHEATH_EDITOR", &editor)
        .args(["edit", "new"])
        .output()
        .expect("run edit");

    assert_failure(&output);
    assert!(!test.profile_path("new").exists());
}

#[test]
fn noop_editor_saves_the_template_for_a_new_profile() {
    let test = TestHome::new();
    test.init();
    let editor = test.noop_editor();

    let output = test
        .command()
        .env("SHEATH_EDITOR", &editor)
        .args(["edit", "new"])
        .output()
        .expect("run edit");

    assert_success(&output);
    assert!(test.profile_path("new").exists());
}

#[test]
fn edit_rejects_path_traversal() {
    let test = TestHome::new();
    test.init();
    let outside = test.directory.path().join("outside.age");

    let output = test.edit("../outside", "FOO=bar\n");

    assert_failure(&output);
    assert!(!outside.exists());
    assert!(!Path::new(&outside).exists());
}
