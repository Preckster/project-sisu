// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `preck-headless licences` and the address of the source in `--help` (issue #190). The program
//! is run as a person runs it, and nothing here starts an engine or needs a network.

use std::process::{Command, Output};

const SOURCE: &str = "https://github.com/Preckster/project-sisu";

/// What the page says about the engine: this program starts it, and does not contain it.
const STARTS_SERVO: &str =
    "starts the <a href=\"https://servo.org/\">Servo</a> engine as a separate program";

/// Whether the page lists the package `name`: the link `>name 1.2.3<` of its licence. The words
/// of the template (`servo.org`) are not a package.
fn lists_package(page: &str, name: &str) -> bool {
    let start = format!(">{name} ");
    page.match_indices(&start).any(|(at, _)| {
        let rest = &page[at + start.len()..];
        rest.starts_with(|c: char| c.is_ascii_digit()) &&
            rest.find('<').is_some_and(|end| !rest[..end].contains('>'))
    })
}

/// What the page that comes out must hold, for this program.
fn assert_the_page_is_this_programs(page: &str) {
    assert!(
        lists_package(page, "preck-headless"),
        "the page does not list preck-headless"
    );
    assert!(
        page.contains(STARTS_SERVO),
        "the page does not say that this program starts Servo"
    );
    assert!(
        !lists_package(page, "servo"),
        "this program does not contain Servo"
    );
    assert!(page.contains(SOURCE));
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_preck-headless"))
        .args(arguments)
        .output()
        .expect("preck-headless could not be started")
}

#[test]
fn the_command_writes_this_programs_page() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("licences.html");
    let output = run(&["licences", "--output", file.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let page = std::fs::read_to_string(&file).unwrap();
    assert_the_page_is_this_programs(&page);
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("licences.html"), "{said}");
}

#[test]
fn without_a_name_the_file_is_licences_html_in_the_current_directory() {
    let directory = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_preck-headless"))
        .arg("licences")
        .current_dir(directory.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let page = std::fs::read_to_string(directory.path().join("LICENCES.html")).unwrap();
    assert_the_page_is_this_programs(&page);
}

#[test]
fn a_dash_prints_the_page() {
    let output = run(&["licences", "--output", "-"]);
    assert!(output.status.success(), "{output:?}");
    let page = String::from_utf8(output.stdout).unwrap();
    assert!(page.starts_with("<html>"));
    assert_the_page_is_this_programs(&page);
}

#[test]
fn the_help_names_the_command_and_the_address_of_the_source() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("preck-headless licences"), "{help}");
    assert!(help.contains(SOURCE), "{help}");
}

#[test]
fn a_mistake_is_a_usage_error() {
    let output = run(&["licences", "--nothing"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
