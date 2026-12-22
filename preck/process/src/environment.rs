// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The environment of a child: the variables on a written list and nothing else (issue #570,
//! `docs/design/process-split.md`, section 3.7, which has the reason for each).
//!
//! What a child's environment holds is in the child's memory, where a page that takes the
//! process over can read it and no lockdown can hide it. So it is a list of what is allowed: a
//! variable that nobody has thought of is dropped. [`Launcher`](crate::Launcher) applies it to
//! every child that it starts.

use std::ffi::{OsStr, OsString};
use std::process::Command;

use crate::Confinement;

/// What every child is given, on every system: the time zone.
const EVERY_SYSTEM: &[&str] = &["TZ"];

/// What a child is given on Linux and the other systems of its family.
#[cfg(not(windows))]
const THIS_SYSTEM: &[&str] = &[
    // The language and the formats of the person.
    "LANG",
    "LANGUAGE",
    "LC_ADDRESS",
    "LC_ALL",
    "LC_COLLATE",
    "LC_CTYPE",
    "LC_IDENTIFICATION",
    "LC_MEASUREMENT",
    "LC_MESSAGES",
    "LC_MONETARY",
    "LC_NAME",
    "LC_NUMERIC",
    "LC_PAPER",
    "LC_TELEPHONE",
    "LC_TIME",
    // Where the time zones are, on a system that keeps them elsewhere.
    "TZDIR",
    // Where the program's libraries are, on an installation that has to say it.
    "LD_LIBRARY_PATH",
];

/// What a child is given on Windows.
#[cfg(windows)]
const THIS_SYSTEM: &[&str] = &[
    // Windows and its libraries find their own files through these.
    "SystemDrive",
    "SystemRoot",
    "windir",
];

/// Where the sound server is. Only a child that is not locked down is given these: a locked down
/// one cannot reach the server.
#[cfg(not(windows))]
const SOUND: &[&str] = &[
    "PIPEWIRE_REMOTE",
    "PIPEWIRE_RUNTIME_DIR",
    "PULSE_SERVER",
    "XDG_RUNTIME_DIR",
];
#[cfg(windows)]
const SOUND: &[&str] = &[];

/// Where GStreamer finds its plug-ins and keeps the list of them, on an installation that has to
/// say it. For audio and video, in a content process that is not locked down and in the media
/// process.
const MEDIA: &[&str] = &[
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_PATH_1_0",
    "GST_PLUGIN_SCANNER",
    "GST_PLUGIN_SCANNER_1_0",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "GST_REGISTRY",
    "GST_REGISTRY_1_0",
];

/// What a developer build (one with debug assertions) gives as well, and a release build does
/// not: the variables for debugging and testing.
const DEVELOPER_BUILDS: &[&str] = &[
    "GST_DEBUG",
    "GST_DEBUG_NO_COLOR",
    "PRECK_LOCKDOWN_STACKS",
    "RUST_BACKTRACE",
    "RUST_LIB_BACKTRACE",
    "RUST_LOG",
    "RUST_LOG_STYLE",
    "RUST_MIN_STACK",
    // Servo's test of the multi-process mode (`components/servo/tests/multiprocess.rs`) names
    // the directory in which its content processes write down who they are.
    "SERVO_TEST_CONTENT_PROCESS_LIST",
    // A developer's build on Windows finds GStreamer's libraries on the path and writes
    // temporary files; a release build has the libraries beside the program.
    #[cfg(windows)]
    "PATH",
    #[cfg(windows)]
    "TEMP",
    #[cfg(windows)]
    "TMP",
];

/// Give the child that `command` describes the variables of this process that are on the list,
/// and no others; which those are depends on `confinement`. What is set on `command` afterwards (by a
/// [`Lockdown::prepare`](crate::Lockdown::prepare)) is added to them.
///
/// [`Launcher::spawn`](crate::Launcher::spawn) calls this, so a child that it starts needs
/// nothing more. It is public for code that starts a child through a lockdown's hooks alone.
pub fn set_child_environment(command: &mut Command, confinement: Confinement) {
    set_from(
        command,
        std::env::vars_os(),
        cfg!(debug_assertions),
        confinement,
    );
}

