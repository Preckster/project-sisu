# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Times a worker's panic in the engine tests, with the full panic report and with the message only.
$ErrorActionPreference = 'Continue'
.\mach bootstrap-gstreamer
if ($LASTEXITCODE -ne 0) { throw 'bootstrap-gstreamer failed' }
$env:RUSTFLAGS = '-D warnings'
$summary = "$env:JOB_RESULTS\summary.md"
foreach ($hook in 'full', 'message') {
    foreach ($run in @(@('alone', 'binary(worker_shutdown) & test(panicked)', '1'), @('loaded-1', 'binary(worker_shutdown)', '8'), @('loaded-2', 'binary(worker_shutdown)', '8'))) {
        $name, $filter, $threads = $run
        $env:PROBE_HOOK = $hook
        $log = "$env:JOB_RESULTS\$hook-$name.log"
        .\mach test-unit -p servo -- -E $filter -j $threads --retries 0 --success-output immediate *> $log
        Add-Content $summary "## $hook, $name (exit $LASTEXITCODE)"
        Add-Content $summary '```'
        Select-String -Path $log -Pattern 'PROBE|FAIL \[|PASS \[.*panicked|Summary \[|^error' | ForEach-Object { $_.Line } | Add-Content $summary
        Add-Content $summary '```'
    }
}
Get-Content $summary
