// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `preck-shell` command line.

use std::path::Path;
use std::process::ExitCode;

use preck_shell::cli::{self, Command, Options};
use preck_shell::data_folder::{self, Held, Nothing, Opened};
use preck_shell::{address, content_process, drawing, licences, limit};

/// Takes the folder that this run keeps things in (rules DF1 to DF9), and tells `options` which
/// it is, or why there is none. `None`: another window has the folder and took the address, and
/// this program has nothing left to do.
fn take_folder(options: &mut Options) -> Option<Option<Held>> {
    let asked = options.no_profile || (options.profile.is_none() && options.has_time_limit());
    let folder = if asked {
        Err(Nothing::Asked)
    } else {
        options
            .profile
            .take()
            .or_else(|| data_folder::default_folder(|name| std::env::var_os(name)))
            .ok_or(Nothing::NoPlace)
    };
    let opened = match folder {
        Ok(folder) => {
            // A run that ends by itself, and a page that belongs to this start, stay here.
            let own = options.has_time_limit() || options.licences || options.welcome;
            // A path is read from this program's working directory, so the first window is
            // given the whole address. What is no address is given as typed, to be refused.
            let typed = options.address.clone().unwrap_or_default();
            let whole = address::parse_address(&typed).map_or(typed, |url| url.to_string());
            data_folder::open(
                &folder,
                (!own).then_some(whole.as_str()),
                data_folder::HAND_OVER_WAIT,
            )
        },
        Err(why) => Opened::Nothing(why),
    };
    match opened {
        Opened::Use(held) => {
            options.profile = Some(held.folder.clone());
            options.takes_second_starts = true;
            Some(Some(held))
        },
        Opened::HandedOver => None,
        Opened::Nothing(why) => {
            options.profile = None;
            if let Some(said) = why.said() {
                eprintln!("preck-shell: {said}");
            }
            options.keeps_nothing = Some(why);
            Some(None)
        },
    }
}

fn main() -> ExitCode {
    let code = run();
    // A check fails when a thread panicked while it ran (`panics.rs`).
    preck_shell::panics::verdict(code)
}

fn run() -> ExitCode {
    // Before anything else: a program that was started to run pages for another one opens no
    // window and no profile, and reads no other argument (`content_process.rs`).
    if let Some(code) = content_process::run_if_asked() {
        return code;
    }

    // The process that only tries the card for another one (`drawing.rs`).
    if let Some(code) = drawing::run_probe_if_asked() {
        return code;
    }

    // Before any child is started. Pages run in this process unless asked otherwise, and a
    // library may then start one itself, such as the file window (issue #1269).
    preck_process::take_back_child_signal();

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

    // Before any other thread starts, so that no panic of a check is missed.
    if options.has_time_limit() || options.check_location || options.check_system_location {
        preck_shell::panics::watch();
    }

    // What draws the window, which Iced reads from the environment.
    // SAFETY: the program has started no thread yet.
    unsafe { drawing::choose(options.software) };

    // What the engine draws with: before the first display is initialised, which on Linux is
    // when that is settled.
    let on_the_card =
        drawing::pages_on_the_card(options.card_for_pages, drawing::card_starts, || {
            // SAFETY: the program has started no thread yet.
            unsafe { servo::SoftwareRenderingContext::ask_for_software_rendering() }
        });
    if on_the_card {
        preck_shell::engine::draw_pages_on_the_card(drawing::fast_card_preferred());
    }

    // A check of the window, and a run for a picture, ends by itself if it hangs, and says
    // where it was (`limit.rs`). The limit starts before anything that can wait.
    if options.has_time_limit() {
        limit::start(limit::CHECK_LIMIT, "reading what was asked for");
    }

    // Before the engine starts, whichever of the runs below starts it.
    if options.multiprocess {
        preck_shell::engine::run_pages_in_content_processes(None);
    }
    if options.sandbox {
        preck_shell::engine::lock_down_content_processes();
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

    // Where this run keeps things, and the lock on that folder, which is held until the window
    // and the engine are gone (`data_folder.rs`). `None`: the window that is open has the
    // address now.
    let Some(_held) = take_folder(&mut options) else {
        eprintln!("preck-shell: the address was given to the window that is open");
        return ExitCode::SUCCESS;
    };

    // Two frames are shown first, so that the loss is one of a window that was being drawn.
    let lose_card = options.lose_card;
    if lose_card {
        preck_shell::panics::card_is_lost_on_purpose();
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
