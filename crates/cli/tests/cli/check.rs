//! `trd check`.

use crate::{out_dir, trd};

#[test]
fn clean_source_passes_quietly() {
    let result = trd(&["check", "-"], Some("class A\nA --> B\n"));
    assert!(result.status.success());
    assert!(result.stderr.is_empty(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn errors_fail() {
    let result = trd(&["check", "-"], Some("clas Foo\n"));
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("<stdin>:1:1: error[unknown-keyword]"));
}

#[test]
fn warnings_fail_only_when_denied() {
    let src = "@layout: sideways\nclass A\n";
    let allowed = trd(&["check", "-"], Some(src));
    assert!(allowed.status.success());
    assert!(String::from_utf8_lossy(&allowed.stderr).contains("warning["));
    assert!(!trd(&["check", "--deny-warnings", "-"], Some(src)).status.success());
}

#[test]
fn directories_are_searched_for_trd_files() {
    let dir = out_dir("check-dir");
    std::fs::create_dir_all(dir.join("nested")).unwrap();
    std::fs::create_dir_all(dir.join(".hidden")).unwrap();
    std::fs::write(dir.join("good.trd"), "class A\n").unwrap();
    std::fs::write(dir.join("nested/bad.trd"), "clas Foo\n").unwrap();
    std::fs::write(dir.join(".hidden/bad.trd"), "clas Foo\n").unwrap();
    std::fs::write(dir.join("notes.txt"), "clas Foo\n").unwrap();
    let result = trd(&["check", dir.to_str().unwrap()], None);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("nested/bad.trd:1:1"), "{stderr}");
}

#[test]
fn a_missing_file_fails_but_the_rest_are_checked() {
    let dir = out_dir("check-missing");
    std::fs::write(dir.join("bad.trd"), "clas Foo\n").unwrap();
    let result = trd(&["check", "does-not-exist.trd", dir.join("bad.trd").to_str().unwrap()], None);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("does-not-exist.trd") && stderr.contains("bad.trd:1:1"), "{stderr}");
}
