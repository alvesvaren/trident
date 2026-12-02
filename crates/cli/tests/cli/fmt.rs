//! `trd fmt`.

use crate::{out_dir, trd};

const MESSY: &str = "class  A {\n+ x: int\n}\nA-->B\n";

fn formatted() -> String {
    String::from_utf8(trd(&["fmt", "-"], Some(MESSY)).stdout).unwrap()
}

#[test]
fn stdin_is_formatted_to_stdout() {
    let out = formatted();
    assert_ne!(out, MESSY);
    assert_eq!(String::from_utf8(trd(&["fmt", "-"], Some(&out)).stdout).unwrap(), out, "formatting twice changes nothing");
}

#[test]
fn files_are_formatted_in_place() {
    let dir = out_dir("fmt-in-place");
    let file = dir.join("diagram.trd");
    std::fs::write(&file, MESSY).unwrap();
    let result = trd(&["fmt", dir.to_str().unwrap()], None);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert!(result.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), formatted());
}

#[test]
fn check_changes_nothing_and_fails_when_unformatted() {
    let dir = out_dir("fmt-check");
    let messy = dir.join("messy.trd");
    let tidy = dir.join("tidy.trd");
    std::fs::write(&messy, MESSY).unwrap();
    std::fs::write(&tidy, formatted()).unwrap();

    let result = trd(&["fmt", "--check", messy.to_str().unwrap(), tidy.to_str().unwrap()], None);
    assert!(!result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("messy.trd: not formatted") && !stderr.contains("tidy.trd"), "{stderr}");
    assert_eq!(std::fs::read_to_string(&messy).unwrap(), MESSY);

    assert!(trd(&["fmt", "--check", tidy.to_str().unwrap()], None).status.success());
}
