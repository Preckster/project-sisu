<!-- A logo goes here once the browser has a name and a logo. Both are still to be chosen: see "The name is undecided" below. -->

<h1 align="center">A privacy-first web browser on a fork of Servo</h1>

<p align="center">
  A general-use web browser on an independent engine, with every part of the stack moving to Rust.<br>
  <strong>In early development: there is no browser to download or to use day to day yet.</strong>
</p>

<p align="center">
  <a href="https://github.com/Preckster/project-sisu/actions/workflows/build-linux.yml?query=branch%3Adev"><img alt="Linux build and test on dev" src="https://img.shields.io/github/actions/workflow/status/Preckster/project-sisu/build-linux.yml?branch=dev&label=Linux%20build%20and%20test&style=flat-square"></a>
  <a href="https://github.com/Preckster/project-sisu/actions/workflows/build-windows.yml?query=branch%3Adev"><img alt="Windows build and test on dev" src="https://img.shields.io/github/actions/workflow/status/Preckster/project-sisu/build-windows.yml?branch=dev&label=Windows%20build%20and%20test&style=flat-square"></a>
  <a href="https://github.com/Preckster/project-sisu/releases/tag/v0.1.0"><img alt="Latest release" src="https://img.shields.io/github/v/release/Preckster/project-sisu?label=release&style=flat-square"></a>
  <a href="LICENSE"><img alt="Licence: MPL 2.0" src="https://img.shields.io/badge/licence-MPL%202.0-blue?style=flat-square"></a>
  <a href="rust-toolchain.toml"><img alt="Rust version the build is pinned to" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FPreckster%2Fproject-sisu%2Fdev%2Frust-toolchain.toml&query=%24.toolchain.channel&label=Rust&style=flat-square"></a>
</p>

<p align="center">
  <a href="#status">Status</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#what-works-today">What works today</a> ·
  <a href="#what-is-planned">What is planned</a> ·
  <a href="#principles">Principles</a> ·
  <a href="#limitations">Limitations</a> ·
  <a href="#how-it-is-built">How it is built</a> ·
  <a href="#contributing">Contributing</a>
</p>

---

## What it is, and why

