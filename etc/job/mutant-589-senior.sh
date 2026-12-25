#!/bin/sh
# Copyright (c) Preck.Dev
# The Senior's item: the tests of the proxy, then the old `accept` as a mutant.
net() { ./mach test-unit -p servo-net 2>&1; }
show() {
    grep -E "^(error|warning)|^ *-->|FAIL|panicked|assert|left:|right:|Summary|test result" | head -40
}
echo "== net"
net >"$OUT/net.log"
echo "exit $?"
show <"$OUT/net.log"
sed -i 's/login\.answer\.is_some() &&$/true \&\&/' components/net/proxy_login.rs
git diff --stat
echo "== MUTANT counts-without-answer (test_a_407_after_a_request_served_without_a_password_asks must fail)"
net >"$OUT/mutant.log"
echo "exit $?"
show <"$OUT/mutant.log"
git checkout components/net/proxy_login.rs
