# Building

This page says how to build the engine and its test shell, servoshell, from this repository, and what a build costs in time, disk space and memory.

The engine here is still Servo's, unchanged (see the [README](../README.md)). It is built the way Servo is built: with `mach`, the Python program at the root of the tree. The steps are Servo's own,[1][2] written out in full, with what we found when we followed them.

| Platform | State |
| --- | --- |
| Linux, x86-64 | **Tested.** The steps under [Linux](#linux) were followed from nothing on a fresh installation of Debian 13 on 9 December 2026. servoshell built and rendered a test page. |
| Windows, x86-64 | **Not tested by us.** [Windows](#windows) records what Servo's instructions require and what is known to work. Windows is the first platform the browser is aimed at; building it in automated checks is the work of [issue #16](https://github.com/Preckster/project-sisu/issues/16). |
| Anything else | Not tested by us. Servo's instructions for macOS, Android and other systems are in the Servo Book.[1] |

## Linux

### What you need

- **An x86-64 machine running Linux.** We tested Debian 13 and nothing else. At the commits we built, `./mach bootstrap` installs the system packages itself on Debian, Ubuntu and Raspbian (with `apt-get`), on Fedora and CentOS (with `dnf`) and on Void Linux (with `xbps-install`).[3] On any other distribution, install the packages by hand from the lists in the Servo Book.[2]
- **An account that may use `sudo`.** One step installs system packages.
- **A network connection.** The steps download from GitHub, crates.io, the servers of Rust and of uv, and your distribution's package mirror.
- **About 35 GB of free disk space.** The steps below added 31 GB to a fresh system.
- **Memory to match the number of compiler jobs.** With 8 jobs at once, the build's processes needed 7 GiB at the peak. We measured that under a limit of 12 GiB. The figures are under [What a build costs](#what-a-build-costs).

No display and no graphics card are needed to build, or to render a page to an image file.

### Steps

The commands are for Debian and Ubuntu. On another distribution, only step 1 differs: install `curl` and `git` with its package manager.

1. Install `curl` and `git`.

   ```sh
   sudo apt-get update
   sudo apt-get install -y curl git
   ```

2. Install `uv`, which `mach` uses to fetch the right Python and its packages.

   ```sh
   curl -LsSf https://astral.sh/uv/install.sh | sh
   ```

3. Install `rustup`, which fetches the Rust toolchain. The `-y` at the end accepts the installer's defaults without asking.

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   ```

4. Make both available in the shell you are using. Opening a new terminal does the same.

   ```sh
   . "$HOME/.local/bin/env"
   . "$HOME/.cargo/env"
   ```

5. Clone the repository. `--filter=blob:none` downloads the full history but leaves the contents of old files on the server until they are needed.

   ```sh
   git clone --filter=blob:none https://github.com/Preckster/project-sisu.git
   cd project-sisu
   ```

6. Install everything else the build needs. `--yes` answers the package manager's questions; leave it out to be asked. You may be asked for your `sudo` password.

   ```sh
   ./mach bootstrap --yes
   ```

7. Build servoshell.

   ```sh
   ./mach build
   ```

   The build ends with `Succeeded` and the time it took. The program is `target/debug/servoshell`.

8. Check the result: render a small page to an image, without opening a window.

   ```sh
   printf '%s\n' '<!DOCTYPE html><title>Build check</title><h1 style="color: green">It works</h1><p id="p">The script did not run.</p><script>document.getElementById("p").textContent = "The script ran: 6 x 7 = " + 6 * 7;</script>' > /tmp/build-check.html
   ./mach run -d -- --headless --exit --output /tmp/build-check.png file:///tmp/build-check.html
   ```

   `/tmp/build-check.png` must show a green heading, "It works", and below it the line "The script ran: 6 x 7 = 42".

### What the steps do

- **Step 3** installs the newest stable Rust as well. The build does not use it: `rust-toolchain.toml` pins the version the tree needs (1.99.1 at the commits we built), and step 6 fetches that one.
- **Step 5** gives you the repository's default branch.
- **Step 6** does three things: it installs the system packages listed in [`python/servo/platform/linux_packages/`](../python/servo/platform/linux_packages) with the distribution's package manager, it installs the pinned Rust toolchain, and it installs the tools `cargo-binstall`, `cargo-nextest`, `taplo`, `cargo-deny` and Servo's linter `crown` into `~/.cargo/bin`.
- On Debian 13, step 6 says that it is skipping `libgstreamer-plugins-good1.0-dev` and `libfreetype6-dev`, "as they don't exist in this OS version". The build succeeds all the same. The FreeType headers come from the package `libfreetype-dev`, which Debian 13 installs as a dependency of two of the others.
- **Step 7** makes a debug build, which is `mach`'s choice when no other is named: not optimised, with debug information. It runs as many compiler jobs at once as the machine has processor threads. It does not compile SpiderMonkey, the JavaScript engine; the build downloads it ready-made.
- **Step 8** uses `./mach run -d`, which starts the debug build. Everything after the lone `--` goes to servoshell. `--headless` draws without a window, `--output` writes the page to an image file, and `--exit` ends the program once the page has loaded. In the check of this page, which was not run from a desktop session, it also printed `error: XDG_RUNTIME_DIR is invalid or not set in the environment.` The image was written correctly all the same.

### If the build runs out of memory

Give `mach` a smaller number of jobs, for example `./mach build -j 4`. The figures below were measured with 8. We have not measured other numbers.

### Not covered here

- **The style checks** that every pull request must pass are in [checks.md](checks.md).
- **Optimised builds** (`./mach build --release`) and **the tests** (`./mach test-unit`, `./mach test-wpt`) are described in the Servo Book.[1] We have not run them in this repository yet, and this page gives no figures for them.

## What a build costs

All figures are for a debug build with 8 jobs, measured on 9 December 2026.

**The machine.** A fresh, minimal installation of Debian 13 with no display and no graphics card, limited to 8 processor threads, 12 GiB of memory and 4 GiB of swap. The processor is an AMD Ryzen 7 5800X (8 cores, 16 threads), which was doing other work at the same time. Its storage compresses files, so the disk figures below are the sizes of the files themselves (`du --apparent-size`), not the space they took on that disk.

**The commits.** Two builds were made, each from a fresh clone and each in its own fresh installation:

| | Commit | What it was |
| --- | --- | --- |
| Baseline build | `c3d7023`, the tip of `main` at the time | The first build, made by following Servo's instructions.[2] |
| Check of this page | `87fd0ea`, the tip of `main` and of the default branch at the time | A second build, made by a script that took the command blocks of steps 1 to 8 out of this file and ran them unchanged, as an ordinary user with `sudo`, on a system that had none of the tools. |

Neither commit changes the engine. `c3d7023` is Servo at `5118b4a`, the commit this repository was forked at, plus three commits of ours that add or replace documents and add one data file. `87fd0ea` is three commits later: they remove Servo's `.github/` directory and pull request template, add our own three check workflows and their documentation, and empty one list in `servo-tidy.toml`, the settings of the style check.

**Time.**

| Step | Baseline build (`c3d7023`) | Check of this page (`87fd0ea`) |
| --- | --- | --- |
| 1 to 4: `curl`, `git`, `uv`, `rustup` | not timed | 12 s |
| 5: clone | 1 min 22 s | 1 min 20 s |
| 6: `./mach bootstrap --yes` | 5 min 23 s | 3 min 51 s |
| 7: `./mach build` | 5 min 58 s | 4 min 56 s |
| 8: render the test page | 1 s | 1 s |
| **All eight steps** | | **10 min 20 s** |

Steps 1 to 6 download a great deal, so their times depend on the connection. Step 7 compiled 838 crates in both builds. In the baseline build it used 28 minutes of processor time.

**Memory**, during step 7:

| | Baseline build | Check of this page |
| --- | --- | --- |
| Peak memory of all the build's processes together, without the file cache | 6.9 GiB | 6.8 GiB |
| Processes stopped for lack of memory | none | none |

The first row is what has to fit in memory and swap. It was read every two seconds, so a shorter peak may have been missed. With the file cache counted as well, use reached the 12 GiB limit in both builds; the system gives the cache back when programs need the memory.

**Disk**, after step 8 of the check of this page:

| | Size |
| --- | --- |
| The clone: the working tree | 0.7 GiB |
| The clone: `.git` | 0.4 GiB |
| `target/`, the build output | 18.8 GiB |
| of which `target/debug/servoshell` alone | 2.1 GiB |
| `.venv/`, the Python environment that `mach` makes | 0.2 GiB |
| `~/.rustup`, the two Rust toolchains | 3.5 GiB |
| `~/.cargo`, the downloaded crates and the tools | 1.4 GiB |
| `~/.cache` and `~/.local`, `uv` and the Python it fetched | 0.4 GiB |
| The 836 system packages that steps 1 and 6 installed | 3.0 GiB |
| **Everything the eight steps added to the disk** | **28.9 GiB (31.0 GB)** |

The last row was measured on the whole disk, before step 1 and after step 8. It is a little more than the sum of the rows above it, because it also counts the package manager's own files.

**Phase 0.** The roadmap's figures for Servo's source code were measured at `0ed16f7`, which is 22 commits before `5118b4a`. Phase 0 counted the source and did not build it, so it left no build figures to compare these with. These are the first.

## Windows

**We have not built this repository on Windows.** Nothing in this section was tried by us. It records what Servo requires at the commits we built, read from the Servo Book[4] and from the tree, and what Servo's own checks show.

### What Servo's instructions require

1. Install `uv` and `rustup`. In `rustup`'s installer, choose "Quick install via the Visual Studio Community installer".
2. Make sure `winget` is present. The Servo Book says that it should already be there on Windows 10 from version 1809 and on Windows 11.
3. In the Visual Studio Installer, have these components installed:
   - Windows 10 or 11 SDK, version 10.0.19041.0 or newer
   - MSVC v143, the Visual Studio 2022 C++ x64/x86 build tools, latest version
   - C++ ATL for the latest v143 build tools (x86 and x64)
4. Open a new shell, so that `cargo` is found.
5. In the clone, run `.\mach bootstrap`, then `.\mach build`.

At the commits we built, `.\mach bootstrap` on Windows does the following, according to [`python/servo/platform/windows.py`](../python/servo/platform/windows.py):

- It installs CMake, LLVM, Ninja and the WiX command line tools (version 7.0.0.0) with `winget`, and adds LLVM to the user's `PATH`.
- It downloads `moztools` 4.0 and GStreamer 1.22.8 from Servo's `servo-build-deps` releases into `target\dependencies`. The GStreamer installers ask for administrator rights.

[`.cargo/config.toml`](../.cargo/config.toml) makes Windows builds link with `lld-link.exe` and compile C and C++ with `clang-cl.exe`. Both come with LLVM.

The Servo Book lists problems people have met on Windows, with their fixes: a clone on a case-sensitive file system, a 32-bit `rustup` host, short (8.3) file names switched off, and Visual Studio build tools that are not the latest.[4]

### What is known to work

Servo's own checks built Servo for Windows at `5118b4a`, the commit this repository was forked at, on 9 December 2026. Three jobs named "Windows Build" succeeded, with the profiles `checked-release` (twice) and `production`. Each ran `.\mach build --use-crown --locked --profile <profile>` and then `.\mach smoketest`, and one also ran the unit tests.[5] Going by the labels of the jobs and by Servo's workflow file, they ran on Servo's own build machines, from an image named `servo-windows10` that is prepared in advance. They do not show that the steps above work on a freshly installed Windows.

Our tree differs from `5118b4a` only in documents, one data file, the workflow files under `.github/`, one list in the settings of the style check, and the removal of Servo's pull request template, so we expect the same result. We have not checked it.

### What is not known

- Whether the steps above, followed from nothing on a clean Windows 10 or 11, give a working build of this repository.
- Build time, disk space and memory on Windows.
- Whether the debug profile, which this page uses on Linux, builds on Windows. Servo's checks built `checked-release` and `production`.

[Issue #16](https://github.com/Preckster/project-sisu/issues/16) is where a Windows build is first made in this repository. When it is, this section should be replaced with tested steps and measured figures.

## Sources

- [1] https://book.servo.org/building/building.html — The Servo Book: Building
- [2] https://book.servo.org/building/linux.html — The Servo Book: Building for Linux
- [3] [`python/servo/platform/linux.py`](../python/servo/platform/linux.py) — what `./mach bootstrap` does on each distribution
- [4] https://book.servo.org/building/windows.html — The Servo Book: Building for Windows
- [5] https://github.com/servo/servo/actions/runs/48297877970/job/148283962713, https://github.com/servo/servo/actions/runs/48306137123/job/148311267648 and https://github.com/servo/servo/actions/runs/48306137123/job/148311289687 — Servo's three "Windows Build" jobs for `5118b4a`
