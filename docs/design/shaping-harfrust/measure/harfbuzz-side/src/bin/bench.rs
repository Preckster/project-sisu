// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Times HarfRust and HarfBuzz (the 8.4.0 that `harfbuzz-sys` carries) on the same texts.
//! See `docs/design/shaping-harfrust/speed.md`.
//!
//! ```text
//! preck-shaping-bench [--mode warm|cold|plan|both|all] [--reps N] [--ms M] [--only TEXT] [--label L]
//! preck-shaping-bench --write-cases DIR
//! ```
//!
//! Build it with `--release`; a debug build says nothing about speed.
//!
//! - **warm** (the default part): the font, and for HarfRust the shape plan, are made once, then
//!   each call makes a buffer and shapes, as Servo does for every text that is not in its shape
//!   cache. HarfBuzz keeps its plan with the face.
//! - **cold**: each call makes the font (and plan) as well, which is what the first text in a font
//!   costs.
//! - **plan**: each call makes only the shape plan (`ShapePlan::new`, `hb_shape_plan_create`), the
//!   part of the first call that a font pays once for each script, language and feature set.
//!
//! `both` (the default) is warm and cold; `all` adds plan.
//!
//! For each text and each library it takes `--reps` samples (default 7) of about `--ms`
//! milliseconds (default 100) each, one library after the other in every round so that a change
//! in the machine's speed touches both. One line is printed for each sample:
//! `label, library, mode, text, group, rep, ns per call, glyphs, characters` (tab separated).
//! `--write-cases DIR` writes the texts to `DIR/cases.tsv` and `DIR/NAME.txt`, for
//! `measure/hbtest/hbbench.c`, which times a HarfBuzz built from a release tarball on the same
//! texts.

use std::fmt::Write as _;
use std::hint::black_box;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use preck_shaping_check::Dir;
use preck_shaping_check::bench::{RustShaper, Workload, workloads};
use preck_shaping_check_harfbuzz::{HarfbuzzShaper, harfbuzz_version};

/// The time of `calls` calls of `run`, in nanoseconds for one call.
fn per_call(run: &dyn Fn() -> usize, calls: u64) -> f64 {
    let start = Instant::now();
    for _ in 0..calls {
        black_box(run());
    }
    start.elapsed().as_nanos() as f64 / calls as f64
}

/// How many calls take about `target_ms` milliseconds.
fn calibrate(run: &dyn Fn() -> usize, target_ms: u64) -> u64 {
    let target = target_ms as f64 * 1e6;
    let mut calls = 1u64;
    loop {
        let ns = per_call(run, calls) * calls as f64;
        if ns >= target / 8.0 || calls >= 1 << 24 {
            return ((target / (ns / calls as f64)) as u64).max(1);
        }
        calls *= 4;
    }
}

fn write_cases(directory: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut table = String::new();
    for workload in workloads() {
        let file = directory.join(format!("{}.txt", workload.name));
        std::fs::write(&file, &workload.text)?;
        let font = preck_shaping_check::repository_root()
            .join(workload.font)
            .canonicalize()?;
        let features = if workload.features.is_empty() {
            "-".to_owned()
        } else {
            workload.features.join(",")
        };
        writeln!(
            table,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            workload.name,
            workload.group,
            font.display(),
            workload.script,
            match workload.direction {
                Dir::Ltr => "ltr",
                Dir::Rtl => "rtl",
            },
            workload.language.unwrap_or("-"),
            features,
            file.display()
        )
        .expect("writing to a string");
    }
    std::fs::write(directory.join("cases.tsv"), table)
}

struct Options {
    mode: String,
    reps: u32,
    ms: u64,
    only: Option<String>,
    label: String,
}

fn measure(options: &Options, workload: &Workload, mode: &str, harfbuzz: &str) {
    let data: &'static [u8] = Vec::leak(workload.font_data());
    let text = workload.text.as_str();
    let rust: Box<dyn Fn() -> usize + '_> = match mode {
        "warm" => {
            let shaper = RustShaper::new(workload, data);
            Box::new(move || shaper.shape(text))
        },
        "plan" => {
            let shaper = RustShaper::new(workload, data);
            Box::new(move || shaper.make_plan())
        },
        _ => Box::new(move || RustShaper::new(workload, data).shape(text)),
    };
    let buzz: Box<dyn Fn() -> usize + '_> = match mode {
        "warm" => {
            let shaper = HarfbuzzShaper::new(workload, data);
            Box::new(move || shaper.shape(text))
        },
        "plan" => {
            let shaper = HarfbuzzShaper::new(workload, data);
            Box::new(move || shaper.make_plan())
        },
        _ => Box::new(move || HarfbuzzShaper::new(workload, data).shape(text)),
    };
    let libraries: [(&str, &dyn Fn() -> usize); 2] = [("harfrust", &*rust), (harfbuzz, &*buzz)];

    // Warm up, and say how many calls a sample is.
    let calls: Vec<u64> = libraries
        .iter()
        .map(|(_, run)| {
            for _ in 0..3 {
                black_box(run());
            }
            calibrate(*run, options.ms)
        })
        .collect();
    let glyphs: Vec<usize> = libraries.iter().map(|(_, run)| run()).collect();
    let characters = text.chars().count();
    for rep in 0..options.reps {
        for (index, (library, run)) in libraries.iter().enumerate() {
            let ns = per_call(*run, calls[index]);
            println!(
                "{}\t{library}\t{mode}\t{}\t{}\t{rep}\t{ns:.1}\t{}\t{characters}",
                options.label, workload.name, workload.group, glyphs[index]
            );
        }
    }
}

fn main() -> ExitCode {
    let mut options = Options {
        mode: "both".to_owned(),
        reps: 7,
        ms: 100,
        only: None,
        label: "rust".to_owned(),
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .unwrap_or_else(|| panic!("{name} needs a value"))
        };
        match argument.as_str() {
            "--mode" => options.mode = value("--mode"),
            "--reps" => options.reps = value("--reps").parse().expect("--reps: a number"),
            "--ms" => options.ms = value("--ms").parse().expect("--ms: a number"),
            "--only" => options.only = Some(value("--only")),
            "--label" => options.label = value("--label"),
            "--write-cases" => {
                let directory = value("--write-cases");
                return match write_cases(Path::new(&directory)) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => {
                        eprintln!("cannot write the cases to {directory}: {error}");
                        ExitCode::FAILURE
                    },
                };
            },
            other => {
                eprintln!("unknown argument {other}; see the top of src/bin/bench.rs");
                return ExitCode::from(2);
            },
        }
    }

    let harfbuzz = format!("harfbuzz-{}", harfbuzz_version());
    eprintln!(
        "preck-shaping-bench: harfrust against {harfbuzz}, {} samples of about {} ms",
        options.reps, options.ms
    );
    for workload in workloads() {
        if options
            .only
            .as_ref()
            .is_some_and(|only| !workload.name.contains(only.as_str()))
        {
            continue;
        }
        for mode in ["warm", "cold", "plan"] {
            let wanted = match options.mode.as_str() {
                "both" => mode != "plan",
                "all" => true,
                chosen => chosen == mode,
            };
            if wanted {
                measure(&options, &workload, mode, &harfbuzz);
            }
        }
    }
    ExitCode::SUCCESS
}
