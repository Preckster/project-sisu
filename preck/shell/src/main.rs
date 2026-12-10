// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `preck-shell` command line.

use std::process::ExitCode;

use preck_shell::cli::{self, Command};

fn main() -> ExitCode {
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(Command::Run(options)) => options,
        Ok(Command::Help) => {
            print!("{}", cli::USAGE);
            return ExitCode::SUCCESS;
        },
        Ok(Command::Version) => {
            println!("preck-shell {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        },
        Err(message) => {
            eprintln!("preck-shell: {message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        },
    };

    if let Err(error) = preck_shell::app::run(options) {
        eprintln!("preck-shell: the window could not be opened: {error}");
        return ExitCode::from(2);
    }
    ExitCode::from(preck_shell::app::exit_code() as u8)
}
