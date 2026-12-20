// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the smoke test expects of a page.
//!
//! Each test page `name.html` has a file `name.expect` next to it, one rule per line. Empty lines
//! and lines that start with `#` are ignored.
//!
//! ```text
//! contains: It works          the page text has these words (whitespace is not compared)
//! not-contains: did not run   the page text does not have these words
//! pixel: 50 50 #336699        the screenshot has this colour at x=50, y=50 (each channel +-2)
//! blank-ok                    the screenshot may have only one colour
//! skip-on: windows            the page is not run on this operating system (a name of
//!                             `std::env::consts::OS`), and the smoke test says so in its line
//! ```
//!
//! Every page is also checked for what needs no rule: the screenshot is a PNG, and (unless
//! `blank-ok`) it has more than one colour, which a page that did not render does not.

use crate::error::{Error, Result};

/// The parsed rules of one `.expect` file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Expectation {
    pub contains: Vec<String>,
    pub not_contains: Vec<String>,
    pub pixels: Vec<(u32, u32, [u8; 3])>,
    pub blank_ok: bool,
    /// Operating systems (`std::env::consts::OS`) on which the page is not run.
    pub skip_on: Vec<String>,
}

impl Expectation {
    /// Parses the text of an `.expect` file.
    pub fn parse(source: &str) -> Result<Expectation> {
        let mut expectation = Expectation::default();
        for (index, line) in source.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |message: &str| Error::new(format!("line {}: {message}", index + 1));
            let (rule, argument) = match line.split_once(':') {
                Some((rule, argument)) => (rule.trim(), argument.trim()),
                None => (line, ""),
            };
            match rule {
                "contains" if !argument.is_empty() => {
                    expectation.contains.push(argument.to_owned())
                },
                "not-contains" if !argument.is_empty() => {
                    expectation.not_contains.push(argument.to_owned())
                },
                "pixel" => expectation.pixels.push(
                    parse_pixel(argument).ok_or_else(|| at("expected `pixel: X Y #RRGGBB`"))?,
                ),
                "blank-ok" => expectation.blank_ok = true,
                "skip-on" if !argument.is_empty() => expectation.skip_on.push(argument.to_owned()),
                _ => return Err(at(&format!("unknown or incomplete rule {line:?}"))),
            }
        }
        if expectation.contains.is_empty() && expectation.pixels.is_empty() {
            return Err(Error::new(
                "a page must expect something: at least one `contains` or `pixel` rule",
            ));
        }
        Ok(expectation)
    }

    /// Whether the page is not to be run on this operating system.
    pub fn skipped_here(&self) -> bool {
        self.skip_on.iter().any(|os| os == std::env::consts::OS)
    }

    /// Checks a page against the rules. Returns what is wrong, empty when the page is right.
    pub fn check(&self, text: &str, screenshot_png: &[u8]) -> Vec<String> {
        let mut problems = Vec::new();
        let text = squash_whitespace(text);
        for wanted in &self.contains {
            if !text.contains(&squash_whitespace(wanted)) {
                problems.push(format!("the page text does not contain {wanted:?}"));
            }
        }
        for unwanted in &self.not_contains {
            if text.contains(&squash_whitespace(unwanted)) {
                problems.push(format!("the page text contains {unwanted:?}"));
            }
        }

        let image =
            match image::load_from_memory_with_format(screenshot_png, image::ImageFormat::Png) {
                Ok(image) => image.to_rgba8(),
                Err(error) => {
                    problems.push(format!("the screenshot is not a PNG image: {error}"));
                    return problems;
                },
            };
        if image.width() == 0 || image.height() == 0 {
            problems.push("the screenshot is empty".to_owned());
            return problems;
        }
        if !self.blank_ok {
            let first = image.pixels().next().copied();
            if image.pixels().all(|pixel| Some(*pixel) == first) {
                problems
                    .push("the screenshot has one colour only: the page did not render".to_owned());
            }
        }
        for &(x, y, [r, g, b]) in &self.pixels {
            if x >= image.width() || y >= image.height() {
                problems.push(format!(
                    "pixel {x},{y} is outside the {}x{} screenshot",
                    image.width(),
                    image.height()
                ));
                continue;
            }
            let found = image.get_pixel(x, y).0;
            let close = |a: u8, b: u8| a.abs_diff(b) <= 2;
            if !(close(found[0], r) && close(found[1], g) && close(found[2], b)) {
                problems.push(format!(
                    "pixel {x},{y} is #{:02x}{:02x}{:02x}, expected #{r:02x}{g:02x}{b:02x}",
                    found[0], found[1], found[2]
                ));
            }
        }
        problems
    }
}

fn parse_pixel(argument: &str) -> Option<(u32, u32, [u8; 3])> {
    let mut parts = argument.split_whitespace();
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let colour = parts.next()?.strip_prefix('#')?;
    if parts.next().is_some() || colour.len() != 6 {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&colour[range], 16).ok();
    Some((x, y, [channel(0..2)?, channel(2..4)?, channel(4..6)?]))
}

fn squash_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(width, height, |x, y| image::Rgba(paint(x, y)));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("encode");
        bytes.into_inner()
    }

    #[test]
    fn parses_rules() {
        let parsed = Expectation::parse(
            "# comment\ncontains: Hello  world\nnot-contains: oops\npixel: 1 2 #0a0B0c\nblank-ok\n",
        )
        .expect("parses");
        assert_eq!(parsed.contains, ["Hello  world"]);
        assert_eq!(parsed.not_contains, ["oops"]);
        assert_eq!(parsed.pixels, [(1, 2, [10, 11, 12])]);
        assert!(parsed.blank_ok);
        assert!(!parsed.skipped_here());
    }

    #[test]
    fn skip_on_names_an_operating_system() {
        let here = std::env::consts::OS;
        let skipped = Expectation::parse(&format!("contains: x\nskip-on: {here}")).expect("parses");
        assert!(skipped.skipped_here());
        let other = Expectation::parse("contains: x\nskip-on: no-such-os").expect("parses");
        assert!(!other.skipped_here());
        assert!(Expectation::parse("contains: x\nskip-on").is_err());
    }

    #[test]
    fn rejects_bad_rules() {
        assert!(Expectation::parse("contains: x\nfrobnicate: y").is_err());
        assert!(Expectation::parse("pixel: 1 2 red").is_err());
        assert!(Expectation::parse("# nothing expected").is_err());
    }

    #[test]
    fn right_page_passes() {
        let expectation =
            Expectation::parse("contains: hello world\npixel: 0 0 #ff0000").expect("parses");
        let image = png(4, 4, |x, _| {
            if x == 0 {
                [255, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        });
        assert!(
            expectation.check("Hello\nworld", &image).len() == 1,
            "case matters"
        );
        assert!(expectation.check("say hello\n world", &image).is_empty());
    }

    #[test]
    fn wrong_text_blank_and_wrong_colour_fail() {
        let expectation =
            Expectation::parse("contains: hello\npixel: 0 0 #ff0000").expect("parses");
        let blank = png(4, 4, |_, _| [255, 255, 255, 255]);
        let problems = expectation.check("goodbye", &blank);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(!expectation.check("hello", b"not a png").is_empty());
    }
}
