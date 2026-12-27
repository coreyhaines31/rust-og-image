//! The `og-image` command line: flag parsing, validation and writing the PNG.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::color::{contrast, parse_color, readable_on, Rgb, MIN_CONTRAST};
use crate::font;
use crate::render::{draw, Align, Card};

/// Program name used in messages.
pub const NAME: &str = "og-image";
/// Program version, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "Usage: og-image [OPTIONS] --title <TEXT>";

/// The text `--help` prints.
pub fn help() -> String {
    format!(
        "Writes a 1200x630 Open Graph PNG card.

{USAGE}

Options:
  -t, --title <TEXT>         headline; long titles wrap and shrink to fit
  -s, --subtitle <TEXT>      smaller line under the title
  -l, --label <TEXT>         footer text, such as your domain
  -b, --bg <HEX>             background or brand color, #rgb or #rrggbb [default: #111827]
  -c, --text-color <HEX>     text color, or auto to pick black or white for contrast [default: auto]
  -a, --accent <HEX>         draw a bar of this color along the top edge
      --align <left|center>  horizontal text alignment [default: left]
  -o, --out <PATH>           where to write the PNG [default: og.png]
  -h, --help                 Print help
  -V, --version              Print version

Example:
  og-image --title \"Launch week\" --subtitle \"Five features in five days\" --bg \"#1e40af\" -o og.png
"
    )
}

/// Parsed flags, before validation. A repeated flag keeps its last value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    pub title: String,
    pub subtitle: Option<String>,
    pub label: Option<String>,
    pub bg: String,
    pub text_color: String,
    pub accent: Option<String>,
    pub align: String,
    pub out: String,
}

impl Args {
    /// Flags with every default filled in and the given title.
    pub fn with_title(title: impl Into<String>) -> Self {
        Args {
            title: title.into(),
            subtitle: None,
            label: None,
            bg: "#111827".into(),
            text_color: "auto".into(),
            accent: None,
            align: "left".into(),
            out: "og.png".into(),
        }
    }
}

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Run(Args),
    Help,
    Version,
}

/// A command line that could not be parsed. Reported with the usage line and exit code 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError(pub String);

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A problem with the options or the output file. Reported on stderr with exit code 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop(pub String);

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy)]
enum Flag {
    Title,
    Subtitle,
    Label,
    Bg,
    TextColor,
    Accent,
    Align,
    Out,
    Help,
    Version,
}

const FLAGS: [(char, &str, Flag); 10] = [
    ('t', "title", Flag::Title),
    ('s', "subtitle", Flag::Subtitle),
    ('l', "label", Flag::Label),
    ('b', "bg", Flag::Bg),
    ('c', "text-color", Flag::TextColor),
    ('a', "accent", Flag::Accent),
    ('\0', "align", Flag::Align),
    ('o', "out", Flag::Out),
    ('h', "help", Flag::Help),
    ('V', "version", Flag::Version),
];

