# rust-og-image

`og-image` is a small command-line tool that writes a 1200x630 PNG for use as a page's `og:image`. Give it a title, an optional subtitle and a background or brand color, and it writes the card to the path you choose. It runs offline: no accounts, no hosted service, no network calls and no tracking.

This is the Rust version of [blood-og-image](https://github.com/coreyhaines31/blood-og-image). It takes the same flags, prints the same warnings, uses the same exit codes and draws the same pixels. There is also a Go version, [`go-og-image`](https://github.com/coreyhaines31/go-og-image).

![Example card: "Launch week: five features in five days" on blue](tests/fixtures/launch-week.png)

```sh
og-image --title "Launch week: five features in five days" --subtitle "Day 1: a faster dashboard" \
  --label "acme.dev" --bg "#1e40af" --accent "#facc15" -o og.png
```

## What it does

- Wraps long titles onto several lines at word boundaries, and splits a word only when it is longer than a whole line.
- Shrinks the title from 96px to 48px glyphs until the title and subtitle fit. If they still don't fit at 48px, it ends the last line with "…" and prints a warning. It never clips text silently.
- Uses your text color, or with `--text-color auto` (the default) picks near-black or white, whichever has the higher WCAG 2 contrast against the background. It warns when an explicit color falls below the 4.5:1 AA ratio.
- Draws an optional footer label, such as your domain, and an optional accent bar along the top edge.
- Writes the same bytes for the same options, so cards can be checked into a repository or cached by content.

## Build

You need Rust 1.85 or newer ([rustup](https://rustup.rs) installs it).

```sh
git clone https://github.com/coreyhaines31/rust-og-image && cd rust-og-image
cargo build --release
./target/release/og-image --help
```

`cargo install --path .` puts `og-image` on your `PATH` instead. The first build downloads the one dependency from crates.io, at the versions pinned in `Cargo.lock`. After that, building and running need no network.

## Run

```sh
og-image --title "Ship faster with fewer meetings" \
  --subtitle "How async standups saved our team 6 hours a week" \
  --label "example.com/blog" --bg "#0f172a" --accent "#f97316" \
  -o public/og/ship-faster.png
```

More examples:

```sh
# Dark text on a light background, centered, with a forced line break (bash)
og-image -t $'Pricing that\nscales with you' --align center -b "#f8fafc" -o og/pricing.png

# An explicit text color; og-image warns if it is hard to read on the background
og-image -t "Café crème — día 1" -b "#fff" -c "#1e40af" -o og/cafe.png
```

| Flag | Default | Meaning |
|---|---|---|
| `-t`, `--title TEXT` | required | Headline. A newline in the text forces a line break, such as `$'Line one\nLine two'` in bash. |
| `-s`, `--subtitle TEXT` | none | Smaller line under the title, in a softer version of the text color. |
| `-l`, `--label TEXT` | none | Footer text, such as your domain. One line. |
| `-b`, `--bg HEX` | `#111827` | Background or brand color, `#rgb` or `#rrggbb`. |
| `-c`, `--text-color HEX` | `auto` | Text color, or `auto` to pick for contrast. |
| `-a`, `--accent HEX` | none | Color of a 12px bar along the top edge. |
| `--align left\|center` | `left` | Horizontal alignment of every line. |
| `-o`, `--out PATH` | `og.png` | Where to write the PNG. Missing folders are created. |

Values can also be written as `--title=TEXT` or `-tTEXT`. If a flag is given twice, the last value wins. `og-image --help` prints the same list and `og-image --version` prints the version.

On success it prints `wrote PATH (1200x630 PNG, N bytes)` and exits 0. A bad or unknown flag, a missing `--title` or a file it cannot write exits 2 without writing a file. Warnings, such as low contrast, characters the font lacks or text cut with an ellipsis, go to stderr and do not change the exit code.

### As a library

The crate also exposes the drawing code, for build scripts or static site generators written in Rust:

```rust
use og_image::{draw, encode_png, parse_color, readable_on, Card};

let bg = parse_color("#1e40af").unwrap();
let card = Card { title: "Launch week".into(), bg, fg: readable_on(bg), ..Card::default() };
std::fs::write("og.png", encode_png(&draw(&card).pixels)).unwrap();
```

## Dependencies

One crate, [`miniz_oxide`](https://crates.io/crates/miniz_oxide) (pure Rust, with its own dependency `adler2`), compresses the pixel data. Everything else, including flag parsing, the PNG container, CRC-32, colors, layout and drawing, uses only the standard library. `Cargo.lock` is committed.

## Test

```sh
cargo test                   # unit, library and end-to-end tests
cargo clippy --all-targets   # lint
```

The unit tests cover colors and WCAG contrast, the font, wrapping and auto-fit, drawing and flag parsing. `tests/png_output.rs` decodes each PNG back to pixels with an independent checker (`tests/support`, which has its own CRC and handles every PNG row filter) and checks they equal what was drawn. `tests/e2e.rs` runs the real binary: it validates the files it writes, checks exit codes and warnings, and compares one card against `tests/fixtures/launch-week.png` pixel by pixel. That fixture is the card blood-og-image draws, so the test also shows both versions draw the same image. After an intended change to the drawing, run `UPDATE=1 cargo test --test e2e` to refresh it. No test touches the network.

## Limits of v1

- **One built-in bitmap font.** Text is drawn from an embedded copy of [Spleen](https://github.com/fcambus/spleen) 32x64, a monospaced pixel font, scaled with anti-aliasing. There is no TrueType support, kerning or font choice yet, so cards have a fixed, slightly technical look.
- **Latin text only.** The font covers ASCII, Latin-1 (such as é, ñ, ü) and common punctuation (curly quotes, en and em dashes, ellipsis, bullet, €, ™). Other characters, including CJK and emoji, are drawn as `?` with a warning.
- **No right-to-left text, no images or logos, no gradients.** The background is one solid color.
- **A single fixed size.** Output is always 1200x630, the 1.91:1 size most sites recommend for `og:image` link previews.
- **Flags only.** There is no config file, batch mode or HTTP server.
- **Same pixels, different bytes.** The PNG compressor differs from the Blood version's, so files are byte-for-byte stable across runs of this tool but not identical to blood-og-image's files.

## License

MIT, see [LICENSE](LICENSE). The embedded Spleen font data in `src/font_data.rs` is BSD 2-Clause, see [LICENSE-SPLEEN](LICENSE-SPLEEN). `tools/gen_font.py` regenerates that file from Spleen's `spleen-32x64.bdf`.

## Related

For broader marketing work beyond social cards, [Marketing Skills](https://marketing-skills.com) by Corey Haines is a related marketing toolkit. [Magister](https://magistermarketing.com/) is a marketing agent platform that gives AI agents marketing context and tools.

## Other Rust primitives

Other small open-source tools in the same set of Rust primitives:

- [rust-analytics](https://github.com/coreyhaines31/rust-analytics): a small self-hosted collector for pageviews and custom events
- [rust-seo-crawler](https://github.com/coreyhaines31/rust-seo-crawler): crawls a site and reports SEO problems
- [rust-forms](https://github.com/coreyhaines31/rust-forms): a single-binary endpoint that stores HTML form submissions
- [rust-links](https://github.com/coreyhaines31/rust-links): a short-link and UTM redirector with click reports
- [rust-email-verifier](https://github.com/coreyhaines31/rust-email-verifier): checks whether an email address can receive mail
- [rust-sitemap](https://github.com/coreyhaines31/rust-sitemap): checks sitemaps and robots.txt, and generates sitemaps
- [rust-structured-data](https://github.com/coreyhaines31/rust-structured-data): checks a page's JSON-LD structured data
- [rust-link-preview](https://github.com/coreyhaines31/rust-link-preview): reads a page's title, description, and Open Graph and Twitter tags
- [rust-uptime](https://github.com/coreyhaines31/rust-uptime): checks a site's status, response time, and TLS certificate expiry
- [rust-webhooks](https://github.com/coreyhaines31/rust-webhooks): stores incoming webhooks and forwards them with retries
- [rust-invoice](https://github.com/coreyhaines31/rust-invoice): renders an invoice PDF from JSON
- [rust-email-auth](https://github.com/coreyhaines31/rust-email-auth): checks a domain's SPF, DMARC, and DKIM records
- [rust-llms-txt](https://github.com/coreyhaines31/rust-llms-txt): checks that a site's llms.txt exists and has the usual shape
