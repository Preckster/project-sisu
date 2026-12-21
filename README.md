<!-- A logo goes here once the browser has a name and a logo. Both are still to be chosen: see "The name is undecided" below. -->

<h1 align="center">A privacy-first web browser on a fork of Servo</h1>

<p align="center">
  A general-use web browser on an independent engine, with every part of the stack moving to Rust.<br>
  <strong>In early development: it is not a browser for daily use yet, and the only download is an unsigned test build for Windows.</strong>
</p>

<p align="center">
  <a href="https://github.com/Preckster/project-sisu/actions/workflows/build-linux.yml?query=branch%3Adev"><img alt="Linux build and test on dev" src="https://img.shields.io/github/actions/workflow/status/Preckster/project-sisu/build-linux.yml?branch=dev&label=Linux%20build%20and%20test&style=flat-square"></a>
  <a href="https://github.com/Preckster/project-sisu/actions/workflows/build-windows.yml?query=branch%3Adev"><img alt="Windows build and test on dev" src="https://img.shields.io/github/actions/workflow/status/Preckster/project-sisu/build-windows.yml?branch=dev&label=Windows%20build%20and%20test&style=flat-square"></a>
  <a href="https://github.com/Preckster/project-sisu/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Preckster/project-sisu?label=release&style=flat-square"></a>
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
> This is not a browser for daily use yet. The only download is an unsigned Windows test build of the window. Everything else is built from source. Both are for developers and testers.