/// Parses the arguments after the program name. `--name value`, `--name=value`, `-n value`
/// and `-nvalue` all work; `--help` and `--version` win over everything else.
pub fn parse_args<I, S>(args: I) -> Result<Command, UsageError>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut args = args.into_iter().map(Into::into);
    let mut title = None;
    let mut parsed = Args::with_title("");
    let mut early = None;
    let mut first_error = None;
    while let Some(raw) = args.next() {
        let Some(arg) = raw.to_str() else {
            first_error.get_or_insert(UsageError(format!("argument {raw:?} is not valid UTF-8")));
            continue;
        };
        let found = if let Some(long) = arg.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            FLAGS.iter().find(|f| f.1 == name && !name.is_empty()).map(|f| (format!("--{}", f.1), f.2, inline))
        } else if let Some(short) = arg.strip_prefix('-').and_then(|s| s.chars().next()) {
            let rest = &arg[1 + short.len_utf8()..];
            let inline = (!rest.is_empty()).then(|| rest.to_string());
            FLAGS.iter().find(|f| f.0 == short && short != '\0').map(|f| (format!("-{}", f.0), f.2, inline))
        } else {
            first_error.get_or_insert(UsageError(format!("unexpected argument '{arg}'")));
            continue;
        };
        let Some((shown, flag, inline)) = found else {
            first_error.get_or_insert(UsageError(format!("unknown flag '{arg}'")));
            continue;
        };
        if matches!(flag, Flag::Help | Flag::Version) {
            if inline.is_some() {
                first_error.get_or_insert(UsageError(format!("{shown} takes no value")));
            } else if early.is_none() {
                early = Some(if matches!(flag, Flag::Help) { Command::Help } else { Command::Version });
            }
            continue;
        }
        let value = match inline.map(OsString::from).or_else(|| args.next()) {
            Some(v) => match v.into_string() {
                Ok(v) => v,
                Err(v) => {
                    first_error.get_or_insert(UsageError(format!("the value of {shown}, {v:?}, is not valid UTF-8")));
                    continue;
                }
            },
            None => {
                first_error.get_or_insert(UsageError(format!("{shown} needs a value")));
                continue;
            }
        };
        match flag {
            Flag::Title => title = Some(value),
            Flag::Subtitle => parsed.subtitle = Some(value),
            Flag::Label => parsed.label = Some(value),
            Flag::Bg => parsed.bg = value,
            Flag::TextColor => parsed.text_color = value,
            Flag::Accent => parsed.accent = Some(value),
            Flag::Align => parsed.align = value,
            Flag::Out => parsed.out = value,
            Flag::Help | Flag::Version => unreachable!(),
        }
    }
    if let Some(cmd) = early {
        return Ok(cmd);
    }
    if let Some(e) = first_error {
        return Err(e);
    }
    parsed.title = title.ok_or_else(|| UsageError("the --title <TEXT> flag is required".into()))?;
    Ok(Command::Run(parsed))
}

/// A validated card plus warnings to print.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub card: Card,
    pub warnings: Vec<String>,
}

fn color_flag(flag: &str, text: &str) -> Result<Rgb, Stop> {
    parse_color(text).map_err(|_| Stop(format!("--{flag} must be a hex color such as #1e40af or #fff, got \"{text}\"")))
}

/// The characters in `text` the built-in font cannot draw, each once, in order of appearance.
pub fn unsupported_chars(text: &str) -> String {
    let mut seen = String::new();
    for c in text.chars() {
        if c != '\n' && !font::has(c) && !seen.contains(c) {
            seen.push(c);
        }
    }
    seen
}

/// Turns parsed flags into a card, or explains which flag is wrong.
pub fn card_from(args: &Args) -> Result<Plan, Stop> {
    if args.title.trim_ascii().is_empty() {
        return Err(Stop("--title must not be empty".into()));
    }
    let bg = color_flag("bg", &args.bg)?;
    let mut warnings = Vec::new();
    let fg = if args.text_color == "auto" {
        readable_on(bg)
    } else {
        let c = color_flag("text-color", &args.text_color)?;
        let ratio = contrast(c, bg);
        if ratio < MIN_CONTRAST {
            let tenths = (ratio * 10.0) as u64;
            warnings.push(format!(
                "text color {} on {} has contrast {}.{}:1, below the 4.5:1 WCAG AA minimum; --text-color auto picks {}",
                c.to_hex(),
                bg.to_hex(),
                tenths / 10,
                tenths % 10,
                readable_on(bg).to_hex()
            ));
        }
        c
    };
    let accent = args.accent.as_deref().map(|a| color_flag("accent", a)).transpose()?;
    let align = match args.align.as_str() {
        "left" => Align::Left,
        "center" => Align::Center,
        other => return Err(Stop(format!("--align must be left or center, got \"{other}\""))),
    };
    let subtitle = args.subtitle.clone().unwrap_or_default();
    let label = args.label.clone().unwrap_or_default();
    let missing = unsupported_chars(&format!("{}{subtitle}{label}", args.title));
    if !missing.is_empty() {
        warnings.push(format!("the built-in font has no glyph for \"{missing}\"; drawing ? instead"));
    }
    let card = Card { title: args.title.clone(), subtitle, label, bg, fg, accent, align };
    Ok(Plan { card, warnings })
}

