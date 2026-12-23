# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Starts preck-shell many times, to find a hang at its start or its end (issue #701). It is run
# by the workflow "Windows start loop", which is started by hand.
#
# Each run is one of the runs of the automated checks in which a hang was seen. A run that has not
# ended after Patience seconds is a hang: the stacks of all its threads are kept (hang_stacks.ps1),
# the last step it printed is noted, and it is ended.

param(
    [int]$Runs = 200,
    [int]$AtOnce = 8,
    [int]$Patience = 90,
    # No new run is started after this many minutes, so that the job ends within its hour.
    [int]$Minutes = 30,
    [string]$Program = 'target\debug\preck-shell.exe',
    [string]$Folder = "$env:RUNNER_TEMP\start-loop"
)

$ErrorActionPreference = 'Stop'
$program = (Resolve-Path $Program).Path
New-Item -ItemType Directory -Force $Folder | Out-Null
$deadline = (Get-Date).AddMinutes($Minutes)

function Start-Run([string]$Group, [int]$Number) {
    $picture = Join-Path $Folder "$Group-$Number.png"
    $arguments = switch ($Number % 4) {
        0 { @('--check', '--screenshot', $picture) }
        1 { @('http://127.0.0.1:25/', '--screenshot', $picture) }
        2 { @('ftp://files.example/a.zip', '--screenshot', $picture) }
        3 { @('about:report', '--screenshot', $picture) }
    }
    $info = [System.Diagnostics.ProcessStartInfo]::new($program)
    foreach ($argument in $arguments) { $info.ArgumentList.Add($argument) }
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $process = [System.Diagnostics.Process]::Start($info)
    [pscustomobject]@{
        Name    = "$Group run $Number ($($arguments[0]))"
        Process = $process
        Started = Get-Date
        Output  = $process.StandardOutput.ReadToEndAsync()
        Errors  = $process.StandardError.ReadToEndAsync()
    }
}

$results = [System.Collections.Generic.List[object]]::new()

function Complete-Run($Run) {
    $left = [Math]::Max(0, $Patience - ((Get-Date) - $Run.Started).TotalSeconds)
    $hung = -not $Run.Process.WaitForExit([int]($left * 1000))
    if ($hung) {
        Write-Host "::group::HANG: $($Run.Name)"
        & "$PSScriptRoot\hang_stacks.ps1" -ProcessId $Run.Process.Id -Folder $Folder
        Get-Content (Join-Path $Folder "stacks-$($Run.Process.Id).txt") | Write-Host
        $Run.Process.Kill($true)
        $Run.Process.WaitForExit()
    }
    $output = $Run.Output.Result
    $errors = $Run.Errors.Result
    $steps = [regex]::Matches($output, 'preck-shell: step: ([^\r\n]*)')
    $last = if ($steps.Count) { $steps[$steps.Count - 1].Groups[1].Value } else { '(none)' }
    $code = $Run.Process.ExitCode
    if ($hung) {
        Write-Host "last step: $last"
        Write-Host $output
        Write-Host $errors
        Write-Host '::endgroup::'
    } elseif ($code -ne 0 -or $steps.Count -eq 0) {
        Write-Host "::group::Not a hang, but not as expected: $($Run.Name), exit code $code"
        Write-Host $output
        Write-Host $errors
        Write-Host '::endgroup::'
    }
    $results.Add([pscustomobject]@{
            Name = $Run.Name; Hung = $hung; Code = $code; Last = $last; NoStep = $steps.Count -eq 0
            Seconds = ((Get-Date) - $Run.Started).TotalSeconds
        })
}

foreach ($group in @(@{ Name = 'one-at-a-time'; AtOnce = 1 }, @{ Name = 'at-once'; AtOnce = $AtOnce })) {
    for ($first = 0; $first -lt $Runs -and (Get-Date) -lt $deadline; $first += $group.AtOnce) {
        $batch = @($first..([Math]::Min($first + $group.AtOnce, $Runs) - 1) |
                ForEach-Object { Start-Run $group.Name $_ })
        foreach ($run in $batch) { Complete-Run $run }
    }
    $done = @($results | Where-Object { $_.Name.StartsWith($group.Name) })
    $hangs = @($done | Where-Object Hung)
    $failed = @($done | Where-Object { -not $_.Hung -and $_.Code -ne 0 })
    $slowest = ($done | Measure-Object Seconds -Maximum).Maximum
    $line = "$($group.Name) ($($group.AtOnce) together): $($done.Count) of $Runs runs, $($hangs.Count) hangs, " +
    "$($failed.Count) other failures, slowest $([int]$slowest) s"
    Write-Host $line
    Add-Content $env:GITHUB_STEP_SUMMARY $line
    foreach ($hang in $hangs) {
        Add-Content $env:GITHUB_STEP_SUMMARY "- hang: $($hang.Name), last step: $($hang.Last)"
    }
}

$bad = @($results | Where-Object { $_.Hung -or $_.NoStep })
if ($bad.Count -or $results.Count -lt 2 * $Runs) {
    throw "$($bad.Count) runs hung or named no step; $($results.Count) of $(2 * $Runs) runs were made"
}
