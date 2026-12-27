//! End-to-end tests: run the built `og-image` binary like a user would and check the files it
//! writes. Uses only local files; no network. Set `UPDATE=1` to rewrite the golden fixture
//! after an intended change to the drawing.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_og-image");
const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/launch-week.png");

fn og(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("run og-image")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Runs og-image writing to `dir/name` and returns the path, failing the test on a non-zero exit.
fn card(dir: &Path, name: &str, args: &[&str]) -> PathBuf {
    let out = dir.join(name);
    let mut all = args.to_vec();
    all.extend(["-o", out.to_str().unwrap()]);
    let o = og(&all);
    assert!(o.status.success(), "og-image {all:?} failed: {}", stderr(&o));
    assert!(stdout(&o).starts_with(&format!("wrote {} (1200x630 PNG, ", out.display())), "{}", stdout(&o));
    out
}

const SHIP: [&str; 10] = [
    "--title",
    "Ship faster with fewer meetings",
    "--subtitle",
    "How async standups saved us 6 hours a week",
    "--label",
    "example.com/blog",
    "--bg",
    "#0f172a",
    "--accent",
    "#f97316",
];

#[test]
fn writes_valid_cards_for_typical_options() {
    let dir = support::temp_dir("e2e-valid");
    let paths = [
        card(&dir, "a.png", &SHIP),
        card(&dir, "nested/dir/long.png", &[
            "-t",
            "The complete guide to writing landing page headlines that convert visitors into customers without sounding like every other SaaS homepage",
            "-b",
            "#fde047",
        ]),
        card(&dir, "c.png", &["-t", "Café crème — día 1", "--align", "center", "-b", "#fff", "-c", "#1e40af"]),
    ];
    for p in paths {
        support::decode_card(&fs::read(&p).unwrap());
    }
}

#[test]
fn different_titles_give_different_images_and_same_options_identical_bytes() {
    let dir = support::temp_dir("e2e-determinism");
    let a = fs::read(card(&dir, "a.png", &SHIP)).unwrap();
    let a2 = fs::read(card(&dir, "a2.png", &SHIP)).unwrap();
    let b = fs::read(card(
        &dir,
        "b.png",
        &[
            "-t",
            "Ship faster with more meetings",
            "-s",
            "How async standups saved us 6 hours a week",
            "-l",
            "example.com/blog",
            "-b",
            "#0f172a",
            "-a",
            "#f97316",
        ],
    ))
    .unwrap();
    assert_ne!(a, b, "different titles give different images");
    assert_eq!(a, a2, "same options give identical bytes");
}

/// The fixture is the card blood-og-image draws for these options. Comparing decoded pixels,
/// not bytes, shows the Rust port draws exactly what the Blood version draws.
#[test]
fn output_matches_the_golden_fixture_pixel_for_pixel() {
    let dir = support::temp_dir("e2e-golden");
    let out = card(
        &dir,
        "golden.png",
        &[
            "-t",
            "Launch week: five features in five days",
            "-s",
            "Day 1: a faster dashboard",
            "-l",
            "acme.dev",
            "-b",
            "#1e40af",
            "-a",
            "#facc15",
        ],
    );
    if std::env::var_os("UPDATE").is_some_and(|v| v == "1") {
        fs::copy(&out, GOLDEN).unwrap();
        eprintln!("updated {GOLDEN}");
        return;
    }
    let got = support::decode_card(&fs::read(&out).unwrap());
    let want = support::decode_card(&fs::read(GOLDEN).unwrap());
    let differing = got.rgb.chunks(3).zip(want.rgb.chunks(3)).filter(|(a, b)| a != b).count();
    assert_eq!(
        differing, 0,
        "{differing} pixels differ from {GOLDEN} (run UPDATE=1 cargo test --test e2e after an intended change)"
    );
}

#[test]
fn a_bad_color_exits_2_names_the_flag_and_writes_nothing() {
    let dir = support::temp_dir("e2e-bad-color");
    let out = dir.join("x.png");
    let o = og(&["-t", "x", "-b", "navy", "-o", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--bg"), "{}", stderr(&o));
    assert!(!out.exists());
}

#[test]
fn bad_flags_exit_2_without_writing_a_file() {
    let dir = support::temp_dir("e2e-bad-flags");
    let out = dir.join("y.png");
    let path = out.to_str().unwrap();
    for args in [
        vec!["-o", path],
        vec!["-t", "", "-o", path],
        vec!["-t", "x", "--align", "right", "-o", path],
        vec!["-t", "x", "--size", "big", "-o", path],
        vec!["-t", "x", "-o", path, "extra"],
        vec!["-o", path, "-t"],
    ] {
        let o = og(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", stderr(&o));
        assert!(stderr(&o).starts_with("og-image: "), "{args:?}: {}", stderr(&o));
        assert!(!out.exists(), "{args:?} wrote a file");
    }
    assert!(stderr(&og(&["-o", path])).contains("--title"));
}

#[test]
fn help_and_version_exit_0() {
    let o = og(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    for flag in ["--title", "--subtitle", "--label", "--bg", "--text-color", "--accent", "--align", "--out"] {
        assert!(stdout(&o).contains(flag), "help lacks {flag}");
    }
    let o = og(&["-V"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(stdout(&o), "og-image 0.1.0\n");
}

#[test]
fn truncation_is_reported_not_silent() {
    let dir = support::temp_dir("e2e-truncate");
    let long = "overflow ".repeat(120);
    let out = dir.join("cut.png");
    let o = og(&["-t", &long, "-o", out.to_str().unwrap()]);
    assert!(o.status.success());
    assert!(stderr(&o).contains("cut with an ellipsis"), "{}", stderr(&o));
    support::decode_card(&fs::read(out).unwrap());
}

#[test]
fn missing_glyphs_and_low_contrast_are_warned_about_on_stderr() {
    let dir = support::temp_dir("e2e-warnings");
    let out = dir.join("w.png");
    let o = og(&["-t", "Hello 世界", "-b", "#777", "-c", "#888", "-o", out.to_str().unwrap()]);
    assert!(o.status.success());
    let err = stderr(&o);
    assert!(err.contains("og-image: warning: the built-in font has no glyph for \"世界\""), "{err}");
    assert!(err.contains("below the 4.5:1 WCAG AA minimum"), "{err}");
    assert!(!stdout(&o).contains("og-image: warning"), "warnings go to stderr");
    assert!(out.exists());
}

#[test]
fn an_unwritable_output_path_exits_2() {
    let dir = support::temp_dir("e2e-unwritable");
    let blocker = dir.join("file");
    fs::write(&blocker, b"not a directory").unwrap();
    let out = blocker.join("card.png");
    let o = og(&["-t", "x", "-o", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("could not"), "{}", stderr(&o));
}