/// [`set_child_environment`], with the variables to choose from as an argument.
pub(crate) fn set_from(
    command: &mut Command,
    variables: impl IntoIterator<Item = (OsString, OsString)>,
    developer_build: bool,
    confinement: Confinement,
) {
    command.env_clear();
    command.envs(
        variables
            .into_iter()
            .filter(|(name, _)| is_allowed(name, developer_build, confinement)),
    );
}

fn is_allowed(name: &OsStr, developer_build: bool, confinement: Confinement) -> bool {
    let sound = match confinement {
        Confinement::Open => SOUND,
        Confinement::LockedDown => &[],
    };
    let developer: &[&str] = if developer_build {
        DEVELOPER_BUILDS
    } else {
        &[]
    };
    [EVERY_SYSTEM, THIS_SYSTEM, sound, MEDIA, developer]
        .into_iter()
        .flatten()
        .any(|allowed| {
            // Windows does not tell capital letters from small ones in these names.
            if cfg!(windows) {
                name.eq_ignore_ascii_case(allowed)
            } else {
                name == *allowed
            }
        })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::process::Command;

    use super::set_from;
    use crate::Confinement;

    /// The names that a child gets from `names`, sorted.
    fn given(names: &[&str], developer_build: bool) -> Vec<String> {
        given_to(names, developer_build, Confinement::Open)
    }

    fn given_to(names: &[&str], developer_build: bool, confinement: Confinement) -> Vec<String> {
        let mut command = Command::new("never-started");
        set_from(
            &mut command,
            names
                .iter()
                .map(|name| (OsString::from(name), OsString::from("value"))),
            developer_build,
            confinement,
        );
        let mut given: Vec<String> = command
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        given.sort_unstable();
        given
    }

    #[test]
    fn a_variable_that_is_not_on_the_list_is_dropped() {
        let secrets = [
            "http_proxy",
            "HTTP_PROXY",
            "https_proxy",
            "HTTPS_PROXY",
            "no_proxy",
            "ALL_PROXY",
            "A_NAME_NOBODY_HAS_THOUGHT_OF",
            "GITHUB_TOKEN",
            "HOME",
            "USER",
            "USERNAME",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "SSH_AUTH_SOCK",
            "LC_A_SECRET",
            "GST_A_SECRET",
            "TZ_TOKEN",
        ];
        for developer_build in [false, true] {
            assert_eq!(given(&secrets, developer_build), Vec::<String>::new());
        }
    }

    #[test]
    fn a_child_gets_the_time_zone_and_what_its_system_needs() {
        #[cfg(not(windows))]
        let needed = ["LANG", "LC_ALL", "TZ", "XDG_RUNTIME_DIR"];
        // In capitals, as some programs that start the browser write them.
        #[cfg(windows)]
        let needed = ["SYSTEMDRIVE", "SYSTEMROOT", "TZ", "WINDIR"];
        assert_eq!(given(&needed, false), needed);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_locked_down_content_process_gets_no_sound_variables() {
        let sound = [
            "PIPEWIRE_REMOTE",
            "PIPEWIRE_RUNTIME_DIR",
            "PULSE_SERVER",
            "XDG_RUNTIME_DIR",
        ];
        for developer_build in [false, true] {
            assert_eq!(given_to(&sound, developer_build, Confinement::Open), sound);
            assert_eq!(
                given_to(&sound, developer_build, Confinement::LockedDown),
                Vec::<String>::new()
            );
        }
    }

    /// The variables above are those that are set on the command. This one starts a program, to
    /// show that it gets no other of this process's variables either.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_that_is_started_inherits_nothing_else() {
        assert!(
            std::env::var_os("PATH").is_some(),
            "a variable to be dropped"
        );
        let mut command = Command::new("/usr/bin/env");
        set_from(
            &mut command,
            [
                (OsString::from("TZ"), OsString::from("UTC")),
                (OsString::from("PATH"), OsString::from("/bin")),
            ],
            false,
            Confinement::Open,
        );
        let output = command.output().expect("env runs");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "TZ=UTC\n");
    }

    #[test]
    fn only_a_developer_build_passes_the_variables_for_debugging() {
        let debugging = ["RUST_BACKTRACE", "RUST_LOG"];
        assert_eq!(given(&debugging, true), debugging);
        assert_eq!(given(&debugging, false), Vec::<String>::new());
    }
}
