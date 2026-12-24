# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""What issue #944 ran on GitHub (docs/design/process-lockdown-windows.md, section 5.13).

A RECORD. Nothing in the automated checks runs this. It was run as a job by hand (docs/checks.md, "Jobs by hand"),
on Windows Server 2022, with four parts:

1 and 2. Broken versions of the lockdown, each of which a test of preck-process has to fail on.
3. The probe as a user who is no administrator, with the processes listed whenever it says nothing for a while (the
   child under `low,no-win32k`, item 11 of the work list); and whether the policy "Microsoft-signed images only" can
   be turned on by a process for itself.
4. servoshell, built as the Windows check builds it: an empty page thirty times with `--sandbox` and thirty times
   without, and how often the transport's line about a receiver comes.
"""

import os
import pathlib
import re
import subprocess
import time

ROOT = pathlib.Path.cwd()
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
PART = int(os.environ["JOB_PART"])
LOCKDOWN = ROOT / "preck/process/src/windows_lockdown.rs"
CREATE = ROOT / "preck/process/src/windows_create.rs"


def say(line: str) -> None:
    print(line, flush=True)
    with open(RESULTS / "summary.md", "a", encoding="utf-8") as file:
        file.write(line + "\n\n")


def run(name: str, command: list[str], limit: int = 3600) -> tuple[int, str]:
    """Run `command` with its output in a file: a broken version can leave a child behind, which would hold a pipe."""
    path = RESULTS / f"{name}.txt"
    with open(path, "wb") as file:
        process = subprocess.Popen(command, stdout=file, stderr=subprocess.STDOUT, cwd=ROOT)
        try:
            code = process.wait(timeout=limit)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/PID", str(process.pid), "/T", "/F"], check=False)
            code = -1
    return code, path.read_text(encoding="utf-8", errors="replace")


NO_QUESTION_ABOUT_PRIVILEGES = [
    (
        LOCKDOWN,
        "            if privileges != 0 {\n                return",
        "            if false && privileges != 0 {\n                return",
    ),
    (LOCKDOWN, "    if privileges != 0 {\n        return Err", "    if false && privileges != 0 {\n        return Err"),
]
LOW_KEEPS_ITS_PRIVILEGES = (
    LOCKDOWN,
    "let token = copy_of(&filtered(&own, &[], &[])?, TokenPrimary)?;",
    "let token = copy_of(&own, TokenPrimary)?;",
)
NO_TOKEN_LOSES_A_PRIVILEGE = (
    LOCKDOWN,
    "            privileges.len() as u32,\n            pointer_or_null(&privileges),",
    "            0,\n            pointer_or_null(&privileges),",
)
STARTING_TOKEN_KEEPS_ITS_PRIVILEGES = [
    (
        LOCKDOWN,
        "    let filtered = filtered(&own, &deny_only, &also_checked)?;\n",
        "    let filtered = if shape == Shape::AccessOfThisProcess {\n"
        "        let mut made = ptr::null_mut();\n"
        "        // SAFETY: a broken version for a test; the list is valid for its count.\n"
        "        #[allow(unsafe_code)]\n"
        "        let ok = unsafe {\n"
        "            CreateRestrictedToken(\n"
        "                own.as_raw_handle(), 0, 0, ptr::null(), 0, ptr::null(),\n"
        "                also_checked.len() as u32, also_checked.as_ptr(), &mut made,\n"
        "            )\n"
        "        };\n"
        "        assert!(ok != 0);\n"
        "        owned(made)\n"
        "    } else {\n"
        "        self::filtered(&own, &deny_only, &also_checked)?\n"
        "    };\n",
    ),
]
AN_INHERITABLE_PROCESS_HANDLE_MORE = [
    (
        LOCKDOWN,
        "        let creation = Creation {\n",
        "        let mut more = ptr::null_mut();\n"
        "        // SAFETY: a broken version for a test: a handle of this process that is inherited.\n"
        "        #[allow(unsafe_code)]\n"
        "        let ok = unsafe {\n"
        "            windows_sys::Win32::Foundation::DuplicateHandle(\n"
        "                GetCurrentProcess(), GetCurrentProcess(), GetCurrentProcess(), &mut more,\n"
        "                0, 1, windows_sys::Win32::Foundation::DUPLICATE_SAME_ACCESS,\n"
        "            )\n"
        "        };\n"
        "        assert!(ok != 0);\n"
        "        let mut all_handles = inherited.handles().to_vec();\n"
        "        all_handles.push(more);\n"
        "        let creation = Creation {\n",
    ),
    (LOCKDOWN, "            inherit: inherited.handles(),\n", "            inherit: &all_handles,\n"),
]

BROKEN = {
    1: [
        ("as it is", []),
        (
            "the child is not told which desktop",
            [(CREATE, "startup.StartupInfo.lpDesktop = desktop.as_mut_ptr();", "let _ = desktop;")],
        ),
        ("desktop is not turned on", [(LOCKDOWN, 'no-child,strict-handles,desktop";', 'no-child,strict-handles";')]),
        (
            "the child does not ask which desktop it is on",
            [
                (
                    LOCKDOWN,
                    "if made_on.as_deref() != Some(on.as_str()) {",
                    "if false && made_on.as_deref() != Some(on.as_str()) {",
                )
            ],
        ),
        ("the token of `low` keeps its privileges", [LOW_KEEPS_ITS_PRIVILEGES]),
        (
            "the token of `low` keeps its privileges, and nothing asks",
            [LOW_KEEPS_ITS_PRIVILEGES, *NO_QUESTION_ABOUT_PRIVILEGES],
        ),
    ],
    2: [
        ("no token loses a privilege", [NO_TOKEN_LOSES_A_PRIVILEGE]),
        ("no token loses a privilege, and nothing asks", [NO_TOKEN_LOSES_A_PRIVILEGE, *NO_QUESTION_ABOUT_PRIVILEGES]),
        ("the starting token keeps its privileges", STARTING_TOKEN_KEEPS_ITS_PRIVILEGES),
        (
            "the starting token keeps its privileges, and nothing asks",
            [*STARTING_TOKEN_KEEPS_ITS_PRIVILEGES, *NO_QUESTION_ABOUT_PRIVILEGES],
        ),
        (
            "no list of handles is given to Windows",
            [
                (
                    CREATE,
                    "    if !handles.is_empty() {\n        attributes.set(",
                    "    if false && !handles.is_empty() {\n        attributes.set(",
                )
            ],
        ),
        ("a handle of the first process more is inherited", AN_INHERITABLE_PROCESS_HANDLE_MORE),
    ],
}


def broken_versions() -> None:
    test = ["cargo", "test", "--locked", "-p", "preck-process", "--no-fail-fast", "--", "--nocapture"]
    say("| Broken version | Exit code | Tests that failed |\n| --- | --- | --- |")
    for number, (name, replacements) in enumerate(BROKEN[PART]):
        before = {path: path.read_bytes() for path in (LOCKDOWN, CREATE)}
        try:
            for path, old, new in replacements:
                text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
                if text.count(old) != 1:
                    raise SystemExit(f"{name}: not exactly once in {path.name}: {old!r}")
                path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")
            code, output = run(f"broken-{PART}-{number}", test, 1500)
        finally:
            for path, content in before.items():
                path.write_bytes(content)
        failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", output, re.MULTILINE)))
        if "error: could not compile" in output:
            failed = ["DID NOT COMPILE"]
        say(f"| {name} | {code} | {', '.join(failed) or 'none'} |")
        wrong = [line for line in output.splitlines() if line.startswith("probe-requirement|")]
        for line in wrong[:12]:
            print("    " + line[:300], flush=True)


OTHER_USER = r"""
$letters = (48..57) + (65..90) + (97..122)
$password = -join ($letters | Get-Random -Count 28 | ForEach-Object { [char]$_ })
$secure = ConvertTo-SecureString ($password + 'aA1!') -AsPlainText -Force
New-LocalUser -Name 'preckprobe' -Password $secure -AccountNeverExpires | Out-Null
Add-LocalGroupMember -Group 'Users' -Member 'preckprobe'
$credential = [System.Management.Automation.PSCredential]::new('preckprobe', $secure)
$test = Get-ChildItem target\debug\deps\windows_lockdown-*.exe | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $test) { throw 'the test program was not found' }
$public = 'C:\Users\Public\preck-probe'
New-Item -ItemType Directory -Path $public | Out-Null
$script = Join-Path $public 'run.ps1'
@'
param($Test)
$own = [Environment]::GetFolderPath('UserProfile')
$env:USERPROFILE = $own
$env:LOCALAPPDATA = Join-Path $own 'AppData\Local'
$env:APPDATA = Join-Path $own 'AppData\Roaming'
$env:TEMP = Join-Path $own 'AppData\Local\Temp'
$env:TMP = $env:TEMP
$env:USERNAME = [Environment]::UserName
& $Test --nocapture --test-threads=1
exit $LASTEXITCODE
'@ | Set-Content -Path $script
$out = Join-Path $env:JOB_RESULTS 'other-user.txt'
$process = Start-Process -FilePath pwsh.exe `
  -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $script, $test.FullName `
  -Credential $credential -LoadUserProfile -WorkingDirectory 'C:\Users\Public' `
  -RedirectStandardOutput $out -RedirectStandardError (Join-Path $env:JOB_RESULTS 'other-user-error.txt') -PassThru
$null = $process.Handle
$deadline = (Get-Date).AddMinutes(25)
$length = -1
$quiet = 0
while (-not $process.HasExited -and (Get-Date) -lt $deadline) {
  Start-Sleep -Seconds 5
  $now = (Get-Item $out -ErrorAction SilentlyContinue).Length
  if ($now -eq $length) { $quiet += 5 } else { $quiet = 0; $length = $now }
  if ($quiet -eq 20) {
    '--- nothing for 20 seconds; the last lines and the processes:'
    Get-Content $out -Tail 3
    Get-CimInstance Win32_Process |
      Where-Object { $_.Name -match '^(preck|windows_lockdown|cmd|conhost|WerFault|csrss)' } |
      ForEach-Object { "$($_.ProcessId) parent $($_.ParentProcessId) $($_.Name) threads $($_.ThreadCount) $($_.CommandLine)" }
    Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "window of $($_.ProcessName): $($_.MainWindowTitle)" }
  }
}
if ($process.HasExited) { "exit code $($process.ExitCode)" } else { taskkill /PID $process.Id /T /F | Out-Null; 'ended after 25 minutes' }
"""

SIGNED_ONLY = r"""
Add-Type -Namespace Preck -Name Calls -MemberDefinition @'
[DllImport("kernel32.dll", SetLastError = true)]
public static extern bool SetProcessMitigationPolicy(int policy, ref uint flags, System.IntPtr length);
[DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern System.IntPtr LoadLibraryW(string name);
'@
$one = Join-Path $env:RUNNER_TEMP 'unsigned-one.dll'
$two = Join-Path $env:RUNNER_TEMP 'unsigned-two.dll'
Add-Type -TypeDefinition 'public class One {}' -OutputAssembly $one
Add-Type -TypeDefinition 'public class Two {}' -OutputAssembly $two
$loaded = [Preck.Calls]::LoadLibraryW($one) -ne [IntPtr]::Zero
"before: an unsigned library is loaded: $loaded"
$flags = [uint32]1
$set = [Preck.Calls]::SetProcessMitigationPolicy(8, [ref]$flags, [IntPtr]4)
"the process turns the policy on for itself: $set (error $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
$loaded = [Preck.Calls]::LoadLibraryW($two) -ne [IntPtr]::Zero
"after: another unsigned library is loaded: $loaded (error $([Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
"""


def powershell(name: str, text: str) -> None:
    script = RESULTS / f"{name}.ps1"
    script.write_text(text, encoding="utf-8")
    code, output = run(name, ["pwsh", "-NoProfile", "-File", str(script)])
    say(f"{name}: exit code {code}\n\n```\n{output[-6000:]}\n```")


def as_another_user() -> None:
    powershell("signed-only", SIGNED_ONLY)
    build = ["cargo", "test", "--locked", "-p", "preck-process", "--test", "windows_lockdown", "--no-run"]
    code, _ = run("build", build)
    say(f"build of the probe: exit code {code}")
    powershell("other-user-run", OTHER_USER)
    output = (RESULTS / "other-user.txt").read_text(encoding="utf-8", errors="replace")
    lines = [
        line
        for line in output.splitlines()
        if line.startswith(("probe-requirement|", "test ", "test result")) or "low,no-win32k|start a program" in line
    ]
    say("```\n" + "\n".join(line[:300] for line in lines[:60]) + "\n```")


def empty_page() -> None:
    for name, command in [
        ("crown", ["cargo", "install", "--path", "support/crown", "--locked"]),
        ("mach-build", ["cmd", "/c", r".\mach build --media-stack dummy --use-crown --locked"]),
    ]:
        if name == "mach-build":
            os.environ["RUSTFLAGS"] = "-D warnings"
        started = time.monotonic()
        code, output = run(name, command, 9000)
        say(f"{name}: exit code {code} after {(time.monotonic() - started) / 60:.0f} minutes")
        if code != 0:
            say("```\n" + output[-4000:] + "\n```")
            raise SystemExit(1)
    say(
        "| An empty page, 30 times | Exit code 0 | Other ends | Runs with the line about a receiver | Runs with `panicked at` |\n| --- | --- | --- | --- | --- |"
    )
    for name, options in [("with `--sandbox`", ["--sandbox"]), ("without", [])]:
        codes, with_line, panicked = [], 0, 0
        for number in range(30):
            command = [
                r"target\debug\servoshell.exe",
                "--headless",
                "--multiprocess",
                *options,
                "--exit",
                "about:blank",
            ]
            code, output = run(f"page-{len(options)}-{number}", command, 90)
            codes.append(code)
            with_line += "receiver it doesn't know about" in output
            panicked += "panicked at" in output
        others = [hex(code & 0xFFFFFFFF) for code in codes if code != 0]
        say(f"| {name} | {codes.count(0)} | {', '.join(others) or 'none'} | {with_line} | {panicked} |")


if PART in BROKEN:
    broken_versions()
elif PART == 3:
    as_another_user()
else:
    empty_page()
