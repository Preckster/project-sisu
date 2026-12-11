// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `preck-headless licences` and the address of the source in `--help` (issue #190). The program
//! is run as a person runs it, and nothing here starts an engine or needs a network.

use std::process::{Command, Output};

const SOURCE: &str = "https://github.com/Preckster/project-sisu";

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_preck-headless"))
        .args(arguments)
        .output()
        .expect("preck-headless could not be started")
}

#[test]
fn the_command_writes_a_page_that_names_servo() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("licences.html");
    let output = run(&["licences", "--output", file.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    let page = std::fs::read_to_string(&file).unwrap();
    assert!(page.contains("servo"), "the page does not name servo");
    assert!(page.contains("preck-headless"));
    assert!(page.contains(SOURCE));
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
    assert!(page.contains("servo"));
}

#[test]
fn a_dash_prints_the_page() {
    let output = run(&["licences", "--output", "-"]);
    assert!(output.status.success(), "{output:?}");
    let page = String::from_utf8(output.stdout).unwrap();
    assert!(page.contains("servo") && page.contains("<html>"));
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
