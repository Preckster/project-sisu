# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Broken versions of the reviews of issue #944 (docs/design/process-lockdown-windows.md, section 5.13).

A RECORD. Nothing in the automated checks runs this. It was run as a job by hand (docs/checks.md, "Jobs by hand"),
on Windows Server 2022: the tests of preck-process as they are, which have to pass, and then five versions that
have to fail: a content process that inherits the write end of one more pipe, one that inherits one more event of
the first process, `--sandbox` without `job-ui`, under which a child gets back to the user's desktop, a launcher
that keeps a copy of the end of the control pipe that it puts into the child, and a content process that inherits
a copy of the first process's handle of the directory of the session's names. The output
of the tests goes through pipes, as in the checks: with the output in a file, a child held that file (before #936).
"""

import os
import pathlib
import subprocess

ROOT = pathlib.Path.cwd()
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
LOCKDOWN = ROOT / "preck/process/src/windows_lockdown.rs"

ONE_MORE_PIPE = [
    (
        "        let creation = Creation {\n",
        "        let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());\n"
        "        let attributes = windows_sys::Win32::Security::SECURITY_ATTRIBUTES {\n"
        "            nLength: 24,\n"
        "            lpSecurityDescriptor: ptr::null_mut(),\n"
        "            bInheritHandle: 1,\n"
        "        };\n"
        "        // SAFETY: a broken version for a test: a pipe whose write end is inherited.\n"
        "        #[allow(unsafe_code)]\n"
        "        let ok = unsafe {\n"
        "            windows_sys::Win32::System::Pipes::CreatePipe(&mut read, &mut write, &attributes, 0)\n"
        "        };\n"
        "        assert!(ok != 0);\n"
        "        let mut all_handles = inherited.handles().to_vec();\n"
        "        all_handles.push(write);\n"
        "        let creation = Creation {\n",
    ),
    ("            inherit: inherited.handles(),\n", "            inherit: &all_handles,\n"),
]


ONE_MORE_EVENT = [
    (
        "        let creation = Creation {\n",
        "        let attributes = windows_sys::Win32::Security::SECURITY_ATTRIBUTES {\n"
        "            nLength: 24,\n"
        "            lpSecurityDescriptor: ptr::null_mut(),\n"
        "            bInheritHandle: 1,\n"
        "        };\n"
        "        // SAFETY: a broken version for a test: an event with no name that is inherited.\n"
        "        #[allow(unsafe_code)]\n"
        "        let event = unsafe {\n"
        "            windows_sys::Win32::System::Threading::CreateEventW(&attributes, 1, 0, ptr::null())\n"
        "        };\n"
        "        assert!(!event.is_null());\n"
        "        let mut all_handles = inherited.handles().to_vec();\n"
        "        all_handles.push(event);\n"
        "        let creation = Creation {\n",
    ),
    ("            inherit: inherited.handles(),\n", "            inherit: &all_handles,\n"),
]

WITHOUT_JOB_UI = [('"low,job,job-ui,policies,', '"low,job,policies,')]

CREATION = "        let creation = Creation {\n"
INHERIT = ("            inherit: inherited.handles(),\n", "            inherit: &all_handles,\n")

# The launcher keeps a copy of the end of the control pipe, the first handle of its list, that
# it puts into the child.
A_KEPT_END = [
    (
        CREATION,
        "        if let Some(&first) = inherited.handles().first() {\n"
        "            // SAFETY: a broken version for a test: the handle is open here.\n"
        "            #[allow(unsafe_code)]\n"
        "            let end = unsafe { std::os::windows::io::BorrowedHandle::borrow_raw(first) };\n"
        '            std::mem::forget(end.try_clone_to_owned().expect("a copy"));\n'
        "        }\n" + CREATION,
    ),
]

# An inheritable copy of the first process's own handle of the directory of the session's names
# is on the list of handles to inherit. The handle is looked for among all of this process's:
# the type first, because the question after the name of a file can wait for ever.
ONE_MORE_DIRECTORY = [
    (
        CREATION,
        "        let mut all_handles = inherited.handles().to_vec();\n"
        "        all_handles.push(a_copy_of_the_directory_of_names());\n" + CREATION,
    ),
    INHERIT,
    (
        "fn step<T>(",
        r"""#[allow(unsafe_code)]
fn a_copy_of_the_directory_of_names() -> RawHandle {
    use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    type Query = unsafe extern "system" fn(RawHandle, u32, *mut u64, u32, *mut u32) -> i32;
    let library: Vec<u16> = "ntdll.dll\0".encode_utf16().collect();
    // SAFETY: a broken version for a test: the function has this signature, each buffer is as
    // long as is said, and the text of an answer is inside it.
    unsafe {
        let found = GetProcAddress(
            GetModuleHandleW(library.as_ptr()),
            c"NtQueryObject".as_ptr().cast(),
        );
        let query: Query = std::mem::transmute(found.expect("NtQueryObject"));
        for value in (4usize..0x10000).step_by(4) {
            let handle = value as RawHandle;
            // 1 is the name of the object, 2 its type.
            let text = |class: u32| {
                let mut buffer = [0u64; 512];
                let mut needed = 0;
                if query(handle, class, buffer.as_mut_ptr(), 4096, &mut needed) < 0 {
                    return String::new();
                }
                let start = buffer[1] as *const u16;
                if start.is_null() {
                    return String::new();
                }
                let length = usize::from(buffer[0] as u16) / 2;
                String::from_utf16_lossy(std::slice::from_raw_parts(start, length))
            };
            if text(2) != "Directory" {
                continue;
            }
            let name = text(1);
            if name.starts_with(r"\Sessions\") && name.ends_with(r"\BaseNamedObjects") {
                let this = GetCurrentProcess();
                let mut copy = std::ptr::null_mut();
                let done =
                    DuplicateHandle(this, handle, this, &mut copy, 0, 1, DUPLICATE_SAME_ACCESS);
                assert!(done != 0);
                return copy;
            }
        }
    }
    panic!("no handle of the directory of the session's names");
}

fn step<T>(""",
    ),
]

# What the output of a test says where it found something.
FOUND = (
    "files that cannot be named",
    "object of the first process",
    "handles of the directory",
    "from the user's desktop",
)


def say(line: str) -> None:
    print(line, flush=True)
    with open(RESULTS / "summary.md", "a", encoding="utf-8") as file:
        file.write(line + "\n\n")


def test(name: str) -> None:
    command = ["cargo", "test", "--locked", "-p", "preck-process", "--no-fail-fast", "--", "--nocapture"]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=ROOT)
    try:
        output, errors = process.communicate(timeout=2400)
    except subprocess.TimeoutExpired:
        subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], check=False)
        output, errors = process.communicate(timeout=60)
    text = output.decode("utf-8", "replace") + "\n--- standard error\n" + errors.decode("utf-8", "replace")
    (RESULTS / f"{name}.txt").write_text(text, encoding="utf-8")
    say(f"{name}: exit code {process.returncode}")
    lines = text.splitlines()
    for number, line in enumerate(lines):
        if line == "failures:" or any(word in line for word in FOUND):
            say("```\n" + "\n".join(part[:300] for part in lines[number : number + 12]) + "\n```")


def broken(name: str, replacements: list[tuple[str, str]]) -> None:
    before = LOCKDOWN.read_bytes()
    try:
        text = before.decode("utf-8").replace("\r\n", "\n")
        for old, new in replacements:
            if text.count(old) != 1:
                raise SystemExit(f"not exactly once: {old!r}")
            text = text.replace(old, new)
        LOCKDOWN.write_text(text, encoding="utf-8", newline="\n")
        test(name)
    finally:
        LOCKDOWN.write_bytes(before)


test("as-it-is")
broken("one-more-pipe", ONE_MORE_PIPE)
broken("one-more-event", ONE_MORE_EVENT)
broken("sandbox-without-job-ui", WITHOUT_JOB_UI)
broken("a-kept-end-of-the-control-pipe", A_KEPT_END)
broken("one-more-directory-handle", ONE_MORE_DIRECTORY)
