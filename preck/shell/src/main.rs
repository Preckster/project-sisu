// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `preck-shell` command line.

use std::path::Path;
use std::process::ExitCode;

use preck_shell::cli::{self, Command};
use preck_shell::{content_process, drawing, licences, limit};

fn main() -> ExitCode {
    // Before anything else: a program that was started to run pages for another one opens no
    // window and no profile, and reads no other argument (`content_process.rs`).
    if let Some(code) = content_process::run_if_asked() {
        return code;
    }

    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Run(options)) => options,
        Ok(Command::Help) => {
            print!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        },
        Ok(Command::Version) => {
            println!("preck-shell {}", preck_shell::version::version());
            return ExitCode::SUCCESS;
        },
        Err(message) => {
            eprintln!("preck-shell: {message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        },
    };

    // What draws the window, which Iced reads from the environment.
    // SAFETY: the program has started no thread yet.
    unsafe { drawing::choose(options.software) };

    // A check of the window, and a run for a picture, ends by itself if it hangs, and says
    // where it was (`limit.rs`). The limit starts before anything that can wait.
    if options.has_time_limit() {
        limit::start(limit::CHECK_LIMIT, "reading what was asked for");
    }

    // Before the engine starts, whichever of the runs below starts it.
    if options.multiprocess {
        preck_shell::engine::run_pages_in_content_processes(None);
    }

    // `--check-location` starts the engine with no window and prints what each step showed.
    if options.check_location {
        return match preck_shell::check_location::run() {
            Ok(steps) => {
                for step in steps {
                    println!("ok: {step}");
                }
                println!("preck-shell: the page test of the location passed");
                ExitCode::SUCCESS
            },
            Err(error) => {
                eprintln!("preck-shell: the page test of the location failed: {error}");
                ExitCode::from(1)
            },
        };
    }

    // `--check-system-location` starts the engine with no window and prints what each step showed.
    if options.check_system_location {
        return match preck_shell::check_system_location::run() {
            Ok(steps) => {
                for step in steps {
                    println!("ok: {step}");
                }
                println!("preck-shell: the page test of the system's location service passed");
                ExitCode::SUCCESS
            },
            Err(error) => {
                eprintln!(
                    "preck-shell: the page test of the system's location service failed: {error}"
                );
                ExitCode::from(1)
            },
        };
    }

    // The page is part of the program: writing it needs no window and no engine.
    if let Some(file) = &options.write_licences {
        if file == "-" {
            return match licences::print_page() {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("preck-shell: cannot print the licences: {error}");
                    ExitCode::from(2)
                },
            };
        }
        return match licences::write_page(Path::new(file)) {
            Ok(()) => {
                eprintln!("preck-shell: wrote the licences to {file}");
                ExitCode::SUCCESS
            },
            Err(error) => {
                eprintln!("preck-shell: cannot write {file}: {error}");
                ExitCode::from(2)
            },
        };
    }

    // `--licences` opens the window on the page: a copy in a folder of its own, which is
    // removed when this function ends.
    let mut options = options;
    let _page = if options.licences {
        match licences::Shown::write() {
            Ok(shown) => {
                options.address = Some(shown.path().to_string_lossy().into_owned());
                Some(shown)
            },
            Err(error) => {
                eprintln!("preck-shell: the licences could not be written for the window: {error}");
                return ExitCode::from(2);
            },
        }
    } else {
        None
    };

    // Two frames are shown first, so that the loss is one of a window that was being drawn.
    let lose_card = options.lose_card;
    if lose_card {
        iced_wgpu::loss::lose_after(2);
    }

    limit::step("starting the window");
    if let Err(error) = preck_shell::app::run(options) {
        eprintln!("preck-shell: the window could not be opened: {error}");
        return ExitCode::from(2);
    }
    limit::step("ending the program");
    let code = preck_shell::app::exit_code() as u8;
    if lose_card && code == 0 && !iced_wgpu::loss::recovered() {
        eprintln!("preck-shell: no frame was shown after the graphics card was lost");
        return ExitCode::from(1);
    }
    ExitCode::from(code)
}
