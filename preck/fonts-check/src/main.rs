// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `preck-fonts-check` command line.

use std::path::PathBuf;
use std::process::ExitCode;

use preck_fonts_check::png;

const USAGE: &str = "\
preck-fonts-check: compare two screenshots of the same page, pixel by pixel.

Usage:
  preck-fonts-check diff BEFORE.png AFTER.png [--max-pixels N] [--max-delta N]

Prints how many pixels differ and by how much. Exit code 0: the images are the same, or differ
by no more than the limits (default 0 pixels and 0, which means identical); 1: they differ more;
2: the images could not be read or are not the same size, or the command is wrong.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{USAGE}");
        return if args.is_empty() {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        };
    }
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("preck-fonts-check: {message}");
            ExitCode::from(2)
        },
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let [command, rest @ ..] = args else {
        return Err("no command".into());
    };
    if command != "diff" {
        return Err(format!("unknown command {command:?}; try --help"));
    }
    let mut files = Vec::new();
    let mut max_pixels = 0u64;
    let mut max_delta = 0u8;
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--max-pixels" => max_pixels = number(rest.next(), "--max-pixels")?,
            "--max-delta" => max_delta = number(rest.next(), "--max-delta")?,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            file => files.push(PathBuf::from(file)),
        }
    }
    let [before, after] = files.as_slice() else {
        return Err("diff takes two files".into());
    };
    let difference = png::compare_files(before, after)?;
    println!("{difference}");
    Ok(if difference.is_within(max_pixels, max_delta) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn number<T: std::str::FromStr>(value: Option<&String>, option: &str) -> Result<T, String> {
    value
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| format!("{option} needs a whole number"))
}