This project is a general-use web browser built on a fork of the [Servo](https://servo.org/) engine. It is made by Preck.Dev for people who put privacy and security first. The engine is the work of the Servo project ([credit to Servo](#credit-to-servo)).

The aim is a browser in which every part of the stack is written in Rust. That is not true yet: the parts of Servo that are still C or C++ are being replaced one at a time ([how it is built](#how-it-is-built)).

What sets it apart from Chromium-based browsers:

- **Independence:** an engine controlled by neither Google nor Mozilla.
- **Memory safety:** a Rust core, which removes a whole class of security bugs from the engine's own code.
- **A new-engine story:** something no Chromium reskin can claim.

The [roadmap](ROADMAP.md) commits it to no advertising, no paid features and no telemetry by default ([principles](#principles)). Windows is the first platform; Linux, macOS and Android follow ([roadmap, Platforms](ROADMAP.md#platforms)).

## Status

> [!WARNING]
> This is not a browser for daily use yet. There are no downloads: what exists is built from source and is for developers and testers.

**The project is in phase 1 of its [roadmap](ROADMAP.md#phases), the all-Rust prototype.** On the `dev` branch today:

- **A first browser window, `preck-shell`,** written in [Iced](https://iced.rs), with an address bar and Back, Forward and Reload. It shows pages and follows links. It has tabs in a row along the top, and a page can be typed into, but not tabbed through ([docs/shell.md](docs/shell.md)).
- **A headless program, `preck-headless`,** which loads real pages with no window, writes a screenshot and the page's text, and can be driven over WebDriver ([docs/headless.md](docs/headless.md)).
- **Six automated checks on every pull request,** among them a build and the tests on Linux and on Windows ([docs/checks.md](docs/checks.md)).
- **The first steps of the move to Rust:** the groundwork for replacing the JavaScript engine, and text shaping in Rust ([how it is built](#how-it-is-built)).
- **Design documents** for the interface, the process split, fonts and screen readers ([design documents](#design-documents)).

<p align="center">
  <a href="docs/shell.md"><img src="docs/images/shell-window.png" width="720" alt="The first browser window: a tab row with one tab, the buttons Back, Forward and Reload, an address bar with its text selected, and a test page with the heading Page two."></a><br>
  <em>The first window, showing one of its own test pages at the end of its self-check.<br>The grey panel at the bottom left is drawn by the window over the page, on purpose (<a href="docs/shell.md#the-interface-over-the-page">why</a>).</em>
</p>

**Released:** [0.1.0](https://github.com/Preckster/project-sisu/releases/tag/v0.1.0), the first release of this fork. It is a Git tag and a release note; no builds are published.

| Phase | What is built | State |
| --- | --- | --- |
| 0. Engine choice | A measurement of Servo's source and a trial port to Boa | Done |
| 1. All-Rust prototype | The fork, every non-Rust part swapped, the split into processes, a headless mode and a minimal interface | **In progress** |
| 2. Usable browser | Tabs, bookmarks, settings, downloads, built-in ad blocking, the Windows sandbox lockdown | Design documents only |
| 3. Faster JavaScript | A baseline JIT for Boa | Not started |
| 4. Extensions and protected video | Extension support with our own store; DRM through PlayReady | Not started |
| 5. Calls and screen sharing (proposed) | WebRTC | Not started |

No dates are set. The full browser is not released publicly until it is stable; the headless version can be released earlier. The phases, their gates and the reasons are in the [roadmap](ROADMAP.md#phases).

## Quick start

There is nothing to download, so the quick start is a build from source. Its steps are those of [docs/building.md](docs/building.md), [docs/headless.md](docs/headless.md) and [docs/shell.md](docs/shell.md), which have been followed by hand on Linux only (Debian 13, x86-64); the state of Windows is under [Limitations](#limitations).

**You need** `curl`, `git`, [`uv`](https://docs.astral.sh/uv/) and [`rustup`](https://rustup.rs/) (steps 1 to 4 of [docs/building.md](docs/building.md#steps)), an account that may use `sudo`, about 35 GB of free disk space, and about 7 GiB of memory for a build with 8 compiler jobs. [docs/building.md](docs/building.md#what-a-build-costs) has the measurements.

**1. Get the source and build.** This builds servoshell, which is Servo's test shell and holds the engine, and then the headless program.

```sh
git clone --filter=blob:none https://github.com/Preckster/project-sisu.git
cd project-sisu
./mach bootstrap --yes
./mach build
./mach build -p preck-headless
```

`./mach bootstrap --yes` installs system packages and may ask for your `sudo` password. When it was measured on a machine with 8 processor threads, everything from installing the tools to the end of `./mach build` took a little over ten minutes ([docs/building.md](docs/building.md#what-a-build-costs)).

**2. Load a page with no window.** This writes a screenshot and the page's visible text.

```sh
target/debug/preck-headless load https://example.org/ --screenshot page.png --text page.txt
```

**3. Check that it all works.** The smoke test loads a handful of test pages and checks their text and pixels. It is the same test the automated checks run.

```sh
target/debug/preck-headless smoke
```

```console
ok    fetch.html
ok    hello.html
ok    layout.html
ok    text.html
ok    a page that cannot be loaded is reported as an error
ok    multi-process: the page runs in a content process, and none is left behind
ok    isolation: a second run shares no cookies, storage or cache
smoke: 7 passed, 0 failed
```

**4. Open the browser window.** This builds the window and opens a page in it. It needs a display (X11 or Wayland) and no graphics card. Cargo builds the engine a second time for the window, which takes about as long as the first build, and a few minutes more for the window's own code; the disk space this adds has not been measured.

```sh
./mach build -p preck-shell
target/debug/preck-shell https://example.org/
```

Type an address and press Enter, click links, and go back, forward and reload with the buttons or with Alt+Left, Alt+Right and F5. Text that is not an address is refused, because there is no search yet. [docs/shell.md](docs/shell.md#what-is-there-and-what-is-not) lists what is there and what is not.

**Next:** [docs/headless.md](docs/headless.md) has every command and option, and says how to drive the engine from a WebDriver client of your own. Read its [security note](docs/headless.md#control-it-over-webdriver) first: the WebDriver server has no password, which is why it listens on `127.0.0.1` only by default. [docs/shell.md](docs/shell.md#building-and-running) has the commands for Windows and the window's self-check.

## What works today

Everything in this table is on `dev`, and each row links to where it is documented.

| What you can do | Documented in |
| --- | --- |
| Build the engine and its test shell from source on Linux | [docs/building.md](docs/building.md#linux) |
| Open a page in a window of our own, with an address bar, Back, Forward and Reload, and follow links with the mouse | [docs/shell.md](docs/shell.md#using-it) |
| Load a page with no window and get a screenshot and its visible text | [docs/headless.md, Load a page](docs/headless.md#load-a-page-screenshot-and-text) |
| Drive the engine over WebDriver, with the program's own client or with any WebDriver client | [docs/headless.md, Control it over WebDriver](docs/headless.md#control-it-over-webdriver) |
| Get a fresh, isolated session for every run: no cookies, storage or cache shared between runs, and nothing read from or written to your own profile | [docs/headless.md, Isolation](docs/headless.md#isolation) |
| Run page content in content processes, apart from the first process. This is the default of `preck-headless` | [docs/headless.md, In several processes](docs/headless.md#in-several-processes) |
| Test all of the above with one command that a script can rely on | [docs/headless.md, The smoke test](docs/headless.md#the-smoke-test) |
| Have every pull request checked for style, dependencies and their licences, sign-off, lints, and a build with tests on Linux and on Windows | [docs/checks.md](docs/checks.md#the-six-checks) |

## What is planned

None of this exists yet, unless the row says otherwise. The phases are the [roadmap's](ROADMAP.md#phases).

| Planned | When |
| --- | --- |
| Our own interface, written from scratch in Iced. The first window is on `dev` ([docs/shell.md](docs/shell.md)); the keyboard on the page, tabs, dialogs, bookmarks, settings and downloads follow | Phases 1 and 2 ([roadmap, Architecture](ROADMAP.md#architecture)) |
| JavaScript on Boa and WebAssembly on Wasmtime, in place of SpiderMonkey. Under way ([how it is built](#how-it-is-built)) | Phase 1 ([roadmap, JavaScript](ROADMAP.md#javascript)) |
| Built-in blocking of ads and trackers, with Brave's [adblock-rust](https://github.com/brave/adblock-rust) | Phase 2 ([roadmap, Built-in ad blocking](ROADMAP.md#built-in-ad-blocking)) |
| A sandbox: content processes with almost no permissions, locked down on Windows first | Phase 2 ([roadmap, Sandboxing](ROADMAP.md#sandboxing)) |
| A baseline JIT for Boa, so that heavy web apps run at usable speed | Phase 3 ([roadmap, JavaScript](ROADMAP.md#javascript)) |
| Extensions, and protected video | Phase 4 ([roadmap, Features](ROADMAP.md#features)) |
| Calls and screen sharing | Phase 5, proposed ([roadmap, Features](ROADMAP.md#calls-and-screen-sharing-phase-5-proposed)) |
| The headless version for AI agents: the Chrome DevTools Protocol, a Model Context Protocol server, page text as Markdown | Later slices of the headless program ([docs/headless.md, What is not there yet](docs/headless.md#what-is-not-there-yet)) |
| Screen reader support on Windows. A route has been tried by a program, not yet by a person. It does not gate the first public release | Not yet placed in a phase ([docs/design/accessibility-route.md](docs/design/accessibility-route.md)) |

## Principles

**What the roadmap commits the project to** ([Privacy commitments](ROADMAP.md#privacy-commitments)). These describe the browser that is being built, so most of them cannot be tried yet:

- **Honest identification.** The browser names itself to websites and never poses as Chrome or Firefox.
- **No telemetry by default.** Crash reports are sent only if the person opts in.
- **No commercial pressure.** No advertising and no paid features. The default search engine will be Qwant, and a search arrangement with it is not ruled out.
- **Two protection modes,** User-friendly or Privacy first, chosen at installation.
- **Protected video is off until the person agrees,** and calls hide the person's IP addresses by default, once those features exist.
- **The first release** is in English only, and shows its terms and a privacy notice before first use. Screen-reader support does not gate it.

**How the interface should behave.** These are the principles of [docs/design/ux-direction.md](docs/design/ux-direction.md#51-principles), the direction the owner decided on 10 December 2026 ([the seven decisions](docs/design/ux-direction.md#7-decisions-for-the-owner)); almost none of the interface is built yet.

- **Nothing to learn.** Where the large browsers agree, it does the same.
- **It serves the person in front of it and nobody else.** No part of the interface exists to earn, to keep, or to count.
- **Quiet.** It speaks first only when the person must decide something.
- **The interface itself sends nothing.** Only what the person asks for goes out.
- **Protection is shown in one place,** and can be switched off for one site.
- **It says what it cannot do,** in a plain sentence, not a blank page.
- **No choice is made for the person in the project's favour.** Every question has a "No" that is as easy as the "Yes".
- **Usable without a mouse and without sight.** WCAG 2.2 level AA is the measure.

## Limitations

- **It is not a browser yet.** The window of ours on `dev` is a first slice: no typing into pages, no search, no dialogs, and no message of its own when a page fails to load. There are no bookmarks, settings, downloads or ad blocking ([docs/shell.md, What is there and what is not](docs/shell.md#what-is-there-and-what-is-not)).
- **Nobody has used the window on a real screen.** It was tried in a virtual display on Linux, and its self-check runs in the automated checks on Linux and on Windows. A real screen, a graphics card, Wayland, a high-resolution display and Windows by hand are not tested ([docs/shell.md, Where it was tested](docs/shell.md#where-it-was-tested)).
- **There is nothing to download.** Release 0.1.0 is a tag and a release note. No builds and no installer are published.
- **It is not all Rust yet.** JavaScript still runs on SpiderMonkey (C++), and fonts on Linux, graphics and media still use C and C++ libraries ([the table below](#the-move-to-rust)).
- **JavaScript will be slower after the swap, until phase 3.** Boa has no JIT compiler. On six small test programs it took 6 to 8 times as long as SpiderMonkey with its compilers switched off, and 55 to 67 times as long as SpiderMonkey with them on, depending on how Boa was built. Those are small programs, not websites ([docs/design/boa-swap.md, 2.5](docs/design/boa-swap.md#25-the-probes)).
- **There is no working sandbox, and there has been no security audit.** Nothing confines a content process yet ([docs/design/process-split.md](docs/design/process-split.md#in-brief)). The roadmap requires an independent security audit before the browser is described publicly as security-first ([roadmap, Sandboxing](ROADMAP.md#sandboxing)).
- **Not every site will work.** Servo cannot carry a daily-driver browser yet, so early versions handle a narrower set of sites and widen as the engine matures ([roadmap](ROADMAP.md)).
- **Linux is tested by hand on Debian 13 only. Windows is built and tested by the automated checks only:** nobody has followed the build steps by hand on a freshly installed Windows. Other systems are not tested by us ([docs/building.md](docs/building.md)).
- **The headless program is a first slice:** one page per run, a screenshot of the window area and not of the whole page, and more ([docs/headless.md, What is not there yet](docs/headless.md#what-is-not-there-yet)).
- **Screen readers get little of a page yet, and nobody has tested it with one.** With a preference switched on, the headings, links and named regions of a page are offered to assistive tools on Windows. The text of pages, lists, images, tables and forms are not yet. This comes from Servo's accessibility support, which is in development. Nobody has tested it with a screen reader. The route for screen readers on Windows was tried by a program that asks what a screen reader would be told, not by a person ([docs/design/accessibility-route.md](docs/design/accessibility-route.md), [docs/design/accessibility-page-content.md](docs/design/accessibility-page-content.md#8-how-honest-a-claim-can-be)). Until that changes, this project does not say that pages are ready for screen readers.

## How it is built

A browser is two parts: the engine that renders pages, and the interface around it ([roadmap, Architecture](ROADMAP.md#architecture)). The drawing shows the parts as they are today when `preck-headless` runs a page through servoshell, and the list under it says the same in words. Our own window, `preck-shell`, takes servoshell's place as the interface, but for now it runs the engine in one process, with no content processes.

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 400}}}%%
flowchart TB
    headless["preck-headless<br/>scripts and tests"]

    subgraph first["First process"]
        direction LR
        ui["Interface<br/>servoshell, or our<br/>own window, preck-shell"]
        api["Servo embedding API"]
        services["Engine services<br/>network, storage,<br/>fonts, painting"]
        ui --> api --> services
    end

    subgraph content["Content process: one for each tab and site"]
        direction LR
        page["Page code<br/>scripts, layout,<br/>style"]
        seam["preck-js, the seam<br/>the same names<br/>for two engines"]
        sm["SpiderMonkey, C++<br/>runs every page today"]
        boa["Boa and Wasmtime, Rust<br/>being built"]
        page --> seam
        seam --> sm
        seam -.-> boa
    end

    headless -->|WebDriver| first
    first <-->|messages| content
```

- **Interface.** Ours is written from scratch in Iced, a native Rust toolkit that needs no browser engine. Its first slice is the window `preck-shell`; the engine draws the page in software and the window copies the picture in, so that the interface can draw over the page ([docs/shell.md](docs/shell.md#how-the-page-gets-into-the-window)). `preck-headless` still reaches the engine through servoshell, Servo's test shell.
- **Engine.** Servo: layout and styling, page objects, networking, rendering. The interface drives it through Servo's embedding API.
- **Processes.** Page code runs in content processes, apart from the first process, which keeps the window, the network, storage, fonts and painting. `preck-headless` runs pages this way by default; servoshell started by hand does so only when asked, and `preck-shell` does not yet. The split is there, the confinement is not: what Servo's mode does today and what a sandbox still needs is in [docs/design/process-split.md](docs/design/process-split.md).
- **The JavaScript swap.** Servo's scripting code reaches the JavaScript engine through one crate of ours, `preck-js`. Built one way it passes SpiderMonkey through unchanged; built the other way it offers the same names on top of Boa. Both stay buildable until Boa passes the gate of the last milestone, and only then is SpiderMonkey removed. The plan has ten milestones; the code on `dev` belongs to the first, and the second is broken into issues ([docs/design/boa-swap.md](docs/design/boa-swap.md), [milestone 2](docs/design/boa-swap/milestone-2.md)).

### The move to Rust

| Part | Today | Replacement | State on `dev` |
| --- | --- | --- | --- |
| JavaScript and WebAssembly | SpiderMonkey (C++) | Boa and Wasmtime | Under way: the seam, Boa and Wasmtime behind a build feature, and a first slice with one test suite for both engines. Pages still run on SpiderMonkey ([plan](docs/design/boa-swap.md), [first slice](docs/design/boa-swap/stand-in-slice-1.md)) |
| Text shaping | HarfBuzz (C++) | HarfRust | The browser shapes with HarfRust, the only shaper since issue #70; HarfBuzz is out of the tree. The two were compared on the web platform tests and the target sites before it went ([plan](docs/design/shaping-harfrust.md), [comparison](docs/design/shaping-harfrust/comparison.md)) |
| Fonts | FreeType (C), on Linux | Skrifa | Done: fonts are read (`servo-fonts`) and glyphs are drawn (WebRender) with Skrifa, and FreeType has been out of the tree and the build since issue #108, with its notice off the licence pages. Fontconfig still gives the list of fonts on Linux. Windows and macOS keep their own system backends. The same change is made for Android, OpenHarmony and FreeBSD, which we do not build ([plan](docs/design/fonts-skrifa.md)) |
| Graphics | ANGLE (C++) | wgpu, already used by Servo | Not started |
| Media | GStreamer (C) | A Rust pipeline with Symphonia and rav1d, plus system decoders | Not started |

The full table, with how realistic each swap is, is in the [roadmap](ROADMAP.md#rust-swaps).

### Design documents

All of them are in the folder [docs/design/](docs/design). The main ones:

- [docs/design/boa-swap.md](docs/design/boa-swap.md): the plan for replacing SpiderMonkey with Boa.
- [docs/design/process-split.md](docs/design/process-split.md): the state of the process split, and what the sandbox needs.
- [docs/design/process-launch.md](docs/design/process-launch.md): the crate through which every child process is started, and where a lockdown is applied.
- [docs/design/shaping-harfrust.md](docs/design/shaping-harfrust.md) and [docs/design/fonts-skrifa.md](docs/design/fonts-skrifa.md): text shaping and fonts in Rust.
- [docs/design/ux-direction.md](docs/design/ux-direction.md): how the major browsers work, the direction for our interface, and the owner's decisions on it.
- [docs/design/research-plan.md](docs/design/research-plan.md): the plan for finding out who the first users are: interviews with eight to ten people who chose a browser for privacy and a first usability test with five of them, with the guide, the script, the task cards, the notes form and the consent sheet ready to print. Nothing of it has been done with people yet.
- [docs/design/ux/address-field.md](docs/design/ux/address-field.md) and [docs/design/ux/site-button.md](docs/design/ux/site-button.md): the specifications of the address field, and of the site button and its panel.
- [docs/design/first-run.md](docs/design/first-run.md): the specification of the screen before first use: the privacy notice and the terms, and the choice between the two protection modes.
- [docs/design/own-requests.md](docs/design/own-requests.md): the specification of the requests the browser makes on its own, the check for updates and the updating of the blocker's lists: what each contains, when it is made, and how a test shows that it carries no identifier.
- [docs/design/blocker-lists.md](docs/design/blocker-lists.md): the specification of the blocker's lists: which lists, what each publisher says about passing its list on, the form of the lists file, what the browser checks before it uses one, the job that builds it, and what the blocker is asked about the requests the engine adds to a page.
- [docs/design/updater.md](docs/design/updater.md): the specification of the updater: the threats, the three kinds of key and how each is kept and replaced, the signed index and what the browser checks before it uses one, how it can be found out that somebody was given another index, the package and how a version is put in place, and what the host must serve.
- [docs/design/relay.md](docs/design/relay.md): a research note on a relay between the browser and its makers' host, so that the makers would not see internet addresses: five options, who could run a relay, what it costs, and a recommendation. Nothing of it is built.
- [docs/design/user-agent.md](docs/design/user-agent.md): what the engine says about itself to sites, the five strings tried on the 200 target sites, and where the string is set.
- [docs/design/ux/settings.md](docs/design/ux/settings.md): the specification of Settings: the seven categories, what each setting says, its usual value in each protection mode and what leaves the computer because of it, how the search finds a setting, and how everything is put back.
- [docs/design/accessibility-route.md](docs/design/accessibility-route.md) and [docs/design/accessibility-page-content.md](docs/design/accessibility-page-content.md): how a screen reader reaches the interface and the page on Windows, and what a page gives it today.
- [docs/decisions/](docs/decisions): the decision records, among them how the fork is laid out and how `dev` and `main` are used.

## Roadmap

The plan, the phases, the engine choice and the project's commitments are in [ROADMAP.md](ROADMAP.md). The websites the browser aims to work on are listed in [compatibility-target-sites.csv](compatibility-target-sites.csv).

## Credit to Servo

This repository is a GitHub fork of [Servo](https://github.com/servo/servo). The engine is the work of the [Servo project](https://servo.org/) and its contributors, and we are grateful to them. This project is not part of Servo and is not endorsed by it.

## The name is undecided

The browser does not have a name yet. The name used in the repository's address is a working codename only, and it is not the name of the product. The name, and the domain that goes with it, are still open questions in the [roadmap](ROADMAP.md).

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Everyone taking part is expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md). To report a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Who maintains this repository

The person who created this repository is somewhat technically challenged. Until someone capable can take over, the repository is managed mainly by AI agents. They write most of the code and documentation, and they review, test and merge pull requests, including pull requests from outside contributors. The owner sets the direction and makes the decisions that only the owner can make. If you are able and willing to help maintain the project, please say so in an issue.

## Licence

The project's own files are under the [Mozilla Public License 2.0](LICENSE), the same licence as Servo. Our new files carry a Preck.Dev copyright notice and the licence notice; [docs/licences.md](docs/licences.md) covers the files that cannot carry one. Servo's files keep their own headers and notices. A few files come from other projects and keep their own licences; the same document lists them.

## Name and logo

The licence covers the code. It gives no right to use the names or logos of the project or of Preck.Dev (section 2.3 of the licence). The browser has no name yet. When it has one, a trademark policy in this repository will say how the name and the logo may be used. The intention is that a changed version that is passed on to others uses a name and a logo of its own.
