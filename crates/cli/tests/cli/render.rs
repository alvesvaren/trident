//! `trd render`.

use std::path::{Path, PathBuf};

use crate::{out_dir, trd};

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/diagrams");
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "trd")).collect();
    files.sort();
    files
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    let be = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
    (be(16), be(20))
}

#[test]
fn every_fixture_renders_to_png_and_svg() {
    let dir = out_dir("fixtures");
    for file in fixtures() {
        let stem = file.file_stem().unwrap().to_string_lossy();
        for ext in ["png", "svg"] {
            let out = dir.join(format!("{stem}.{ext}"));
            let result = trd(&["render", file.to_str().unwrap(), "-o", out.to_str().unwrap()], None);
            assert!(result.status.success(), "{stem}.{ext}: {}", String::from_utf8_lossy(&result.stderr));
            let bytes = std::fs::read(&out).unwrap();
            match ext {
                "png" => _ = png_size(&bytes),
                _ => assert!(bytes.starts_with(b"<svg"), "{stem}.svg is not an SVG"),
            }
        }
    }
}

#[test]
fn output_defaults_to_the_input_with_a_png_extension() {
    let dir = out_dir("default-output");
    let input = dir.join("diagram.trd");
    std::fs::write(&input, "class A\nA --> B\n").unwrap();
    let result = trd(&["render", input.to_str().unwrap()], None);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    png_size(&std::fs::read(dir.join("diagram.png")).unwrap());
}

#[test]
fn output_extension_follows_the_format_flag() {
    let dir = out_dir("default-svg-output");
    let input = dir.join("diagram.trd");
    std::fs::write(&input, "class A\n").unwrap();
    let result = trd(&["render", input.to_str().unwrap(), "-f", "svg"], None);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert!(std::fs::read(dir.join("diagram.svg")).unwrap().starts_with(b"<svg"));
}

#[test]
fn scale_multiplies_the_image_size() {
    let src = "class A\nA --> B\n";
    let one = png_size(&trd(&["render", "-", "--scale", "1"], Some(src)).stdout);
    let three = png_size(&trd(&["render", "-", "--scale", "3"], Some(src)).stdout);
    assert_eq!(three, (one.0 * 3, one.1 * 3));
}

#[test]
fn format_flag_overrides_the_extension() {
    let result = trd(&["render", "-", "-o", "-", "--format", "svg", "--theme", "dark", "--background"], Some("class A\n"));
    let svg = String::from_utf8(result.stdout).unwrap();
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("#171717"), "dark canvas colour");
}

#[test]
fn background_is_transparent_unless_asked_for() {
    let clear = String::from_utf8(trd(&["render", "-", "-f", "svg"], Some("class A\n")).stdout).unwrap();
    let opaque = String::from_utf8(trd(&["render", "-", "-f", "svg", "--background"], Some("class A\n")).stdout).unwrap();
    assert!(opaque.contains("#f5f5f5"));
    assert!(!clear.contains("#f5f5f5"));
}

#[test]
fn editable_marks_items_with_their_key_and_pos() {
    let src = "group G {\n    class A {\n        @pos: (10, 20)\n    }\n}\nA --> B\n";
    let plain = String::from_utf8(trd(&["render", "-", "-f", "svg"], Some(src)).stdout).unwrap();
    let editable = String::from_utf8(trd(&["render", "-", "-f", "svg", "--editable"], Some(src)).stdout).unwrap();
    assert!(!plain.contains("data-key"));
    assert!(editable.contains(r#"data-x="10" data-y="20" data-parent="#), "{editable}");
    assert!(editable.contains(r#"data-key="G""#), "{editable}");
    assert!(editable.contains(r#"data-implicit="""#), "B is implicit: {editable}");
}

#[test]
fn diagnostics_go_to_stderr_and_the_rest_still_renders() {
    let result = trd(&["render", "-"], Some("clas Foo\nA --> B\n"));
    assert!(result.status.success());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("<stdin>:1:1: error[unknown-keyword]"), "{stderr}");
    png_size(&result.stdout);
}

#[test]
fn stdin_writes_to_stdout_by_default() {
    let result = trd(&["render", "-"], Some("class A\n"));
    assert!(result.status.success());
    png_size(&result.stdout);
}

#[test]
fn a_missing_file_is_an_error() {
    let result = trd(&["render", "does-not-exist.trd"], None);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("does-not-exist.trd"));
}

#[test]
fn watch_renders_again_when_the_input_changes() {
    use std::time::{Duration, Instant};

    let dir = out_dir("watch");
    let input = dir.join("diagram.trd");
    let output = dir.join("diagram.svg");
    std::fs::write(&input, "class First\n").unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_trd"))
        .args(["render", input.to_str().unwrap(), "-o", output.to_str().unwrap(), "--watch"])
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();

    let wait_for = |text: &str| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if std::fs::read_to_string(&output).is_ok_and(|svg| svg.contains(text)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    };
    let first = wait_for("First");
    // Some filesystems keep modification times in whole seconds; the length changes too.
    std::fs::write(&input, "class Second\nclass Third\n").unwrap();
    let second = wait_for("Third");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(first, "the first render never appeared");
    assert!(second, "the change was never rendered");
    assert!(!dir.join("diagram.svg.tmp").exists());
}

#[test]
fn watch_needs_files() {
    let result = trd(&["render", "-", "--watch"], Some("class A\n"));
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("--watch"));
}