fn write_png(path: &str, bytes: &[u8]) -> Result<(), Stop> {
    if let Some(dir) = Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
        if !dir.exists() {
            fs::create_dir_all(dir).map_err(|e| Stop(format!("could not create {}: {}", dir.display(), e.kind())))?;
        }
    }
    fs::write(path, bytes).map_err(|e| Stop(format!("could not write {path}: {}", e.kind())))
}

/// Validates `args`, draws the card, writes it to `args.out` and reports on `out` and `err`.
pub fn run(args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Stop> {
    let plan = card_from(args)?;
    for w in &plan.warnings {
        let _ = writeln!(err, "{NAME}: warning: {w}");
    }
    let drawn = draw(&plan.card);
    if drawn.truncated {
        let _ = writeln!(
            err,
            "{NAME}: warning: text did not fit at the smallest size and was cut with an ellipsis; shorten the title, subtitle or label"
        );
    }
    let png = crate::encode_png(&drawn.pixels);
    write_png(&args.out, &png)?;
    // The PNG is already written, so a closed stdout is reported but not treated as failure.
    if let Err(e) = writeln!(out, "wrote {} (1200x630 PNG, {} bytes)", args.out, png.len()).and_then(|()| out.flush()) {
        let _ = writeln!(err, "{NAME}: wrote {} but could not print to stdout: {}", args.out, e.kind());
    }
    Ok(())
}

/// Runs the whole program on `args` (without the program name) and returns its exit code:
/// 0 on success, help or version, and 2 on a bad flag or a file that could not be written.
pub fn main_with<I, S>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> u8
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let result = match parse_args(args) {
        Ok(Command::Help) => write!(out, "{}", help()),
        Ok(Command::Version) => writeln!(out, "{NAME} {VERSION}"),
        Ok(Command::Run(a)) => {
            return match run(&a, out, err) {
                Ok(()) => 0,
                Err(Stop(message)) => {
                    let _ = writeln!(err, "{NAME}: {message}");
                    2
                }
            };
        }
        Err(UsageError(message)) => {
            let _ = writeln!(err, "{NAME}: error: {message}\n\n{USAGE}\n\nFor more information, try '--help'.");
            return 2;
        }
    };
    match result.and_then(|()| out.flush()) {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(err, "{NAME}: could not print to stdout: {}", e.kind());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::DARK;

    fn args_with(title: &str, bg: &str, text_color: &str) -> Args {
        Args { bg: bg.into(), text_color: text_color.into(), ..Args::with_title(title) }
    }

    fn parse(args: &[&str]) -> Result<Command, UsageError> {
        parse_args(args.iter().copied())
    }

    #[test]
    fn auto_text_color_comes_from_the_background() {
        let p = card_from(&args_with("Hello", "#ffffff", "auto")).unwrap();
        assert_eq!(p.card.fg, DARK);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn an_explicit_text_color_is_kept_and_low_contrast_is_warned_about() {
        let p = card_from(&args_with("Hello", "#777777", "#888888")).unwrap();
        assert_eq!(p.card.fg, Rgb { r: 0x88, g: 0x88, b: 0x88 });
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("below the 4.5:1"), "{}", p.warnings[0]);
        assert!(p.warnings[0].contains("contrast 1.2:1"), "{}", p.warnings[0]);
        let ok = card_from(&args_with("Hello", "#000000", "#ffffff")).unwrap();
        assert!(ok.warnings.is_empty());
    }

    #[test]
    fn bad_flags_are_refused_with_the_flags_name() {
        let Err(Stop(m)) = card_from(&args_with("Hello", "navy", "auto")) else { panic!("navy accepted") };
        assert!(m.contains("--bg"), "{m}");
        let a = Args { align: "right".into(), ..args_with("Hello", "#000", "auto") };
        assert!(card_from(&a).unwrap_err().0.contains("--align"));
        assert!(card_from(&args_with("   ", "#000", "auto")).is_err());
        assert!(card_from(&args_with("Hi", "#000", "#ggg")).unwrap_err().0.contains("--text-color"));
        let a = Args { accent: Some("orange".into()), ..args_with("Hi", "#000", "auto") };
        assert!(card_from(&a).unwrap_err().0.contains("--accent"));
    }

    #[test]
    fn characters_the_font_lacks_are_reported() {
        let p = card_from(&args_with("Hello 世界 世", "#000", "auto")).unwrap();
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("\"世界\""), "{}", p.warnings[0]);
        let q = card_from(&args_with("Crème brûlée — 50% off…", "#000", "auto")).unwrap();
        assert!(q.warnings.is_empty());
    }

    #[test]
    fn parses_long_short_and_inline_values_with_the_last_one_winning() {
        let Ok(Command::Run(a)) = parse(&[
            "--title",
            "First",
            "-t",
            "Second",
            "-s",
            "Sub",
            "--label=acme.dev",
            "-b#fff",
            "-c",
            "#000",
            "--accent",
            "#f00",
            "--align",
            "center",
            "-o",
            "out/card.png",
        ]) else {
            panic!("did not parse")
        };
        assert_eq!(a.title, "Second");
        assert_eq!(a.subtitle.as_deref(), Some("Sub"));
        assert_eq!(a.label.as_deref(), Some("acme.dev"));
        assert_eq!((a.bg.as_str(), a.text_color.as_str()), ("#fff", "#000"));
        assert_eq!(a.accent.as_deref(), Some("#f00"));
        assert_eq!((a.align.as_str(), a.out.as_str()), ("center", "out/card.png"));
    }

    #[test]
    fn fills_in_defaults() {
        assert_eq!(parse(&["-t", "Hi"]), Ok(Command::Run(Args::with_title("Hi"))));
        // A value may start with a dash, such as a title like "-50% off".
        let Ok(Command::Run(a)) = parse(&["-t", "-50% off"]) else { panic!() };
        assert_eq!(a.title, "-50% off");
    }

    #[test]
    fn help_and_version_win_over_other_flags() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["-t", "x", "-h", "--nope"]), Ok(Command::Help));
        assert_eq!(parse(&["-V"]), Ok(Command::Version));
        assert_eq!(parse(&["--version", "--help"]), Ok(Command::Version));
    }

    #[test]
    fn refuses_unknown_flags_missing_values_and_stray_arguments() {
        assert!(parse(&[]).unwrap_err().0.contains("--title"));
        assert!(parse(&["-t", "x", "--colour", "red"]).unwrap_err().0.contains("--colour"));
        assert!(parse(&["-t", "x", "-z"]).unwrap_err().0.contains("-z"));
        assert!(parse(&["-t"]).unwrap_err().0.contains("needs a value"));
        assert!(parse(&["-t", "x", "stray"]).unwrap_err().0.contains("stray"));
        assert!(parse(&["-t", "x", "--"]).is_err());
        assert!(parse(&["-t", "x", "--help=yes"]).is_err());
    }

    #[test]
    fn main_exits_0_for_help_and_version_and_2_for_bad_flags() {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(main_with(["--help"], &mut out, &mut err), 0);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("--text-color <HEX>") && text.contains("[default: og.png]"));
        let mut out = Vec::new();
        assert_eq!(main_with(["--version"], &mut out, &mut err), 0);
        assert_eq!(out, b"og-image 0.1.0\n");
        let mut err = Vec::new();
        assert_eq!(main_with(["--bogus"], &mut Vec::new(), &mut err), 2);
        assert!(String::from_utf8(err).unwrap().contains("og-image: error: unknown flag '--bogus'"));
        let mut err = Vec::new();
        assert_eq!(main_with(["-t", "x", "-b", "navy"], &mut Vec::new(), &mut err), 2);
        assert!(String::from_utf8(err).unwrap().starts_with("og-image: --bg must be a hex color"));
    }
}
