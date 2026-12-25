// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The program that the tests of `preck-process` name as a child. It is what servoshell is to the
//! engine: a program that does one thing first, which is to enter as a child.

mod descriptors;
mod probe;
mod say;

use std::process::exit;

use preck_process::{CONTENT_PROCESS_ARGUMENT, Lockdown, enter_with};

use crate::probe::{PLAIN_VARIABLE, PlainLockdown, Probe, RecordingLockdown};

fn main() {
    let mut arguments = std::env::args().skip(1);
    let (Some(flag), Some(token)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: preck-process-test-child {CONTENT_PROCESS_ARGUMENT} <token>");
        exit(2);
    };
    if flag != CONTENT_PROCESS_ARGUMENT {
        eprintln!("not a child: {flag}");
        exit(2);
    }

    let lockdown = RecordingLockdown::in_child();
    let lockdown: Option<&dyn Lockdown> = if std::env::var_os(PLAIN_VARIABLE).is_some() {
        Some(&PlainLockdown)
    } else {
        lockdown.as_ref().map(|l| l as &dyn Lockdown)
    };
    let bootstrap = match enter_with::<Probe>(token, lockdown) {
        Ok(bootstrap) => bootstrap,
        Err(error) => {
            eprintln!("could not enter: {error}");
            exit(1);
        },
    };
    let kind = bootstrap.kind();
    if bootstrap.payload().end_before_started {
        exit(3);
    }
    let probe = bootstrap.started().expect("the launcher is still there");

    let program = std::env::current_exe().expect("the program's own path");
    let name = program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // The test about descriptors in flight (F37) asks the child to fill sockets with them, or to
    // try to send one, and to say what it was given.
    let descriptors = descriptors::report(probe.descriptors.as_deref());
    if let Some(what) = &probe.say {
        let (report, stay) = say::say(what);
        probe
            .reply
            .send(format!("kind={kind:?} program={name}|{report}"))
            .expect("the test is still there");
        if stay {
            // The test ends it.
            std::thread::sleep(std::time::Duration::from_secs(120));
        }
        return;
    }
    probe
        .reply
        .send(format!(
            "kind={kind:?} program={name}{}",
            descriptors.as_deref().unwrap_or_default()
        ))
        .expect("the test is still there");
    if descriptors.is_some() {
        // What was put in flight stays there until the process ends: the test ends it.
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
