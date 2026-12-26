#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The rehearsal of a release on Windows (issue #1751). Nothing is published, and nothing here is for merging.
# The zip as release-build.yml makes it, with the recorded profile; a profile between the last release and this
# one, both ways; the program from the zip in the window's own checks.
set -uo pipefail
export PYTHONUTF8=1
VERSION=0.6.0
LAST=0.5.1

RESULTS="$(cygpath -m "$JOB_RESULTS")"
TEMP_DIR="$(cygpath -m "$RUNNER_TEMP")"
failed=0
said() {
    echo "RESULT $1: exit code $2, $((SECONDS / 60)) minutes since the start" | tee -a "$RESULTS/summary.md"
    [[ "$2" == 0 ]] || failed=1
}

mkdir -p "$TEMP_DIR/last"
curl -sSfL --retry 4 -o "$TEMP_DIR/last.zip" \
    "https://github.com/preck-dev/project-sisu/releases/download/v$LAST/shell-$LAST-windows-x64.zip" || exit 1
echo "a9e1901a632116c57559cc305e25fdeb6f41cf38716705f9ca95e4b50409944a  $TEMP_DIR/last.zip" | sha256sum -c - || exit 1
python -m zipfile -e "$TEMP_DIR/last.zip" "$TEMP_DIR/last" || exit 1
OLD="$TEMP_DIR/last/preck-shell.exe"
if [[ "${CONTROL:-}" == 1 ]]; then
    python etc/job/profile_between_versions.py "$OLD" "$OLD" "$RESULTS/between"
    exit
fi

python etc/job/release_steps.py "$VERSION" "$RESULTS"
code=$?
said "the zip with a recorded profile" "$code"
if [[ "$code" == 1 ]]; then
    python etc/job/release_steps.py "$VERSION" "$RESULTS" --plain
    said "the zip without a recorded profile" "$?"
fi
NEW="$TEMP_DIR/unzipped/preck-shell.exe"
[[ -f "$NEW" ]] || { echo "there is no program to try"; exit 1; }

python etc/job/profile_between_versions.py "$OLD" "$NEW" "$RESULTS/between" 2>&1 | tee "$RESULTS/between.txt"
said "a profile between the versions" "${PIPESTATUS[0]}"

for option in --check-windows --check-private-look --check-start-pages --check-stop; do
    picture=()
    [[ "$option" == --check-stop ]] || picture=(--screenshot "$RESULTS/picture$option.png")
    timeout 300 "$NEW" "$option" "${picture[@]}" > "$RESULTS/run$option.txt" 2>&1
    said "$option" "$?"
done
timeout 300 "$NEW" --check-downloads --profile "$TEMP_DIR/dl-profile" --downloads-folder "$TEMP_DIR/dl-files" \
    > "$RESULTS/run--check-downloads.txt" 2>&1
said "--check-downloads" "$?"
timeout 900 python etc/ci/check_private_session.py "$NEW" > "$RESULTS/private-session.txt" 2>&1
said "check_private_session.py" "$?"

# How smooth, by turns; figures of a machine with no graphics card, for a look and not for a verdict.
for round in 1 2 3; do
    timeout 200 "$OLD" --check-smooth > "$RESULTS/smooth-last-$round.txt" 2>&1
    timeout 200 "$NEW" --check-smooth > "$RESULTS/smooth-new-$round.txt" 2>&1
done
timeout 200 "$NEW" --check-smooth --card-for-pages > "$RESULTS/smooth-new-card.txt" 2>&1
exit "$failed"
