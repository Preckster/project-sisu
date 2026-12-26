#!/bin/sh
# Copyright (c) Preck.Dev
# Issue #1820: the file and the line of a module that does not parse. Module + import-map WPT: 770 passing before.
set -u
R="$JOB_RESULTS"
run() {
    name="$1"; shift
    "$@" > "$R/$name.log" 2>&1
    echo "$name: exit $?"
    grep -E "^(error|warning)|^ *-->|test result|FAILED|panicked|W1820" "$R/$name.log" | head -40
}
run js cargo test -p preck-js --no-default-features --features boa --test imports
run build ./mach build --features boa
run window-proxy python3 tests/boa/window-proxy/run.py target/debug/servoshell
./mach test-wpt --processes 4 --log-raw "$R/boa.raw.log" html/semantics/scripting-1/the-script-element/module/ import-maps/ > "$R/boa.txt" 2>&1
tail -30 "$R/boa.txt"
gzip -f "$R/boa.raw.log"
# Mutant: the report of a pending error does not look the place up.
sed -i 's/unwrap_or((filename, line, col));/unwrap_or_default();/; s/let (filename, line, col) = crate::boa::modules::parse_place(&mut cx.state().ctx, &value)$/&\n            .filter(|_| false)/' preck/js/src/boa/script/values.rs
sed -i 's/let place = places.get(&object, ctx).ok()?.as_object()?;/let place = places.get(\&object, ctx).ok()?.as_object().filter(|_| false)?;/' preck/js/src/boa/modules.rs
git diff --stat
run mutant cargo test -p preck-js --no-default-features --features boa --test imports
git checkout preck/js
exit 0
