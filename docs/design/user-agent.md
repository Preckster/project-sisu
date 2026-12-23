<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The user agent that the engine sends to sites

- **Date:** 11 December 2026
- **Changed:** 22 December 2026, [#658](https://github.com/Preckster/project-sisu/issues/658): the string now has `Gecko/20100101` too ([section 9](#9-the-gecko-token-22-december-2026), measured on 22 and 23 December). Sections 1, 3 and 7 are the measurement of 11 December
- **Issue:** [#220](https://github.com/Preckster/project-sisu/issues/220)
- **Comes from:** [`own-requests.md`](own-requests.md), section 13 and follow-up 9
- **Scripts and results:** [`user-agent/measure/`](user-agent/measure/) and [`user-agent/results/`](user-agent/results/), next to this document

The engine's user agent for pages ended in `Firefox/153.0`, and the roadmap commits the browser to an honest name ("an honest user-agent name", in the headless version's defaults). This note says what the options are, what the 200 target sites of the shaping comparison ([#67](shaping-harfrust/comparison.md)) do with each, what was chosen, and where it is set.

## Result

| What #220 asks | Result |
| --- | --- |
| A note with the options, what the major sites do with each, and the choice | Sections 2 to 4. Five strings were tried on the 200 sites, four in the engine and all five by `curl`: [section 3](#3-what-the-target-sites-do) |
| A test on the target sites showing what breaks, if anything | An engine that names itself and drops the Firefox token breaks 3 sites outright (Kohl's, NBA, Expedia), sends eBay to an error page, fails to load 3 more, and gets a plainer home page from 12 Google sites. An engine that names itself and **keeps** the token breaks none: no site of the 171 that load differs. [Section 3.3](#33-what-breaks) |
| The same string in both modes, and for everybody of one version and system | It has two inputs, the system and the version. [Section 5](#5-the-same-for-everybody) |
| Set in one place, covered by a test | `UserAgentPlatform::to_user_agent_string` in `components/config/prefs.rs`, with the product's name as one constant. Eight unit tests. [Section 6](#6-where-it-is-set-and-how-it-is-tested) |

**The choice, in one line.** Name the engine and the product, say what the engine is, and keep two compatibility tokens of Firefox's string, because without them real sites turn the browser away. The string is `Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Gecko/20100101 Servo/0.9.0 UnnamedBrowser/0.9.0 Firefox/153.0` on Linux, where `UnnamedBrowser` is the placeholder for the product's name. `Gecko/20100101` and `Firefox/153.0` are claims for compatibility only: the engine is neither. This is a trade, and it is the owner's to change: one constant (`FIREFOX_COMPATIBILITY_VERSION`) set to `None` gives the string that names nothing else, and the cost of that is listed in section 3.3.

## 1. What it was, and who reads it

Before this change the string was `Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Servo/0.9.0 Firefox/153.0` on Linux (the system part differs on Windows, macOS and the phones). It says that the engine is Servo, and then that it is Firefox 153. Three things read it: the `User-Agent` header of every request a page makes, `navigator.userAgent` in scripts, and the WebDriver session's capabilities. All three get it from the one preference `user_agent`, which `Preferences::default()` fills from `UserAgentPlatform::to_user_agent_string`. The address `servo:default-user-agent` shows it.

Not touched: the requests the browser makes for itself (the check for updates and the lists of the blocker). Those send `User-Agent: {application}` and nothing else, by the rules of [`own-requests.md`](own-requests.md#52-the-rules).

## 2. The options

The five strings below are the ones tried. `SYSTEM` is the system part (`X11; Linux x86_64` in the runs), `V` is the version (`0.9.0`), `P` is the product's name (the placeholder `UnnamedBrowser` in the runs).

| Mode | String | What it says |
| --- | --- | --- |
| `firefox` | `Mozilla/5.0 (SYSTEM; rv:153.0) Servo/V Firefox/153.0` | Today's. The engine, and then that it is Firefox |
| `compat` | `Mozilla/5.0 (SYSTEM; rv:153.0) Servo/V P/V Firefox/153.0` | The choice of 11 December. The engine and the product, each with its version, and one token for Firefox that says what the sites may assume. `compatgecko`, the string since 22 December, adds `Gecko/20100101` after the brackets ([section 9](#9-the-gecko-token-22-december-2026)) |
| `gecko` | `Mozilla/5.0 (SYSTEM; rv:153.0) Gecko/20100101 Servo/V P/V` | The engine and the product, and the two tokens that Gecko's own string has |
| `mozilla` | `Mozilla/5.0 (SYSTEM) Servo/V P/V` | The engine and the product, behind the start that every browser sends |
| `bare` | `P/V Servo/V` | The engine and the product, and nothing else |

`firefox` is the reference: it is what the engine did, and the comparison asks what each other string changes. Two things about them. `Mozilla/5.0 (SYSTEM)` is not a claim about the browser: every browser of the last 25 years sends it, and sites read the system from it. The `Firefox/153.0` of `compat` is a claim of compatibility, as the `Chrome/…` is in the strings of Edge and Opera, which then add their own token (`Edg/…`, `OPR/…`); it is kept next to the honest tokens, not instead of them.

## 3. What the target sites do

### 3.1 How it was measured

The 200 sites of `docs/measurements/compatibility-target-sites.csv`, the list of #67, and a copy of that comparison's script (`measure/run_sites.py`) with the one thing that varies changed: the user agent (`servoshell --user-agent …`) instead of the shaping back end. Two measurements, each with the reference loaded twice so that a site that changes by itself is not counted against a string:

- **What the servers answer** (`measure/curl_sites.py`): `curl` asks for `https://SITE/` with each string, follows the redirects, and records the last status, the address it ends on, the size of the page and the phrases of a "your browser is not supported" page. It runs no scripts. Done **twice**, a few minutes apart; a difference counts only if it shows both times.
- **What the pages do in the engine** (`measure/run_sites.py`): `preck-headless load https://SITE/ --window-size 1280x800 --timeout 60`, a new engine and an empty profile for each load, four at a time, on the debug build of `dev` at `92f2d9941`. It records the address and title the page ended on and the size of its text. 1,000 loads (200 sites, five modes: `firefox`, `firefox2` (the reference again), `compat`, `mozilla`, `bare`). `gecko` was measured with `curl` only. The 54 sites that showed any difference were then loaded **again**, all five modes; a difference counts only if it shows in both runs.

`measure/summary.py` reads both and prints the tables below; `results/` holds every load, and `results/summary.txt` the whole output (every difference, site by site). The run took four batches of 12 to 20 minutes for the engine and under three minutes for `curl`. Sections 3.2 and 3.3 give the figures; section 7 gives the limits.

What the harness proved it sends: `https://httpbin.org/user-agent`, loaded through the same wrapper, returned `UnnamedBrowser/0.9.0 Servo/0.9.0` for `bare`, and the other modes' strings likewise. The built engine with no option returned its own default (section 6).

### 3.2 The figures

| Mode | `curl`: sites that answer differently, both runs (of 197) | Engine: sites that load differently, both runs (of 171) |
| --- | --- | --- |
| `compat` | 1 (`wayfair.com`: a rate-limit answer, `429`, that fell on a different string in each run) | **0** |
| `mozilla` | 18 | 24 |
| `gecko` | 18 | not run |
| `bare` | 20 | 35 |

197 of 200 sites answered `curl` under the reference (`bet.br`, `microsoftonline.com` and `ozon.ru` did not). 171 of 200 loaded in the engine under both loads of the reference; the other 29 are mostly heavy pages that the debug build draws in software too slowly (`firefox` and `firefox2` failed on 23 and 27 loads, 16 and 18 of them timeouts taking the screenshot, and every other mode failed on a similar number). A site that did not load under the reference is not compared. **Before** the second run, `compat` had 11 sites that differed (a load that timed out, the language or the title of a page, one "Access to this page has been denied" at `chegg.com`); none came back.

### 3.3 What breaks

Without the Firefox token, in the engine (`mozilla`; `bare` does the same, and more), the 24 sites that load differently, both times, are:

- **Refused or sent to a check, 3:** `kohls.com` and `nba.com` answer "Access Denied" (the Akamai error page), and `expedia.com` shows "We can't tell if you're a human or a bot". With the Firefox token all three load their pages.
- **A different page, 1:** `ebay.com` shows its error page ("Something went wrong on our end"). With the token it shows its bot check ("Checking your browser before you access eBay"), and the reference run did not finish it either; whether the person would get through is not known.
- **Did not load, 3:** `yandex.ru` and `dzen.ru` (under `mozilla` and `bare`) and `ulta.com` (under `mozilla`) timed out in both runs, and loaded under the reference. The reason is not known.
- **A plainer page, 12:** `google.com` and its country sites (`google.de`, `.fr`, `.es`, `.it`, `.ca`, `.co.uk`, `.co.in`, `.co.jp`, `.com.br`, `.com.mx`, `.com.au`). `curl` shows the same for these 12: Google sends its basic home page, 95 KB against 290 KB, to a browser it does not know. It looks for the `Firefox/` token: `Gecko/20100101` with `rv:`, `like Gecko`, and no token at all gave the basic page, and `Chrome/` gave a third, smaller page. The basic page is a working search form, drawn plainly. A search from it then goes to Google's consent page for the build machine's country; with the Firefox token the search went straight to results.
- **Better without the token, 3, and no different in kind, 2:** `office.com` (`Error 403` against the Microsoft 365 page), `uefa.com` (`Request Blocked` against the site) and `macys.com` (blank against the page) are better; `adidas.com` and `cnn.com` send a different edition of the site. `curl` shows more, which the engine does not: `facebook.com` and `whatsapp.com` answer `400` to `curl` when it says it is Firefox, which is `curl`'s fingerprint disagreeing with its claim, and they are not in the engine's list.

Of the 24 sites that differ without the token, 7 are worse for the person (3 refused, eBay, 3 not loaded), 12 are plainer, 3 are better and 2 are different. That is the price of dropping the token today. It is not a reason to keep it for ever: it falls as the sites learn the product, and the measurement is one command ([section 8](#8-measuring-again)).

`bare` adds to these: `vk.com` redirects to its mobile site, `usatoday.com` says "Access Restricted", `bet365.com` and `ozon.ru` show a challenge, `imgur.com` loses its text and `spotify.com` changes its title. So the start `Mozilla/5.0 (SYSTEM)` is worth keeping on any string. (`gecko`, by `curl`, differs on the same sites as `mozilla` and adds `xhamster.com` saying "update your browser" and `bilibili.com` redirecting; the `Gecko/20100101` token buys nothing the Firefox token does not.)

## 4. The choice

**`compatgecko`** since 22 December 2026: `compat` with `Gecko/20100101` ([section 9](#9-the-gecko-token-22-december-2026)). The engine and the product are named with their versions, and two compatibility tokens stay. What follows was written for `compat` and holds for both.

- It is the only string that changes nothing for the 171 sites that load. The strings that drop the token cost something real on a list of the sites that most people use (3 refusals among the 171, Google's home page, eBay).
- It is honest in the way that matters to the person and the site: the engine is named (`Servo/V`), the product is named (`P/V`), and the Firefox token is a compatibility claim that the note and the code both say is one. It is what Edge and Opera do with Chrome: a compatibility token, then their own. It is not the whole of "honest": a site that reads only the Firefox token sees Firefox. The issue's own wording, "an honest engine token, plus what compatibility needs", is this.
- Dropping it is one constant and a re-run. Section 3.3 is the cost of doing so now; a later owner's decision can weigh it against the roadmap's wording.
- **`Gecko/20100101` is in, as one more claim only for compatibility**: the engine is not Gecko. It was left out on 11 December because `gecko`, which has no Firefox token, showed that it buys nothing there. Next to the Firefox token it does: some servers answer `403` without it (section 9).

**Kept as it was:** the system part (`X11; Linux x86_64`, `Windows NT 10.0; Win64; x86_64`, `Macintosh; Intel Mac OS X 10.15`, and the phones'). It is the family and the processor, nothing finer, and a change would only make this string unlike every other copy of the same version. On Windows it says `x86_64` where Firefox says `x64`; that is left, because changing it is a change in what the sites see that this note did not measure.

**The version.** `Servo/V` and `P/V` both carry the version of the crate today (`0.9.0`). When the product has a version of its own, `P/V` takes it, in the same function. The `153.0` of Firefox is the version the sites were measured against. It must move with Firefox, or a site that refuses old Firefox versions will one day refuse this; that is a line in `FIREFOX_COMPATIBILITY_VERSION`'s comment and a chore of every release.

## 5. The same for everybody

The string is a function of two inputs: the system (family and processor, fixed at build time per target) and the version of the build. It is not a function of the protection mode, of the person, of the profile, of the site, of the time or of the language. Everybody who runs one version on one system sends the same string, in **User-friendly** and in **Privacy first** alike, so it adds nothing to fingerprinting that the version and the system do not already add. What the string does reveal is the family of system, the kind of processor and the version of the browser; any other browser's string reveals as much. Tor Browser makes the opposite trade: it sends a plain Firefox ESR string with no token of its own, so that all its users look identical and blend in with Firefox ([Tor Project, "Design and Implementation of the Tor Browser"](https://spec.torproject.org/torbrowser-design), "User Agent and HTTP Headers"). Here the product is named, so the string says which browser this is, in the same way for everybody on one version and system. The version is kept whole (`0.9.0`, not `0.9`): a coarser one would not make two people more alike, since people on one version already match, and it would make a report of a fault harder to place.

There is no code that reads a mode today (the modes are in the specification, [`first-run.md`](first-run.md)), so "the same in both modes" is shown by the function's signature and by a test that the preference's default is that function's output; when a mode is added, a test that sets it and reads the string again is the line to add. A person may still set the string themselves (`--user-agent`, or the `user_agent` preference), which is a choice and not a default.

## 6. Where it is set, and how it is tested

**One place:** `components/config/prefs.rs`.

- `PRODUCT_TOKEN` (`"UnnamedBrowser"`): the product's name. **Replace this one constant** when the product is named.
- `FIREFOX_COMPATIBILITY_VERSION` (`Some("153.0")`): the compatibility token; `None` removes it, and with it `rv:` and `Gecko/20100101`.
- `GECKO_COMPATIBILITY_TOKEN` (`"Gecko/20100101"`): the second compatibility token. The date is frozen; it is the one that `navigator.productSub` gives.
- `user_agent_string(system, version, firefox_compatibility)`: the one function that builds the string. `UserAgentPlatform::to_user_agent_string` calls it; `Preferences::default()` and `servo:default-user-agent` call that.

**Servo files changed (one):** `components/config/prefs.rs`. The note adds files under `docs/design/` and one line to `README.md`; the tests are in the same Servo file (`mod user_agent_tests`), which `./mach test-unit` already runs for `servo-config`, so `docs/checks.md` needs no new row.

**Tests** (`./mach test-unit -p servo-config`; eight, all new in this change):

1. the string names the engine and the product, each once, with the version;
2. the shipped string has exactly the form that was measured (`compatgecko`), on every platform;
3. the only other names are the Firefox and Gecko tokens, each once, and it names no Chrome, Safari or WebKit;
4. with the token turned off it names no other browser at all, and has no `rv:`;
5. `rv:` and `Firefox/` carry the same version, written as Firefox writes it;
6. the product's name is one valid HTTP token, so that replacing it cannot break the header;
7. the string is a valid header value (printable ASCII, no line break), on every platform, with and without the token;
8. `Preferences::default().user_agent` is the function's output, and asked twice it is the same.

**The header and `navigator`** (since #658): `test_user_agent_header_and_navigator_agree` in `components/servo/tests/javascript_evaluator.rs` (`./mach test-unit -p servo`) loads a page from a local server, and requires that every request the server saw carried the string that `navigator.userAgent` gives, that this is the preference's default, and that it has `Gecko/20100101`.

**Checked in the engine** (11 December, before #658): a default `servoshell` (no `--user-agent`), built from this change, loaded `https://httpbin.org/user-agent`, which echoes the header it received, and `servo:default-user-agent`. Both gave `Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Servo/0.9.0 UnnamedBrowser/0.9.0 Firefox/153.0`.

## 7. What this does not show

- **One machine, one network, one day.** The build machine's address is in one country (Google's consent page names it), so consent walls, languages and editions are the ones of that country, and a site that blocks a data-centre address blocks it under every string. A site that changes its mind tomorrow changes the table. `compat` against `firefox` is the claim that holds up: it came out the same in every run.
- **Front pages only, logged out.** A site may let a browser view its front page and refuse it at the sign-in or the checkout. Nothing was clicked, signed in to or searched except the one Google search of section 3.3.
- **The debug build, in software.** 29 sites did not load in time under the reference, and are not compared. A site that was heavy is also a site that was not tested here.
- **Linux only.** The Windows, macOS and phone strings change in the same way (the tail), but the sites were not asked with them. The system part is unchanged.
- **`curl` is not the engine.** Its differences are the servers' answers to a header, from a client whose TLS handshake is not the engine's. They are shown because they say what the sniffing is, and are never counted as a break without the engine's own result.
- **"Worse" is judged from the title and the text.** `ebay.com`, the three timeouts and `macys.com` could be read the other way; section 3.3 says which are which and what is not known.
- **The two runs of the engine are four loads of a site at most.** Pages that change by themselves between two loads are filtered by the second reference load and the second run; a site that differs in one run in three would be called stable.

## 8. Measuring again

From the root of a checkout that has built `servoshell` and `preck-headless`, with `PRECK_HEADLESS` and `SERVOSHELL` naming them (the arrangement of [`shaping-harfrust/measure/`](shaping-harfrust/measure/)):

```sh
python3 docs/design/user-agent/measure/curl_sites.py OUT docs/measurements/compatibility-target-sites.csv --modes firefox,firefox2,compat,mozilla,bare
python3 docs/design/user-agent/measure/run_sites.py OUT docs/measurements/compatibility-target-sites.csv 1 200 --jobs 4 --modes firefox,firefox2,compat,mozilla,bare
python3 docs/design/user-agent/measure/summary.py OUT --markdown --positions
```

Then load the sites that `--positions` names again, with `measure/retest.sh SECOND_OUT docs/measurements/compatibility-target-sites.csv POSITION…`, and give `summary.py` that directory with `--also` (the same `--also` takes a second run of `curl_sites.py` for the `curl` part). `measure/keep_binary.sh` keeps a copy of the binaries when other jobs build in the same tree. `measure/counts.py` prints the counts of section 3.2 from `results/first/`. To try a string of your own, add it to `CANDIDATES` in `run_sites.py`.

## 9. The Gecko token, 22 December 2026

The server of `office.com`, and the one of Microsoft's consent script (`wcpstatic.microsoft.com`), answer `403` to a string that has `Firefox/` and no `Gecko/` ([`site-looks.md`, section 5](../measurements/site-looks.md#5-the-user-agent-and-microsoft)). `Gecko/20100101` is added. **It is one more claim only for compatibility:** the engine is not Gecko. The string still names our engine and our product, and is the same for everybody (section 5).

**How it was measured.** The 200 sites again, with `compat` (the reference), `compatgecko` and `compat2` (the reference a second time), loaded in turns, four sites at a time, on a release build of `dev` at `e9ace107b78` with this change; `curl` twice. Runs of 22 and 23 December. The 10 sites that differed in the engine were loaded a second time, all three strings, and a difference counts only if it shows both times.

| | Compared | Differ, both runs | Won | Lost | Changed, neither |
| --- | --- | --- | --- | --- | --- |
| Server answers (`curl`) | 196 | 2 | 2 | 0 | 0 |
| Pages in the engine | 179 | 4 | 2 | 1 | 1 |

| Site | With `compat` | With `compatgecko` | Counted as |
| --- | --- | --- | --- |
| `office.com` | `403`, "Error 403" | the Microsoft 365 page | won |
| `uefa.com` | `403`, "Request Blocked" | the site | won |
| `ulta.com` | loads | the screenshot times out | lost; the reason is not known |
| `canva.com` | "Unsupported client" | the site's title, and a blank page | neither: it cannot be used either way |

More sites are won than lost, so the token is in. Counting `canva.com` as lost too would make it two against two. (`site-looks.md` found the blank page with Firefox's own string as well.) The consent script, which is not one of the 200 front pages, was asked by `curl` alone on 23 December: `403` without the token, `200` with it.

**Seen once, and not counted:** `claude.ai`, `fandom.com` and `poshmark.com` timed out under `compatgecko` in the first run and loaded in the second; `vinted.com` had less text and `grubhub.com` another page in the first run only; `doordash.com` loaded only with the token in the first run. 18 loads of the 200 failed under `compat`, 12 under `compat2` and 15 under `compatgecko` in the first run. From site 40 on, engine processes over 6 GB or older than 200 seconds were ended; that happened on `github.com` only, under `compat` and `compatgecko` alike.

Section 7's limits hold here too, except that this is a release build. [`results/658/`](user-agent/results/658/) has every load and `summary.txt`. To repeat it:

```sh
M=docs/design/user-agent/measure
S=docs/measurements/compatibility-target-sites.csv
python3 $M/curl_sites.py OUT $S --modes compat,compatgecko,compat2
python3 $M/run_sites.py OUT $S 1 200 --jobs 4 --modes compat,compatgecko,compat2
python3 $M/curl_sites.py SECOND_OUT $S --modes compat,compatgecko,compat2
MODES=compat,compatgecko,compat2 bash $M/retest.sh SECOND_OUT $S POSITION...
python3 $M/summary.py OUT --also SECOND_OUT --reference compat --markdown
```
