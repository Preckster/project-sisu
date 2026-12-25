// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The written list of the handles of a content process, and the comparison with it. Two tests
//! hold handles against it: `tests/windows_lockdown.rs` those of the probe's child (issue #944),
//! and `preck-headless smoke --sandbox` those of servoshell's content processes (issue #945).
//! The module that includes this one includes `windows_handles.rs` beside it.

use super::windows_handles::Held;

/// The written list (issue #944, item 10 of the work list): what a content process may hold a
/// handle of when it has entered and started. An entry is a type of object and the name of the
/// object as [`as_written`] writes it; a name that ends in `*` is what a name begins with. A
/// handle that no entry covers fails the test, and so a new one is looked at before it is
/// written here.
///
/// There is no process, no thread and no token among them.
const THE_HANDLES_OF_A_CONTENT_PROCESS: &[(&str, &str)] = &[
    // What the program's start-up and Windows' own libraries make, with no name.
    ("Event", ""),
    ("IoCompletion", ""),
    ("IRTimer", ""),
    ("TpWorkerFactory", ""),
    ("WaitCompletionPacket", ""),
    ("SchedulerSharedData", ""),
    // The connection to Windows' own server process, and what reports events to Windows'
    // tracing. Neither can be asked for a name from outside.
    ("ALPC Port", ""),
    ("EtwRegistration", "(cannot be copied)"),
    // Where Windows keeps the libraries that are loaded already, and the names of the session.
    ("Directory", r"\KnownDlls"),
    ("Directory", r"\Sessions\N\BaseNamedObjects"),
    (
        "Mutant",
        r"\Sessions\N\BaseNamedObjects\SMN:N:N:WilStaging_N",
    ),
    (
        "Semaphore",
        r"\Sessions\N\BaseNamedObjects\SMN:N:N:WilStaging_N_p*",
    ),
    // Keys of the registry that were opened before the token could refuse it.
    ("Key", r"\REGISTRY\MACHINE"),
    (
        "Key",
        r"\REGISTRY\MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options",
    ),
    ("Key", r"\REGISTRY\MACHINE\SOFTWARE\Microsoft\Ole"),
    (
        "Key",
        r"\REGISTRY\MACHINE\SYSTEM\ControlSetN\Control\Nls\Sorting\Versions",
    ),
    (
        "Key",
        r"\REGISTRY\MACHINE\SYSTEM\ControlSetN\Control\Session Manager",
    ),
    (
        "Key",
        r"\REGISTRY\USER\S-N-N-N-N-N-N-N_Classes\Local Settings",
    ),
    (
        "Key",
        r"\REGISTRY\USER\S-N-N-N-N-N-N-N_Classes\Local Settings\Software\Microsoft",
    ),
    // The random numbers of the system.
    ("File", r"\Device\CNG"),
    // Windows Server 2022 alone: semaphores with no name, and the device of the part of
    // Windows' kernel that does its cryptography for programs.
    ("Semaphore", ""),
    ("File", r"\Device\KsecDD"),
    // The control pipe and the channels of the launcher.
    ("File", r"\Device\NamedPipe\rust-ipc-*"),
    // The folder that the process was started in, which every process holds.
    ("File", "(the working directory)"),
];

/// What a child may hold that the first process holds too: the object itself, and not one like
/// it: the two directories, which are Windows' own and which every process opens. A child's
/// standard output and standard error are pipes that the launcher makes for it (issue #936). No
/// pipe of the launcher is among what may be shared: each end of a pipe is an object of its own,
/// and the launcher keeps none of the ends that it puts into the child. Everything else on the
/// list above has to be the child's own: an entry there is a type and a name, which an object of
/// the first process can have as well.
const SHARED_WITH_THE_FIRST_PROCESS: &[(&str, &str)] = &[
    ("Directory", r"\KnownDlls"),
    ("Directory", r"\Sessions\N\BaseNamedObjects"),
];

/// Standard output and standard error, which are pipes of the child's own: the question for
/// their names is not answered. Such an answer says nothing about the file, so these are
/// counted, and a child holds no more than the two.
const FILES_THAT_CANNOT_BE_NAMED: usize = 2;

/// The two directories of Windows that are on the list. A child holds no more than one handle
/// of each: a second one would be of the same object, and pass as the first does.
const DIRECTORIES_HELD_ONCE: [&str; 2] = [r"\KnownDlls", r"\Sessions\N\BaseNamedObjects"];

/// A name as the written list has it: each run of digits as `N`, and the folder that this
/// process is in, which a child is started in, in words.
fn as_written(name: &str) -> String {
    let here = std::env::current_dir().expect("the working directory");
    let here = here.to_string_lossy();
    // Without the drive: the name of a file begins with the device that it is on.
    let here = here.split_once(':').map_or(&*here, |(_, path)| path);
    if name.starts_with(r"\Device\HarddiskVolume") && name.ends_with(here) {
        return "(the working directory)".to_owned();
    }
    let mut written = String::new();
    let mut in_a_number = false;
    for character in name.chars() {
        if !character.is_ascii_digit() {
            written.push(character);
        } else if !in_a_number {
            written.push('N');
        }
        in_a_number = character.is_ascii_digit();
    }
    written
}

/// Whether the entry of the written list covers a name.
fn covers(entry: &str, name: &str) -> bool {
    entry
        .strip_suffix('*')
        .map_or(name == entry, |beginning| name.starts_with(beginning))
}

/// What of `held`, the handles of one content process, is not as the written list has it, in
/// words that begin with `under`; nothing, if everything is listed. `more` is what this process
/// may hold besides what is on the list, and `more_shared` what it may share with the first
/// process besides the two directories.
pub fn not_on_the_list(
    under: &str,
    held: &[Held],
    more: &[(&str, &str)],
    more_shared: &[(&str, &str)],
) -> Vec<String> {
    let mut not_listed = Vec::new();
    for directory in DIRECTORIES_HELD_ONCE {
        let handles = held
            .iter()
            .filter(|handle| handle.kind == "Directory" && as_written(&handle.name) == directory)
            .count();
        if handles > 1 {
            not_listed.push(format!(
                "{under}: {handles} handles of the directory {directory:?}, and not one"
            ));
        }
    }
    let mut not_named = 0;
    for handle in held {
        let name = as_written(&handle.name);
        let on = |(kind, entry): &(&str, &str)| handle.kind == *kind && covers(entry, &name);
        if !handle.shared_with.is_empty() &&
            !SHARED_WITH_THE_FIRST_PROCESS
                .iter()
                .chain(more_shared)
                .any(on)
        {
            not_listed.push(format!(
                "{under}: {} {name:?} (access {:#x}) is an object of the first process",
                handle.kind, handle.access
            ));
        }
        if handle.kind == "File" && ["(cannot be asked)", "(no answer)"].contains(&&*name) {
            not_named += 1;
            continue;
        }
        if !THE_HANDLES_OF_A_CONTENT_PROCESS.iter().chain(more).any(on) {
            not_listed.push(format!(
                "{under}: {} {name:?} (access {:#x})",
                handle.kind, handle.access
            ));
        }
    }
    if not_named > FILES_THAT_CANNOT_BE_NAMED {
        not_listed.push(format!(
            "{under}: {not_named} files that cannot be named, and not {FILES_THAT_CANNOT_BE_NAMED}"
        ));
    }
    not_listed
}
