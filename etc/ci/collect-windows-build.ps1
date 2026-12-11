# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

<#
.SYNOPSIS
  Collects the Windows programs that the checks hand to a person (the download of the Windows
  check, issue #122, and the zip of a release, issue #234), with what their licences require.

.DESCRIPTION
  Run from the root of a checkout, after the programs have been built. It puts into -Stage:
  the programs from target\<TargetDir>, every *.dll beside them, the resources, LICENSE,
  SOURCE.txt and the folder licences. It then fails (throws) if any of the licence files is
  missing, if the index names a text that is missing or empty, if a DLL has no line in
  licences\index.txt, or if the GStreamer version of the build is not the one the index was
  written for. Both workflows call this one script, so that the two downloads keep the same
  rules. The caller writes README.txt itself, because its words differ.

  docs/checks.md ("The Windows download" and "Releases") says what the rules are and why.
#>
param(
  # The folder to fill. It is created if it does not exist.
  [Parameter(Mandatory)][string]$Stage,
  # The folder of target\ that holds the programs: 'debug' or 'release'.
  [Parameter(Mandatory)][ValidateSet('debug', 'release')][string]$TargetDir,
  # The names of the programs to copy from target\<TargetDir>, for example preck-shell.exe.
  [Parameter(Mandatory)][string[]]$Programs,
  # The full commit id that was built.
  [Parameter(Mandatory)][string]$Commit,
  # Where the build was made, in words, for SOURCE.txt: "run 1 of the Windows build and test check".
  [Parameter(Mandatory)][string]$Origin
)

$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Stage | Out-Null

# `.\mach build` has put the DLLs that the programs load (ANGLE, GStreamer and the Visual C++
# runtime) next to them. The resources are laid out as `.\mach package` lays them out: the
# repository's `resources`, and the engine's own as `named_resources`.
foreach ($program in $Programs) {
  Copy-Item "target\$TargetDir\$program" -Destination $Stage
}
Copy-Item "target\$TargetDir\*.dll" -Destination $Stage
Copy-Item resources -Destination "$Stage\resources" -Recurse
Copy-Item components\default-resources\resources -Destination "$Stage\resources\named_resources" -Recurse

# What the licences of the programs and of the libraries require of a download: the licence of
# the programs, where their source is, and the licence text of every DLL. The texts are in
# docs/third-party-licences/windows-build, with an index that says which DLLs each text covers;
# the Visual C++ terms come from the runner.
$gstVersion = [regex]::Match((Get-Content python\servo\platform\windows.py -Raw), 'gstreamer-1\.0-msvc-x86_64-([0-9.]+)\.msi').Groups[1].Value
if (-not $gstVersion) { throw 'The GStreamer version could not be read from python\servo\platform\windows.py' }
$licenceDir = Join-Path $Stage 'licences'
New-Item -ItemType Directory -Force $licenceDir | Out-Null
Copy-Item LICENSE -Destination "$Stage\LICENSE"
Copy-Item docs\third-party-licences\windows-build\*.txt -Destination $licenceDir
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
Copy-Item "$vs\Licenses\1033\Redist.txt" -Destination "$licenceDir\Microsoft-VC-Redist.txt"

# The address of the repository is the one the run belongs to, so that no name is written here.
$repo = "$env:GITHUB_SERVER_URL/$env:GITHUB_REPOSITORY"
@"
Source of this build

These programs were built from commit $Commit
of $repo ($Origin).

Repository:  $repo
Commit:      $Commit
Source:      $repo/tree/$Commit
As a zip:    $repo/archive/$Commit.zip

The programs are under the Mozilla Public Licence 2.0 (the file LICENSE). The libraries
next to them have their own licences: see licences\index.txt, which names each library's
licence text and where its source is.

GStreamer $gstVersion (the DLLs whose names start with gst, and the libraries that they
need) is under the GNU Lesser General Public Licence (licences\GStreamer-COPYING.txt). It
is the Windows (MSVC) build of GStreamer $gstVersion, as the Servo project keeps it at
https://github.com/servo/servo-build-deps/releases/tag/msvc-deps. Its source is at
https://gstreamer.freedesktop.org/src/ (gstreamer, gst-plugins-base, gst-plugins-good,
gst-plugins-bad and gst-libav, each in version $gstVersion), and the scripts that build
it and the versions of the libraries in it are at
https://gitlab.freedesktop.org/gstreamer/cerbero/-/tree/$gstVersion/recipes
Each of these libraries is a separate DLL: you may replace it with your own build.
"@ | Set-Content -Encoding utf8 "$Stage\SOURCE.txt"

# The download fails here if any of this is missing, so that a later change to the libraries
# (a new GStreamer, a new plug-in) cannot leave one without its licence.
$problems = @()
foreach ($name in 'LICENSE', 'SOURCE.txt', 'licences\index.txt') {
  if (-not (Test-Path "$Stage\$name")) { $problems += "$name is not in the download" }
}
if ((Get-Item "$Stage\LICENSE").Length -lt 10000) { $problems += 'LICENSE is too short to be the Mozilla Public Licence 2.0' }
$index = Get-Content "$licenceDir\index.txt" | Where-Object { $_.Trim() -and -not $_.StartsWith('#') }
$indexVersion = ($index | Where-Object { $_ -match '^gstreamer-version:' }) -replace '^gstreamer-version:\s*', ''
if ($indexVersion -ne $gstVersion) {
  $problems += "licences\index.txt is for GStreamer '$indexVersion', but the build uses '$gstVersion': read the licences of the new version again and update the index"
}
$rows = foreach ($line in ($index | Where-Object { $_ -notmatch '^gstreamer-version:' })) {
  $columns = $line -split ' \| '
  if ($columns.Count -ne 4) { $problems += "licences\index.txt has a line that is not 'DLLs | licence files | what | source': $line"; continue }
  [pscustomobject]@{ Patterns = $columns[0] -split ',\s*'; Files = $columns[1] -split ',\s*' }
}
foreach ($file in ($rows.Files | Sort-Object -Unique)) {
  $path = Join-Path $licenceDir $file
  if (-not (Test-Path $path) -or (Get-Item $path).Length -eq 0) { $problems += "licences\index.txt names $file, which is missing or empty" }
}
foreach ($dll in Get-ChildItem $Stage -Filter *.dll) {
  $covered = $rows | Where-Object { $name = $dll.Name; $_.Patterns | Where-Object { $name -like $_ } }
  if (-not $covered) { $problems += "$($dll.Name) has no line in licences\index.txt" }
}
if ($problems.Count -gt 0) { throw ("Licence files are missing from the download:`n" + ($problems -join "`n")) }
"Licence check passed: {0} DLLs, each covered by a line of licences\index.txt; GStreamer {1}" -f (Get-ChildItem $Stage -Filter *.dll).Count, $gstVersion

Get-ChildItem $Stage -Recurse -File |
  Sort-Object Length -Descending |
  Select-Object -First 15 FullName, @{ n = 'MiB'; e = { [math]::Round($_.Length / 1MB, 1) } } |
  Format-Table -AutoSize
$files = Get-ChildItem $Stage -Recurse -File
"{0} files, {1} MiB before compression" -f $files.Count, [math]::Round(($files | Measure-Object Length -Sum).Sum / 1MB, 1)
