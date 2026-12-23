# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Keeps the call stacks of all threads of a preck-shell that hangs, as text, on a Windows runner
# (issue #701, docs/checks.md). Nothing of this is part of the program: the Windows debugger,
# cdb, reads the process from outside and leaves it as it was (`-pv`). No memory image is made.
#
#   hang_stacks.ps1 -ProcessId 123 -Folder out          the stacks of one process, now
#   hang_stacks.ps1 -Watch -Folder out [-After 150]     those of each preck-shell that has run for
#                                                       After seconds, once each, until the job ends
#
# The program ends itself after 180 seconds where it has a time limit (preck/shell/src/limit.rs),
# so After must be less than that.

param(
    [int]$ProcessId = 0,
    [switch]$Watch,
    [int]$After = 150,
    [Parameter(Mandatory)][string]$Folder
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Folder | Out-Null

function Save-Stacks([int]$Id, [string]$Suffix) {
    $file = Join-Path $Folder "stacks-$Id$Suffix.txt"
    $debugger = "${env:ProgramFiles(x86)}\Windows Kits\10\Debuggers\x64\cdb.exe"
    # Which other runs of the programs are alive at this moment.
    Get-Process preck-shell, preck-headless, servoshell -ErrorAction SilentlyContinue |
        Format-Table Id, ProcessName, StartTime, CPU -AutoSize | Out-String | Set-Content $file
    if (-not (Test-Path $debugger)) {
        Add-Content $file "no stacks: $debugger is not on this machine"
        return
    }
    # The program's own symbols are beside it; those of Windows come from Microsoft's server.
    $program = Split-Path (Get-Process -Id $Id).Path
    $symbols = "$program;srv*$(Join-Path $Folder 'symbols')*https://msdl.microsoft.com/download/symbols"
    & $debugger -pv -p $Id -y $symbols -c '~*kn 100; qd' 2>&1 | Add-Content $file
}

if (-not $Watch) {
    Save-Stacks $ProcessId
    return
}

$seen = @{}
Set-Content (Join-Path $Folder 'watching.log') "watching for a preck-shell that runs for more than $After s"
while ($true) {
    foreach ($process in @(Get-Process preck-shell -ErrorAction SilentlyContinue)) {
        try {
            $key = "$($process.Id) $($process.StartTime.Ticks)"
            if (-not $seen[$key] -and ((Get-Date) - $process.StartTime).TotalSeconds -ge $After) {
                $seen[$key] = $true
                # A name of its own: a direct call for the same process may still be writing.
                Save-Stacks $process.Id -Suffix '-watch'
            }
        } catch {
            # It ended while it was looked at.
            Add-Content (Join-Path $Folder 'watching.log') "$_"
        }
    }
    Start-Sleep -Seconds 2
}
