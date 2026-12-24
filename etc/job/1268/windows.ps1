# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1268: 20 visits of target site 22 in each mode on Windows, with the stacks of all threads
# of the visits that hang.

$ErrorActionPreference = 'Stop'
$results = $env:JOB_RESULTS
New-Item -ItemType Directory -Force $results | Out-Null

# Function names and lines in the stacks.
$env:CARGO_PROFILE_RELEASE_DEBUG = 'line-tables-only'
$env:CARGO_PROFILE_RELEASE_LTO = 'false'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
.\mach build --release --media-stack dummy --locked
if ($LASTEXITCODE -ne 0) { throw 'mach build failed' }

$env:PRECK_SERVOSHELL = Join-Path $PWD 'target\release\servoshell.exe'
python etc/job/1268/windows_hang.py "$results\site" 22 20 | Tee-Object "$results\site.txt"
if ($LASTEXITCODE -ne 0) { throw 'the visits failed' }
Get-Content "$results\site.txt" | Select-String '^hang:' | ForEach-Object Line | Set-Content "$results\summary.md"
# The symbols that cdb fetched are large and not a result.
Get-ChildItem $results -Recurse -Directory -Filter symbols | Remove-Item -Recurse -Force
