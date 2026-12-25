# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1251: the two "holds no C zlib" steps of release-build.yml, run as they are written
# in the pull request. First against a published program that has the C zlib (v0.4.1, must
# fail), then against a release build of this commit (must pass).
# Part 1: preck-shell. Part 2: servoshell.

$ErrorActionPreference = 'Stop'
$head = '3a771cf84b8b78f489c33ff1387be2e13e1e12ff'
$program = if ($env:JOB_PART -eq '1') { 'preck-shell' } else { 'servoshell' }
$summary = Join-Path $env:JOB_RESULTS 'summary.md'

git fetch --quiet --depth 1 origin $head
if ($LASTEXITCODE -ne 0) { throw 'git fetch failed' }
$lines = git show "${head}:.github/workflows/release-build.yml"
if ($LASTEXITCODE -ne 0) { throw 'git show failed' }

# The `run:` block of the step, without its indentation.
$start = [array]::IndexOf($lines, "      - name: Check that $program.exe holds no C zlib")
if ($start -lt 0) { throw "no step for $program" }
$i = $start + 1
while ($lines[$i] -ne '        run: |') { $i++ }
$body = @()
for ($i++; $i -lt $lines.Count -and $lines[$i].StartsWith('          '); $i++) { $body += $lines[$i].Substring(10) }
$step = Join-Path $env:RUNNER_TEMP 'step.ps1'
Set-Content -Path $step -Value $body
Get-Content $step

function Invoke-Step([string]$Label) {
  $global:LASTEXITCODE = 0
  $said = (& pwsh -NoProfile -File $step 2>&1 | Out-String).Trim()
  $code = $LASTEXITCODE
  Write-Host "$Label`: exit $code`n$said"
  "* $Label`: exit $code`n``````text`n$said`n``````" | Add-Content -Path $summary
  return $code
}

New-Item -ItemType Directory -Force target\release | Out-Null
$exe = "target\release\$program.exe"

# Red: the published 0.4.1, built before zlib-rs.
$zip = Join-Path $env:RUNNER_TEMP 'old.zip'
Invoke-WebRequest -Uri "https://github.com/$env:GITHUB_REPOSITORY/releases/download/v0.4.1/shell-0.4.1-windows-x64.zip" -OutFile $zip -MaximumRetryCount 4 -RetryIntervalSec 15
Expand-Archive $zip -DestinationPath "$env:RUNNER_TEMP\old"
Copy-Item "$env:RUNNER_TEMP\old\preck-shell.exe" $exe
$red = Invoke-Step "red, the program of v0.4.1 as $program.exe"
if ($red -eq 0) { throw 'the step passed a program that holds the C zlib' }
Remove-Item $exe

# Green: a release build of this commit, as release-build.yml makes it.
if ($program -eq 'preck-shell') {
  New-Item -ItemType File -Force target\release\servoshell.exe | Out-Null
  .\mach build --release --media-stack dummy --locked -p preck-shell
} else {
  .\mach build --release --media-stack dummy --locked
}
if ($LASTEXITCODE -ne 0) { throw 'mach build failed' }
"size of $program.exe: $((Get-Item $exe).Length) bytes"
$green = Invoke-Step "green, $program.exe built from this commit"
if ($green -ne 0) { throw 'the step failed a release build with zlib-rs' }
