#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The tests of the room in a window's scene (#1647), and each rule taken out once.
R=$JOB_RESULTS
mkdir -p "$R"
F=components/paint/embedded_pages.rs
say() { echo "== $*" | tee -a "$R/summary.md"; }
unit() {
    ./mach test-unit -p servo-paint -- embedded_pages >"$R/$1.log" 2>&1
    say "$1: exit $?"
    grep -hE '^ +(FAIL|TIMEOUT|SIG)|^error|tests run' "$R/$1.log" | sort -u | tee -a "$R/summary.md"
}
unit as-is
cp "$F" "$R/kept"
mutant() { # name, sed expression
    sed -i "$2" "$F"
    if cmp -s "$F" "$R/kept"; then say "$1: NOT CHANGED"; return; fi
    unit "$1"
    cp "$R/kept" "$F"
}
mutant newcomer-is-not-checked 's/if !window.has_its_share(page)/if false \&\& !window.has_its_share(page)/'
mutant nobody-gives-way 's/^        window.make_room();$//'
mutant largest-page-not-frame 's/(self.pages\[\*frame\].whole, \*frame)/(self.pages[*frame].work, *frame)/'
mutant order-by-place-only 's/(self.pages\[\*frame\].whole, \*frame)/*frame/'
mutant first-painted-gives-way 's/(self.pages\[\*frame\].whole, \*frame)/(self.pages[*frame].whole, usize::MAX - *frame)/'
mutant equal-parts-only 's/left \/ (page.frames.len() - index)/room.saturating_sub(page.work) \/ page.frames.len()/'
mutant own-list-not-counted 's/let mut left = room.saturating_sub(page.work)/let mut left = room/'
mutant inner-frames-not-counted 's/\.fold(self.pages\[page\].work, usize::saturating_add)/.fold(self.pages[page].work, |work, _| work)/'
mutant whole-window-for-inner 's/room = self.share(pair\[0\], room);/room = self.share(pair[0], MOST_WINDOW_WORK);/'
mutant whole-window-when-giving-way 's/room = self.share(page, room);/room = self.share(page, MOST_WINDOW_WORK).min(room);/'
mutant whole-frame-gives-way 's/if self.pages\[most\].work > room {/if self.pages[most].whole > room {/'
mutant only-embedder-added-up 's/^                above = self.pages\[page\].embedder;/above = None;/'
mutant too-deep-stays 's/(around.with(depth.deepest).is_too_deep() || depth/(depth/'
mutant too-large-stays 's/is_too_deep() || depth.is_too_large_in(around));/is_too_deep());/'
mutant left-out-is-kept 's/^            self.remove(\*page);$//'
rm -f "$R/kept"
say end
