# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

<#
.SYNOPSIS
  Loads the media probe page (docs/media-probe/media-probe.html) in an engine and fails when what
  the page prints is not what docs/media-probe/media-probe.expected.txt says.

.DESCRIPTION
  Issue #269 (and #191, section 4.1 of docs/licences-native.md). The published builds are made
  without GStreamer, so the engine has the dummy media back end: `canPlayType` answers "" for every
  type, and the five interfaces that the page asks about are as they were with GStreamer (MediaSource,
  MediaKeySystemAccess, VideoDecoder and RTCPeerConnection are not defined; AudioContext is). The
  page prints one line for each, and the expected file holds those lines. A build that has
  GStreamer answers "probably" or "maybe" for most types, and fails here.

  Run from the root of a checkout, after `preck-headless` has been built. Without -Servoshell, the
  headless program uses the servoshell beside it (target\debug). With it, the engine of that file is
  used: the Windows download passes the servoshell.exe of the collected copy, and runs with a PATH
  that holds only Windows' own folders, so a DLL that is missing fails here.
#>
param(
  # The headless program.
  [Parameter(Mandatory)][string]$Headless,
  # The servoshell.exe whose engine loads the page. Optional.
  [string]$Servoshell
)

$ErrorActionPreference = 'Stop'
$page = 'docs\media-probe\media-probe.html'
$expectedFile = 'docs\media-probe\media-probe.expected.txt'
$text = Join-Path $env:RUNNER_TEMP 'media-probe.txt'
$picture = Join-Path $env:RUNNER_TEMP 'media-probe.png'
Remove-Item $text, $picture -ErrorAction SilentlyContinue

$arguments = @('load', $page, '--text', $text, '--screenshot', $picture)
if ($Servoshell) { $arguments += @('--servoshell', $Servoshell) }
& $Headless @arguments
if ($LASTEXITCODE -ne 0) { throw "preck-headless load of the media probe failed with exit code $LASTEXITCODE" }

# Lines that start with # are the expected file's own comments.
$expected = @(Get-Content $expectedFile | Where-Object { $_.Trim() -and -not $_.StartsWith('#') } | ForEach-Object { $_.Trim() })
$got = @(Get-Content $text | Where-Object { $_.Trim() } | ForEach-Object { $_.Trim() })
"The media probe printed {0} lines; {1} are expected." -f $got.Count, $expected.Count
$got | ForEach-Object { "  $_" }

$differences = @(Compare-Object -ReferenceObject $expected -DifferenceObject $got)
if ($differences.Count -gt 0) {
  $differences | ForEach-Object {
    $which = if ($_.SideIndicator -eq '<=') { 'expected, not printed' } else { 'printed, not expected' }
    "  $which`: $($_.InputObject)"
  }
  throw 'The media probe does not print what docs/media-probe/media-probe.expected.txt says: this engine is not the build without GStreamer (--media-stack dummy), or the media back end has changed.'
}
'The engine answers as a build without GStreamer does: canPlayType gives "" for every type, and the five interfaces are as before.'