**The project is in phase 1 of its [roadmap](ROADMAP.md#phases), the all-Rust prototype, and some of phase 2's work has begun.** On the `dev` branch today:

- **A browser window, `preck-shell`,** written in [Iced](https://iced.rs). It has an address bar with Back, Forward and Reload, tabs in a row along the top, bookmarks (which can be imported and exported), history, downloads, find in the page, zoom, and settings with a search. A page can be typed into, but not tabbed through. What the window keeps stays on the computer ([docs/shell.md](docs/shell.md)).
- **Questions and notices that come from pages:** a page that asks for notifications or the location gets a question with three answers, and notifications it was allowed to show appear in a card. A button beside the address says what is known of the site, and a page of the window's own tells the person when a page could not be loaded or a certificate could not be checked ([docs/shell.md](docs/shell.md#permission-questions-issue-322)).
- **A headless program, `preck-headless`,** which loads real pages with no window, writes a screenshot and the page's text, and can be driven over WebDriver. It runs pages in content processes by default ([docs/headless.md](docs/headless.md)).
- **A content blocker, with no lists.** The program that decides what to block is in the window, but no lists of what to block are shipped, so nothing is blocked unless the window is started with a lists file of your own ([docs/shell.md](docs/shell.md#the-content-blocker-issue-248)).
- **The first steps of the process split:** on Linux a test lockdown for content processes, and in the first process a broker that checks what a content process asks for. On Windows, some pieces of a lockdown. None of it is a security boundary yet ([limitations](#limitations)).
- **Six automated checks on every pull request,** among them a build and the tests on Linux and on Windows ([docs/checks.md](docs/checks.md)).
- **The move to Rust:** text shaping and fonts are in Rust, and the groundwork for replacing the JavaScript engine is under way ([how it is built](#how-it-is-built)).
- **Design documents** for the interface, the process split, fonts, screen readers, the first-run screen, updates and the browser's own requests ([design documents](#design-documents)).

<p align="center">
  <a href="docs/shell.md"><img src="docs/images/shell-window.png" width="720" alt="The first browser window: a tab row with one tab, the buttons Back, Forward and Reload, an address bar with its text selected, and a test page with the heading Page two."></a><br>
  <em>The first window, showing one of its own test pages at the end of its self-check.<br>The grey panel at the bottom left is drawn by the window over the page, on purpose (<a href="docs/shell.md#the-interface-over-the-page">why</a>).</em>
</p>

**Released:** [0.2.0](https://github.com/Preckster/project-sisu/releases/tag/v0.2.0), on 16 December 2026, after 0.1.0. A release is a Git tag and a release note. Since 0.2.0 it also has a Windows zip of the window (`preck-shell.exe`) with its licence texts and a checksum file ([docs/shell.md](docs/shell.md#download-a-windows-build)). The zip is an unsigned test build with no audio or video. Windows will warn about it, and nobody has tried it on a real Windows computer. `dev` has moved on since 0.2.0.

| Phase | What is built | State |
| --- | --- | --- |
| 0. Engine choice | A measurement of Servo's source and a trial port to Boa | Done |
| 1. All-Rust prototype | The fork, every non-Rust part swapped, the split into processes, a headless mode and a minimal interface | **In progress** |
| 2. Usable browser | Tabs, bookmarks, settings, downloads, built-in ad blocking, the Windows sandbox lockdown | **Begun:** tabs, bookmarks, settings and downloads are in the window; the blocker has no lists; the lockdown is in pieces |
| 3. Faster JavaScript | A baseline JIT for Boa | Not started |
| 4. Extensions and protected video | Extension support with our own store; DRM through PlayReady | Not started |
| 5. Calls and screen sharing (proposed) | WebRTC | Not started |

No dates are set. The full browser is not released publicly until it is stable; the headless version can be released earlier. The phases, their gates and the reasons are in the [roadmap](ROADMAP.md#phases).

## Quick start

The quick start is a build from source. Its steps are those of [docs/building.md](docs/building.md), [docs/headless.md](docs/headless.md) and [docs/shell.md](docs/shell.md), which have been followed by hand on Linux only (Debian 13, x86-64); the state of Windows is under [Limitations](#limitations). To look at the window on Windows without building, [docs/shell.md](docs/shell.md#download-a-windows-build) says where to get the unsigned test zip.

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

**3. Check that it all works.** The smoke test loads a handful of test pages and checks their text and pixels, runs the checks of content processes and of the first process's broker, and checks that a second run shares nothing with the first. It is the same test the automated checks run.

```sh
target/debug/preck-headless smoke
```

It prints one line for each check, 23 of them when this was last run (20 December 2026). The start and the end are shown here:

```console
ok    canvas.html
ok    fetch.html
ok    fonts.html
ok    hello.html
...
ok    isolation: a second run shares no cookies, storage or cache
ok    broker: no content process asked for what it does not hold
smoke: 23 passed, 0 failed
```

The exit code is 0 when every check passed. Two lines on the standard error say that the broker refused a request for a file; the test makes that request on purpose.

**4. Open the browser window.** This builds the window and opens a page in it. It needs a display (X11 or Wayland) and no graphics card. Cargo builds the engine a second time for the window, which takes about as long as the first build, and a few minutes more for the window's own code; the disk space this adds has not been measured.

```sh
./mach build -p preck-shell
target/debug/preck-shell https://example.org/
```

Type an address and press Enter, click links, and go back, forward and reload with the buttons or with Alt+Left, Alt+Right and F5. Ctrl+T opens a tab, and Ctrl+, opens the settings. Text that is not an address is refused, because there is no search yet. The window is built without GStreamer, so `<audio>` and `<video>` play nothing in it. [docs/shell.md](docs/shell.md#using-it) says what the window does, and its sections say what is not there.

**Next:** [docs/headless.md](docs/headless.md) has every command and option, and says how to drive the engine from a WebDriver client of your own. Read its [security note](docs/headless.md#control-it-over-webdriver) first: the WebDriver server has no password, which is why it listens on `127.0.0.1` only by default. [docs/shell.md](docs/shell.md#building-and-running) has the commands for Windows and the window's self-check.

## What works today

Everything in this table is on `dev`, and each row links to where it is documented.

| What you can do | Documented in |
| --- | --- |
| Build the engine and its test shell from source on Linux | [docs/building.md](docs/building.md#linux) |
| Open a page in a window of our own, with an address bar, Back, Forward and Reload, and follow links with the mouse | [docs/shell.md](docs/shell.md#using-it) |
| Open several pages in tabs, with the keys that Firefox and Chrome share, and have the tabs come back at the next start if you choose that | [docs/design/ux/tabs.md](docs/design/ux/tabs.md) |
| Type into the fields of a page | [docs/shell.md, Typing into a page](docs/shell.md#typing-into-a-page-issue-331) |
| Keep bookmarks with the star in the address field, put them in folders, search them, and bring them in from or write them to the HTML file that Firefox and Chrome use | [docs/design/ux/bookmarks.md](docs/design/ux/bookmarks.md) |
| See the pages you visited in a page of history with a search, get them as suggestions in the address field, and clear what the browser has kept | [docs/design/ux/history.md](docs/design/ux/history.md) |
| Find text in a page, and zoom in and out | [docs/design/ux/find-and-zoom.md](docs/design/ux/find-and-zoom.md) |
| Download a file, with a button, a panel and a page of all downloads: pause, resume, cancel, retry, open and show in folder | [docs/shell.md, Downloads](docs/shell.md#downloads-issue-348) |
| Open a page of settings, search it, and change some of them (the text size, the zoom, the keys, what opens at start). The others are kept and shown, and change nothing yet | [docs/shell.md, Settings](docs/shell.md#settings-issue-285) |
| See on a button beside the address whether the page came over a connection that is not encrypted, and open a panel with what the site may do | [docs/shell.md, The site button and its panel](docs/shell.md#the-site-button-and-its-panel-issue-278) |
| Answer a site's question for notifications or the location, and see the notifications it was allowed to show. A site is told the place you chose in the settings. On Windows and Linux you can choose the system's location service instead | [docs/shell.md, Permission questions](docs/shell.md#permission-questions-issue-322) and [Notifications](docs/shell.md#notifications-issue-333) |
| Block requests with a lists file of your own, see how many were stopped, and turn blocking off for one site. No lists file is shipped | [docs/shell.md, The content blocker](docs/shell.md#the-content-blocker-issue-248) |
| See a page of the window's own when a page cannot be loaded or a certificate cannot be checked, and write a report about a site that does not work (nothing is sent) | [docs/shell.md, When a site does not work](docs/shell.md#when-a-site-does-not-work-issue-291) |
| Read the licences of the program, and where its source is, in the window | [docs/shell.md, The licences](docs/shell.md#the-licences-and-the-address-of-the-source) |
| Download a Windows build of the window, unsigned, from a release or from the automated checks | [docs/shell.md, Download a Windows build](docs/shell.md#download-a-windows-build) |
| Describe the window's controls to Windows' UI Automation, which screen readers read. A test program reads them in every pull request; nobody has tried a screen reader | [docs/shell.md, What a screen reader is given](docs/shell.md#what-a-screen-reader-is-given) |
| Load a page with no window and get a screenshot and its visible text | [docs/headless.md, Load a page](docs/headless.md#load-a-page-screenshot-and-text) |
| Drive the engine over WebDriver, with the program's own client or with any WebDriver client | [docs/headless.md, Control it over WebDriver](docs/headless.md#control-it-over-webdriver) |
| Get a fresh, isolated session for every run: no cookies, storage or cache shared between runs, and nothing read from or written to your own profile | [docs/headless.md, Isolation](docs/headless.md#isolation) |
| Run page content in content processes, apart from the first process. This is the default of `preck-headless` | [docs/headless.md, In several processes](docs/headless.md#in-several-processes) |
| Have the first process check what each content process asks of it: the network, storage, fonts, the clipboard, painting, canvas and WebGL. Some channels are not checked yet | [docs/design/process-broker.md](docs/design/process-broker.md) |
| Start content processes under a test lockdown (`--sandbox`): on Linux they cannot open a file, make a socket or start a program; on Windows they get some of the pieces of a lockdown. It is a test tool and not a security boundary | [docs/headless.md, With the test lockdown](docs/headless.md#with-the-test-lockdown) |
| Test the headless program, its content processes and its isolation with one command that a script can rely on | [docs/headless.md, The smoke test](docs/headless.md#the-smoke-test) |
| Test the window with its own check, which uses it as a person would and can take a picture, in a virtual display if there is no screen | [docs/shell.md, The self-check](docs/shell.md#the-self-check-and-the-screenshot) |
| Have every pull request checked for style, dependencies and their licences, sign-off, lints, and a build with tests on Linux and on Windows | [docs/checks.md](docs/checks.md#the-six-checks) |

## What is planned

None of this exists yet, unless the row says otherwise. The phases are the [roadmap's](ROADMAP.md#phases).

| Planned | When |
| --- | --- |
| Our own interface, written from scratch in Iced. The window on `dev` has tabs, bookmarks, history, downloads, settings, find and zoom; search, and a page's own dialogs, pickers and menus, are not there yet | Phases 1 and 2 ([roadmap, Architecture](ROADMAP.md#architecture)) |
| JavaScript on Boa and WebAssembly on Wasmtime, in place of SpiderMonkey. Under way ([how it is built](#how-it-is-built)) | Phase 1 ([roadmap, JavaScript](ROADMAP.md#javascript)) |
| Built-in blocking of ads and trackers, with Brave's [adblock-rust](https://github.com/brave/adblock-rust). The blocker is in the window; the lists, the job that makes the lists file and a release check are not built ([docs/design/blocker-lists.md](docs/design/blocker-lists.md)) | Phase 2 ([roadmap, Built-in ad blocking](ROADMAP.md#built-in-ad-blocking)) |
| A sandbox: content processes with almost no permissions, locked down on Windows first. A test lockdown on Linux and some pieces on Windows are on `dev`. The rest of the Windows design, the media process that audio and video need under a lockdown, and the security audit are not ([docs/design/process-lockdown-windows.md](docs/design/process-lockdown-windows.md), [docs/design/process-broker.md](docs/design/process-broker.md#8-a-media-process-454)) | Phase 2 ([roadmap, Sandboxing](ROADMAP.md#sandboxing)) |
| A baseline JIT for Boa, so that heavy web apps run at usable speed | Phase 3 ([roadmap, JavaScript](ROADMAP.md#javascript)) |
| Extensions, and protected video | Phase 4 ([roadmap, Features](ROADMAP.md#features)) |
| Calls and screen sharing | Phase 5, proposed ([roadmap, Features](ROADMAP.md#calls-and-screen-sharing-phase-5-proposed)) |
| The headless version for AI agents: the Chrome DevTools Protocol, a Model Context Protocol server, page text as Markdown | Later slices of the headless program ([docs/headless.md, What is not there yet](docs/headless.md#what-is-not-there-yet)) |
| The [first-run screen](docs/design/first-run.md) with the privacy notice and the terms, [crash reports](docs/design/ux/crash-reports.md) that are sent only if the person agrees, and checks for updates ([the updater](docs/design/updater.md)). Each is specified, and none is built (the window's welcome page stands in for the first-run screen) | The first-run screen comes before the first public release ([roadmap, Privacy commitments](ROADMAP.md#privacy-commitments)). Automatic updates are not yet placed in a phase ([roadmap, Phases](ROADMAP.md#phases)) |
| Screen reader support on Windows. A route has been tried by a program, not yet by a person. It does not gate the first public release | Not yet placed in a phase ([docs/design/accessibility-route.md](docs/design/accessibility-route.md)) |

## Principles

**What the roadmap commits the project to** ([Privacy commitments](ROADMAP.md#privacy-commitments)). These describe the browser that is being built, so most of them cannot be tried yet:

- **Honest identification.** The browser names itself to websites and never poses as Chrome or Firefox.
- **No telemetry by default.** Crash reports are sent only if the person opts in.
- **No commercial pressure.** No advertising and no paid features. The default search engine will be Qwant, and a search arrangement with it is not ruled out.
- **Two protection modes,** User-friendly or Privacy first, chosen at installation.
- **Protected video is off until the person agrees,** and calls hide the person's IP addresses by default, once those features exist.
- **The first release** is in English only, and shows its terms and a privacy notice before first use. Screen-reader support does not gate it.

**How the interface should behave.** These are the principles of [docs/design/ux-direction.md](docs/design/ux-direction.md#51-principles), the direction the owner decided on 10 December 2026 ([the seven decisions](docs/design/ux-direction.md#7-decisions-for-the-owner)). The interface on `dev` is partly built, and it does not follow every principle yet; where it falls short, [docs/shell.md](docs/shell.md) says so.

- **Nothing to learn.** Where the large browsers agree, it does the same.
- **It serves the person in front of it and nobody else.** No part of the interface exists to earn, to keep, or to count.
- **Quiet.** It speaks first only when the person must decide something.
- **The interface itself sends nothing.** Only what the person asks for goes out.
- **Protection is shown in one place,** and can be switched off for one site.
- **It says what it cannot do,** in a plain sentence, not a blank page.
- **No choice is made for the person in the project's favour.** Every question has a "No" that is as easy as the "Yes".
- **Usable without a mouse and without sight.** WCAG 2.2 level AA is the measure.

## Limitations

- **It is not a browser yet.** The window of ours on `dev` has tabs, bookmarks, history, downloads, find, zoom and settings, and a page can be typed into. It has no search (text that is not an address is refused), none of a page's own dialogs (`alert`, `confirm`, file and colour pickers, the `<select>` list) and no context menus. A page that asks for a new window is ignored. There is no stop button, no private window, and no way past a certificate warning. Tab does not go through a page's own links. Most kinds of failed load cannot be told apart yet, and some settings change nothing yet. What is missing is listed in [docs/shell.md](docs/shell.md#using-it) and in the "not there" lists of its sections.
- **Nothing is blocked by default.** The content blocker is built, but no lists are shipped. The window blocks nothing unless it is started with a lists file of your own ([docs/shell.md, The content blocker](docs/shell.md#the-content-blocker-issue-248)).
- **No updates, no crash reports and no first-run screen.** They are specified and not built.
- **Nobody has used the window on a real screen.** It was tried in a virtual display on Linux, and its self-check runs in the automated checks on Linux and on Windows. A real screen, a graphics card, Wayland, a high-resolution display and Windows by hand are not tested ([docs/shell.md, Where it was tested](docs/shell.md#where-it-was-tested)).
- **The location from the system's service has not been seen working.** It is a choice in the settings, off until the person turns it on. The automated checks use a stand-in for the service; on Windows the check asks the real one, but the machine it runs on has no location service that is on ([docs/checks.md](docs/checks.md#windows-build-and-test)).
- **The only download is an unsigned test build for Windows.** Releases since 0.2.0 have a zip of the window. It has no audio or video, Windows will warn about it, and nobody has tried it on a real Windows computer. There is no installer, and nothing to download for Linux or macOS.
- **It is not all Rust yet.** JavaScript still runs on SpiderMonkey (C++), and the list of fonts on Linux, graphics and media still use C and C++ libraries ([the table below](#the-move-to-rust)).
- **JavaScript will be slower after the swap, until phase 3.** Boa has no JIT compiler. On six small test programs it took 6 to 8 times as long as SpiderMonkey with its compilers switched off, and 55 to 67 times as long as SpiderMonkey with them on, depending on how Boa was built. Those are small programs, not websites ([docs/design/boa-swap.md, 2.5](docs/design/boa-swap.md#25-the-probes)).
- **There is no sandbox that holds, and there has been no security audit.** `preck-headless` runs pages in content processes by default. `preck-shell` does not: it runs the engine in one process, so none of the rest of this point applies to it. On Linux, `--sandbox` stops a content process from opening files, making sockets and starting programs, and a broker in the first process checks most of what a content process asks of the network, storage, fonts, the clipboard, painting, canvas and WebGL. On Windows, `--sandbox` puts a content process at a low integrity level, in a job of its own and under some of Windows' policies, but it can still read the user's files and open other programs. These are test tools, not a security boundary. WebGPU and some channels of workers are not checked, the other gaps are listed in [section 6 of the broker's design](docs/design/process-broker.md#6-what-is-left), and the lockdown that the Windows design proposes cannot run the engine yet ([docs/design/process-lockdown-windows.md](docs/design/process-lockdown-windows.md)). Under the Linux lockdown a page cannot play audio or video. The roadmap requires an independent security audit before the browser is described publicly as security-first ([roadmap, Sandboxing](ROADMAP.md#sandboxing)).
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
        broker["Broker<br/>checks what a content<br/>process asks for"]
        ui --> api --> services
        broker --> services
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
    content <-->|messages| broker
```

- **Interface.** Ours is written from scratch in Iced, a native Rust toolkit that needs no browser engine. It is the window `preck-shell`, with its tabs, pages of its own and panels; the engine draws the page in software and the window copies the picture in, so that the interface can draw over the page ([docs/shell.md](docs/shell.md#how-the-page-gets-into-the-window)). `preck-headless` still reaches the engine through servoshell, Servo's test shell.
- **Engine.** Servo: layout and styling, page objects, networking, rendering. The interface drives it through Servo's embedding API.
- **Processes.** Page code runs in content processes, apart from the first process, which keeps the window, the network, storage, fonts and painting. `preck-headless` runs pages this way by default; servoshell started by hand does so only when asked, and `preck-shell` does not yet. In this mode the first process holds a broker (`preck/broker`): each content process gets channels of its own to the network, storage, fonts, painting and the rest, and the broker checks what comes through them against what the first process knows of that process. On Linux, `--sandbox` also stops a content process from opening files, making sockets or starting programs. The split and these checks are there; a confinement that holds is not ([docs/design/process-broker.md](docs/design/process-broker.md), [docs/design/process-split.md](docs/design/process-split.md), [limitations](#limitations)).
- **The JavaScript swap.** Servo's scripting code reaches the JavaScript engine through one crate of ours, `preck-js`. Built one way it passes SpiderMonkey through unchanged; built the other way it offers the same names on top of Boa. Both stay buildable until Boa passes the gate of the last milestone, and only then is SpiderMonkey removed. The plan has ten milestones. The code for the first three is on `dev`: the seam and a first slice, wrappers and memory ([check](docs/design/boa-swap/milestone-2-check.md)), and the glue that the binding generator writes for Boa ([check](docs/design/boa-swap/milestone-3-check.md)). The fourth, which makes the scripting crates build on Boa, is under way and broken into 19 issues, of which the first three are done ([docs/design/boa-swap.md](docs/design/boa-swap.md), [milestone 4](docs/design/boa-swap/milestone-4.md)). No page runs on Boa yet.

### The move to Rust

| Part | Today | Replacement | State on `dev` |
| --- | --- | --- | --- |
| JavaScript and WebAssembly | SpiderMonkey (C++) | Boa and Wasmtime | Under way: the seam, Boa and Wasmtime behind a build feature, wrappers and memory on Boa, and the glue of the binding generator. The build that puts the scripting crates on Boa is the milestone now being done, and no page runs on Boa. Pages still run on SpiderMonkey ([plan](docs/design/boa-swap.md), [milestone 4](docs/design/boa-swap/milestone-4.md)) |
| Text shaping | HarfBuzz (C++) | HarfRust | The browser shapes with HarfRust, the only shaper since issue #70; HarfBuzz is out of the tree. The two were compared on the web platform tests and the target sites before it went ([plan](docs/design/shaping-harfrust.md), [comparison](docs/design/shaping-harfrust/comparison.md)) |
| Fonts | FreeType (C), on Linux | Skrifa | Done: fonts are read (`servo-fonts`) and glyphs are drawn (WebRender) with Skrifa, and FreeType has been out of the tree and the build since issue #108, with its notice off the licence pages. Fontconfig still gives the list of fonts on Linux. Windows and macOS keep their own system backends. The same change is made for Android, OpenHarmony and FreeBSD, which we do not build ([plan](docs/design/fonts-skrifa.md)) |
| Graphics | ANGLE (C++) | wgpu, already used by Servo | Not started |
| Media | GStreamer (C) | A Rust pipeline with Symphonia and rav1d, plus system decoders | Not started. Builds of the window carry no GStreamer, so they play no audio or video, and under the Linux lockdown a content process has no media library ([docs/design/process-broker.md](docs/design/process-broker.md#8-a-media-process-454)) |

The full table, with how realistic each swap is, is in the [roadmap](ROADMAP.md#rust-swaps).

### Design documents

All of them are in the folder [docs/design/](docs/design). The main ones:

- [docs/design/boa-swap.md](docs/design/boa-swap.md): the plan for replacing SpiderMonkey with Boa. Milestones 2 to 4 have a page each, with their issues: [milestone 2](docs/design/boa-swap/milestone-2.md) (wrappers and memory; [its check](docs/design/boa-swap/milestone-2-check.md)), [milestone 3](docs/design/boa-swap/milestone-3.md) (the generator's glue; [its check](docs/design/boa-swap/milestone-3-check.md)) and [milestone 4](docs/design/boa-swap/milestone-4.md) (the scripting crates build on Boa, under way).
- [docs/design/process-split.md](docs/design/process-split.md): what Servo's several-process mode did when it was first measured, and what a sandbox needs. It is the starting point; the pages below say what was built since.
- [docs/design/process-launch.md](docs/design/process-launch.md): the crate through which every child process is started, and where a lockdown is applied.
- [docs/design/process-broker.md](docs/design/process-broker.md): the checks that the first process makes of everything a content process asks for, how each was shown to work, and what is left. It also has the design for a media process.
- [docs/design/process-lockdown-linux.md](docs/design/process-lockdown-linux.md) and [docs/design/process-lockdown-windows.md](docs/design/process-lockdown-windows.md): the test lockdown on Linux, and the pieces of a lockdown on Windows that were tried on a runner, with what is in the way of turning them all on. [docs/design/process-fonts.md](docs/design/process-fonts.md) and [docs/design/process-other-files.md](docs/design/process-other-files.md) say how fonts reach a content process through the first process, and what else a content process no longer opens.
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
- [docs/design/ux/permission-prompts.md](docs/design/ux/permission-prompts.md) and [docs/design/location.md](docs/design/location.md): the question a site's request gets, its three answers and what each remembers; and where a site's position comes from, what finding it sends, and what it recommends (a place the person picks, with the system's service as a choice).
- [docs/design/ux/broken-site.md](docs/design/ux/broken-site.md) and [docs/design/ux/crash-reports.md](docs/design/ux/crash-reports.md): the messages and pages for a site that does not work, and the report about it; and crash reports, with their own consent (not built).
- [docs/design/ux/tabs.md](docs/design/ux/tabs.md), [bookmarks.md](docs/design/ux/bookmarks.md), [history.md](docs/design/ux/history.md), [downloads.md](docs/design/ux/downloads.md) and [find-and-zoom.md](docs/design/ux/find-and-zoom.md): what the browsers do and what ours does, with rules that a test can check, for each part of the window that is built.
- [docs/design/ux/commands.md](docs/design/ux/commands.md) and [docs/design/ux/palette.md](docs/design/ux/palette.md): the one table of the window's commands and keys, and its colours and sizes in one file with a script that checks their contrast.
- [docs/design/accessibility-route.md](docs/design/accessibility-route.md) and [docs/design/accessibility-page-content.md](docs/design/accessibility-page-content.md): how a screen reader reaches the interface and the page on Windows, and what a page gives it today.
- [docs/decisions/](docs/decisions): the decision records, among them how the fork is laid out and how `dev` and `main` are used.

## Roadmap

The plan, the phases, the engine choice and the project's commitments are in [ROADMAP.md](ROADMAP.md). The websites the browser aims to work on are listed in [docs/measurements/compatibility-target-sites.csv](docs/measurements/compatibility-target-sites.csv).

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
