<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# 0005: The content blocker's matching library: Brave's `adblock`, behind `preck-blocker`

- **Status:** proposed; it becomes the decision when its pull request is merged
- **Date:** 11 December 2026
- **Issue:** [#248](https://github.com/Preckster/project-sisu/issues/248)
- **Builds on:** [the specification of the blocker's lists](../design/blocker-lists.md) (#222), sections 5 to 7 and 9, rules BK, BF, BC and BQ; [the specification of own requests](../design/own-requests.md), section 3.5
- **Used by:** the site button, the updater (#221), the makers' job (BJ in the specification), the page of licences and notices (#179)
- **A new dependency:** this record adds six packages to `Cargo.lock`. The roadmap asks for a second review of a new dependency, and the pull request that carries this record is handed to the reviewer for exactly that. [Section 4](#4-what-the-second-review-is-asked-to-look-at) lists what to look at.

The roadmap names a library for the blocker, Brave's `adblock`, and the specification of the lists assumed it without choosing it. This record chooses, says what it was compared with, and gives the time it takes to build the rules from about 6 MB of lists, which the specification said was not measured (BF6, BQ1).

## The decision in brief

| Question | Answer |
| --- | --- |
| Which library? | **`adblock` 0.13.7**, Brave's `adblock-rust`, from crates.io, with `default-features = false` and the features `embedded-domain-resolver` and `full-regex-handling`. `single-thread` is off, so that rules built on one thread can be used on another. |
| Why not a matcher of our own? | It is not the time: a small matcher of our own builds the same lists in 44 ms and the library in 76 ms. It is that the lists are written for the library's syntax and change daily. A matcher for the first version's kinds of rule read 96.1 % of the rules the library reads, has no `$badfilter`, and would have to be kept right, option by option, for as long as the lists gain new ones. Not applying a rule is a silent failure of the blocker (BK2 says a rule is skipped, never guessed at). 32 ms at a start buys none of that. |
| Where does it sit? | In the crate `preck-blocker` (`preck/blocker/`), in one file, `src/rules.rs`. No other file of the crate, and nothing outside it, names the library. To swap the library, replace that file and the `adblock` line of the crate's `Cargo.toml`. |
| What does the crate add? | The reading of conditions (BK4), which the library does not do (a test in `rules.rs` fails the day it does); the words for what a request is for (the site button's rule SE1, BQ11); a call's server asked about by its host (BQ9); the lists file and its checks (BF, BC); the waiting at a start (BQ1); the policy for which stops are counted (BQ3, BQ6, BQ10); and the hook into the engine's request path. |
| What does it cost? | Six new packages (`adblock`, `addr`, `psl`, `psl-types`, `flatbuffers`, `seahash`), about 128,000 lines of Rust, 107,000 of them the public suffix list as code. `cargo deny` passes with no change to `deny.toml`. |
| How long does it take to build the rules from 6 MB of lists? | **76 ms** in a release build (median of 7 runs, 8-core AMD Ryzen 7 5800X), for 6.69 MB of made-up lists of the shape of the six real ones, including 8 ms for our own reading of conditions. **1.05 s** in a debug build. Memory grows by about 35 MB. See [section 3](#3-what-was-measured-and-how-far-to-trust-it). |
| Does the first version need a compiled copy of the lists (BF6)? | **No.** The library's own compiled form loads in 2 ms against 76 ms to build, and is 6.85 MB. A start that waits 76 ms for its rules does not need it. None is written, and none is in the package. If a later list or a slower computer changes that, a copy made on the person's computer is allowed (BF6) and the library supports it. |

## 1. What the blocker needs of a library

From [section 5 of the specification](../design/blocker-lists.md#5-what-the-blocker-uses-of-a-list), the first version needs:

1. **Rules that stop a request and rules that let one go** (BK1), each limited by the kind of request, by whether the page is of another site, and by the page's own site (`$script`, `$third-party`, `$domain=`).
2. **Rules that correct other rules**: `$badfilter` and `$important`.
3. **A rule it cannot read is skipped**, and the list stays usable (BK2).
4. **A rule that hides, runs a script, changes an address or adds a policy is not used** (BK3), and a rule that stops and names a copy stops with no copy given.
5. **An answer per request in microseconds**, since every request of every page is asked about before it is sent (BQ1), and rules built from 6 MB in a fraction of a second, since a request that comes in during a start waits for them.
6. **The syntax of the six lists**: EasyList's and uBlock Origin's. That is the large part: `||host^`, `|` anchors, `*`, regular expressions, about thirty options and the uBlock Origin extensions.
7. **A licence the project can take** (`cargo deny` must pass), few new dependencies, and nothing that fetches or runs anything (BK5).

## 2. The candidates

| | A. `adblock` 0.13.7 | B. A matcher of our own for BK1 and BK3 | C. Other crates |
| --- | --- | --- | --- |
| What it is | Brave's library, the one the roadmap names and Brave's browser uses. | About 250 lines in `preck/blocker/examples/measure.rs`, written for this record: rules that stop and let go with `\|\|`, `\|`, `*` and `^`; the options of a kind of request, `third-party`, `domain=`, `important`; an index by host and by token. No regular expressions, no `badfilter`. It is kept in the example so that the measurement can be repeated, not to be used. | Searched for on crates.io on 11 December 2026 (`adblock`, `adblock filter`, `easylist`, `abp filter`, `content blocker`). |
| Rule kinds | All of items 1 to 4 and 6 of section 1; a rule it cannot read is ignored.[1] | Items 1 and 3 in part. It read 120,633 of the 125,480 rules that the library reads in the same made-up lists (96.1 %): the rest are regular expressions. No `badfilter`. | `utilvo-shield-filters` 1.0.0: 12 downloads, no history. `adblock-ast` 0.0.1-beta.1: 2 downloads, a syntax tree and no matcher. `spider_network_blocker`: a crawler's own URL patterns, not these lists. `adblock-rust-server` and `adblock-list-compiler`: a wrapper round the library, and a tool that joins lists; both last released in 2021 and 2023. None is a candidate. No fork of `adblock-rust` is on crates.io; none was looked for elsewhere, and nothing was opened on the library's repository. |
| Licence | MPL-2.0, the licence of this project's own files, and on `deny.toml`'s allow list. The five other packages: MIT, Apache-2.0 or both. | Ours. | |
| New packages | Six: `adblock`, `addr`, `psl`, `psl-types`, `flatbuffers`, `seahash`. Its other dependencies are in the tree already. | None. | |
| `cargo deny --locked --all-features check` | `advisories ok, bans ok, licenses ok, sources ok`, with no change to `deny.toml`. | Nothing to check. | |
| Maintenance | Released 10 December 2026; nine releases since 12 June 2026; 1,587,388 downloads, 410,688 of them in the last 90 days; four owners. Brave's browser depends on it. | Ours to keep, against lists that change daily and gain new kinds of rule. | |
| `unsafe` | Hand-written in `adblock`: one `unsafe impl Send` and two `unsafe` blocks (a slice made from a verified FlatBuffers vector; `root_as_engine_unchecked`, after the buffer was verified); 73 more in the one file that the FlatBuffers compiler generates. | None. | |
| Size | 15,427 lines of Rust in `adblock`; 106,924 in `psl`; 3,224 in `flatbuffers`; 1,188 in `seahash`; 1,063 in `addr`; 426 in `psl-types`. | About 250 lines. | |
| Build time of the rules, 6.69 MB made up | 76 ms (release), 1.05 s (debug) | 44 ms (release), 457 ms (debug) | |
| One answer | 2.9 µs (200,000 questions, half of them for hosts a rule names) | 12 µs (the same questions; the index is simple) | |

## 3. What was measured, and how far to trust it

`cargo run --release -p preck-blocker --example measure` (`preck/blocker/examples/measure.rs`), in the team's build container, on 11 December 2026.

**No real list was used.** No real list may be fetched or shipped until the legal counsel's questions are answered (BL5). The example makes six lists from the counts in `docs/design/blocker-lists/model/measured.json`: for each of the six lists of the first file, the same number of lines and the same number of rules that stop, that let go, that name a copy, and of each kind that is not used, with the same share of lines of conditions. The names are random letters. The shapes of the rules (host rules, path rules, generic fragments, anchors, regular expressions, options) are the common shapes of the real lists, but their mix is a guess. The result is **6.69 MB and 170,214 lines, against 6.03 MB and 172,835 lines** for the real six: 11 % more bytes, 1.5 % fewer lines. The time depends mostly on the number and shapes of rules, so the figures are the right size, not the exact ones. **They have to be taken again on the real lists when BL5 allows**, with the same example.

| | Release build | Debug build |
| --- | --- | --- |
| Rules built by `preck-blocker` (our reading of conditions, then the library, network rules only) | 76.4 ms (runs of 76.4 and 76.5; median of 7 each) | 1,053 ms |
| of which our reading of conditions (BK4) | 7.7 ms | 49.5 ms |
| The library with every kind of rule kept (not what we do) | 90 to 95 ms | 1,239 ms |
| The matcher of our own | 44.0 ms | 457 ms |
| The library's compiled form: size; written; loaded | 6.85 MB; 0.9 ms; 2.0 ms | 4.9 ms; 20.7 ms |
| Resident memory before and after building | 15.2 MB, 49.9 MB | 17.5 MB, 53.1 MB |
| Asking: one question | 2.9 µs; the library alone 1.65 µs for one address | not measured |

What follows from it:

- **BQ1.** A request that comes in while the lists are read waits about 76 ms in a release build. In a debug build, which is what `target/debug/preck-shell` is, it waits about a second. Both are short enough for a wait that happens once, at a start.
- **BF6.** No compiled copy is needed in the first version. The saving would be 74 ms a start.
- **The cost of a question.** 2.9 µs with our words and our reading of the page in front of the library, against 1.65 µs for the library alone. A page that causes 200 requests spends about 0.6 ms in the blocker.
- **The two matchers stopped the same number** of the 200,000 questions (43,697), on these rules. That is a check of the example, not a proof that the small matcher is right: the made-up rules are simple.

## 4. What the second review is asked to look at

The roadmap gives a new dependency a second review. These are the points, with what this record found:

1. **Licences.** `adblock`: MPL-2.0. `addr`, `psl`, `psl-types`: MIT or Apache-2.0. `flatbuffers`: Apache-2.0. `seahash`: MIT. `cargo deny --locked --all-features check` passes (run on the branch; the command and result are in the pull request). The `Dependencies` check runs it again.
2. **Packages.** `git diff origin/dev -- Cargo.lock` adds exactly six packages and one line in `preck-blocker`'s entry of the lock. `thiserror` 1.0.69, `itertools` 0.14.0, `base64` 0.23.1, `bitflags` 2.13.2 and `rustc-hash` 2.1.3 are versions that were in the tree or that the skip list of `deny.toml` already allows.
3. **`unsafe`.** As in section 2. The `unsafe` in `adblock` is all in the reading of its own FlatBuffers form, which the library verifies before it reads. `flatbuffers` is the crate that most names `unsafe` (69 lines of 3,224): it is the crate that the form is written with. `seahash` has four `unsafe` blocks (pointer reads, in `src/helper.rs`, `buffer.rs` and `stream.rs`), the hash that `adblock` uses for its tables. The loading of a compiled copy (`Engine::deserialize`) is the way untrusted bytes would reach it; **no code of this crate calls it** (the measurement example does, on its own bytes), and the library says of that form that a local rewrite of the stored file is outside its threat model.[2]
4. **No network, no files, no processes.** The search of `adblock`'s source for `std::net`, `TcpStream`, `UdpSocket`, `std::process` and `Command::new` finds nothing; `std::fs` is used only in `resources/resource_assembler.rs`, which the feature `resource-assembler` switches on and this crate does not. `flatbuffers` has a `build.rs`, which only asks the compiler's version (`rustc_version`, in the lock already). None of the six is a procedural macro. Our own test `no_source_of_this_crate_reaches_for_the_network` reads this crate's sources for the same words.
5. **Maintenance.** `adblock` is alive: nine releases in six months, one the day before this record. `addr` (August 2022), `psl-types` (August 2022) and `seahash` (January 2021) have not been released since, which for crates this small and this finished is not a sign of neglect (23 to 187 million downloads each), but is a fact. `psl` is released with each update of the public suffix list (9 December 2026).
6. **Two public suffix lists.** `psl` carries a copy of the public suffix list as code (107,000 lines), and the engine has its own (`servo::is_reg_domain`). They are separate answers to the same question ("is this page of the same site as that request?"), and can differ by a day. The library has a way to use another resolver (`adblock::url_parser::set_domain_resolver`, when `embedded-domain-resolver` is off). Using the engine's would remove `addr`, `psl` and `psl-types` and make the blocker's and the engine's idea of a third party the same. It was not done here because the crate then could not be built and tested without the engine, and the lists' `$third-party` would need a test against it. It is the first thing to do about this dependency; the reviewer was asked whether it should come before the merge, and answered that it can be a follow-up.
7. **What is not changed.** No file of Servo's `components/` is touched. The workspace gains one dependency line (`adblock`) and one member's line (`preck-blocker`, by the `preck/*` glob).

## 5. What `preck-blocker` does round the library

- **Conditions (BK4).** `src/conditions.rs` works out `!#if`, `!#else` and `!#endif` before the library sees a list, and does not follow `!#include` (BK5). The table of names that hold is empty, as in the model: none of the names the six lists use describes this browser. The test `the_library_takes_the_lines_of_conditions_for_comments` in `src/rules.rs` shows, by giving the library the text as it is, that it uses the rules on both sides of a condition, and fails if a version of the library learns to read them.
- **Kinds of rule (BK3).** The library is asked for network rules only (`RuleTypes::NetworkOnly`), so hiding rules and scripts are not kept. A rule with `$redirect` stops and no copy is given (no resources are loaded); `$redirect-rule`, `$removeparam` and `$csp` do not stop a request. The tests of section 5.3 of the specification pass as written, 19 questions and the call's server.
- **Kinds of request.** `RequestKind` has the words of the site button's rule SE1 and the two of BQ11. A report is asked about to the library as a beacon (`ping`): its `csp_report` type is kept for rules with the option `csp`, and a rule that names a host does not match it (found by the test of row 7 of section 9.4).
- **The page.** The page of a request is its referrer, and the tab's address (`WebView::url`) when the referrer is empty. The engine applies the referrer policy before it tells the window about a request, so under `no-referrer` (which a tracker can ask for itself, on an image or a `fetch`) and, for another site, under `same-origin` and `strict-origin`, the referrer is empty; asking about the request as its own site's would turn off every `$third-party` and `$domain=` rule. The request's own address is used only when neither is known, which no request of a tab's page reaches. One edge remains: `WebView::url` is the address of the last document that the tab committed, so while the tab moves to a new document and the engine reads ahead in its text (the requests marked `is_reading_ahead`), a request with an empty referrer is asked about with the previous document's address as its page. Such a request is asked about again, with the right page, when the page itself makes it, and a stop of a read-ahead is not counted; but a read-ahead that was let go because its host is the previous page's own site has been sent. The engine does not say which document a request belongs to (a field for it, like those of #249, is the fix). The page test loads the page a second time with `<meta name="referrer" content="no-referrer">`. The hook remembers the last 512 questions, for that test.
- **The lists file.** One parser (`file::parse_layout`) reads the form: the line that names it, the table of contents, the notices (#252, as pull request #256 words section 6 of the specification, which was not yet merged when this was written) and the lists. A change to the form is a change to that one function. Checks BC1 to BC8, in order, with the five new worked files of section 7.2 (rows 25 to 29). The browser does not read into the notices: it hands them, as text, to the page of licences and notices (`ListsFile::notices`, `State::Ready`). The file is read from a path; nothing is built into the program and no compiled copy is kept in the package. `Source::from_file` names a file by what it holds, for a file given by hand (`preck-shell --lists FILE`).
- **The start and the updates.** `Blocker::start` reads in a thread of its own; questions wait until it ends (BQ1) and are let go if it cannot start (SE6). `Blocker::offer` builds new rules beside the old and swaps them (BC11), keeps the lists it had when a file fails (BC10), and remembers the SHA-256 of a file that arrived as named and failed a later check, so `worth_fetching` says no a second time.
- **The hook.** `src/hook.rs` (feature `engine`), used by `preck-shell`'s `--lists FILE`, puts every request that the engine hands the window to the blocker, with what #249 added (`is_reading_ahead`, `is_background_refresh`, `redirect_url`, `keeps_connection_open`, `is_already_refused`). `preck/shell/tests/blocker_page.rs` loads a page with a tracker, an icon and a redirect.

## 6. What it does not do

- **It ships no list.** No lists file is in the repository or the package (BL5). The tests use the model's made-up lists. A real file waits for the legal counsel's answers and for the notices part (#252).
- **It fetches nothing.** There is no host. The updater (#221) will call `Blocker::worth_fetching` and `Blocker::offer`.
- **BT2** (the real lists) cannot be run until there are some. BT6 and BT7 belong to the makers' job and the release checks.
- **It does not say that it is not working.** The site button's rule SE6 is not built; `preck-shell` writes the reason on the standard error.
- **Still not told by the engine:** which document of a tab a request belongs to; a service worker's requests (the feature is off).

## Rejected options

- **A matcher of our own.** [Section 2](#2-the-candidates), column B. Faster to build, and none of the rest.
- **`adblock` with its default features.** `single-thread` makes the rules unusable on another thread than the one that built them, and the blocker builds in a thread of its own (BQ1, BC11).
- **`adblock` with `embedded-domain-resolver` off, and the engine's public suffix list instead.** Better in the end, and the first thing to do next ([section 4](#4-what-the-second-review-is-asked-to-look-at), point 6). Not now, for the reason given there.
- **The library's compiled form in the package.** Forbidden by the answer of the legal counsel (no compiled copy of the lists in the package), and unneeded by the measurement.
- **A copy of `adblock` in the tree.** It is an ordinary crate that builds as it is; [0003](0003-boa-and-wasmtime.md) and [0004](0004-windows-transport.md) carry forks because those crates did not fit.

## Sources

- [1] https://docs.rs/adblock/latest/adblock/lists/struct.FilterSet.html: "Filters that cannot be parsed successfully are ignored."
- [2] https://docs.rs/adblock/latest/adblock/struct.Engine.html: "A local rewrite of the stored file is outside this crate’s threat model."
- crates.io, read on 11 December 2026: https://crates.io/crates/adblock (versions, downloads, owners), and the pages of `addr`, `psl`, `psl-types`, `flatbuffers` and `seahash`.
- The source of the six crates, as published (`https://static.crates.io/crates/<name>/<name>-<version>.crate`), unpacked and searched for `unsafe`, `build.rs`, `std::net`, `std::fs` and `std::process` on 11 December 2026.
