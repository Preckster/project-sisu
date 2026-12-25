#!/usr/bin/env bash
# Probe of #1449, removed before the pull request. Without the mend in the script thread: which page ends its
# content process with a panic, so that the tree has a test that fails without the mend.
set -u
export RUST_BACKTRACE=1
out=${JOB_RESULTS:?}
sed -i '/use_ipc_thread_storage();/d' components/script/event_loop/script_thread.rs
./mach build --features boa --locked > "$out/build.log" 2>&1 || { tail -40 "$out/build.log"; exit 1; }
work=$(mktemp -d)
cp etc/job/probe-1449-leaving.html "$work/c.html"
python3 -m http.server 8649 --bind 127.0.0.1 --directory "$work" > /dev/null 2>&1 &
server=$!
sleep 2
S="$out/summary.md"
echo '```' > "$S"
for name in plain interval timeout listener promise fonts observer worker channel media idb fetching subtle frame; do
    timeout -k 10 90 target/debug/servoshell --headless --exit --multiprocess \
        "http://127.0.0.1:8649/c.html?$name" > "$out/$name.log" 2>&1
    echo "$name status=$? $(grep -a -m1 -E '\(thread .*, at ' "$out/$name.log" | cut -c1-200)" >> "$S"
done
echo '```' >> "$S"
kill "$server"
