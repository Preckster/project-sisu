# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Probe of issue #1746: what each picture of the tab part of --check-smooth costs, and why.

Runs on a `job/` branch only; nothing of it goes into dev. `--apply` patches the tree and
builds nothing, to try the patches."""

import glob
import os
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

PARENT = "79059590f70fac30562645befd00a65e3f22dda5"
TURN = "d1d98b00e3"  # #1235
DEV = "fbfedb339791f977585d1ac770b1b67c4312ad6b"  # dev, as the pull request's branch left it
FIX = "003a7b55a51a79a7cf1f0eae17a49e5c74db118d"  # the head of the pull request
WINDOWS = os.name == "nt"
EXE = ".exe" if WINDOWS else ""
ROOT = Path.cwd()
SHELL = ROOT / "preck/shell/src"
SWITCHES = ["", "still", "noline", "nofade", "nowhole", "nofollow", "noline,nofade,nowhole,still"]


def sh(*args, **kw):
    print("+", *args, flush=True)
    subprocess.run(args, check=True, **kw)


def edit(path, old, new, count=1):
    text = path.read_text(encoding="utf-8")
    found = text.count(old)
    assert found == count, f"{path}: {found} of {old!r}"
    path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")


def renderer():
    """A copy of Iced's software renderer that says what each picture was made of."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    sources = glob.glob(str(home / "registry/src/*/iced_tiny_skia-0.14.1"))
    if not sources:
        sh("cargo", "fetch", "--locked")
        sources = glob.glob(str(home / "registry/src/*/iced_tiny_skia-0.14.1"))
    copy = ROOT / "probe_tiny_skia"
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(sources[0], copy)
    present = copy / "src/window/compositor.rs"
    edit(
        present,
        "    let physical_size = viewport.physical_size();\n\n    let mut buffer",
        "    let physical_size = viewport.physical_size();\n    let began = std::time::Instant::now();\n\n    let mut buffer",
    )
    edit(
        present,
        "    if damage.is_empty() {\n",
        """    let layers = renderer.layers().len();
    let shown = renderer
        .layers()
        .iter()
        .filter(|layer| layer.bounds.width >= 1.0 && layer.bounds.height >= 1.0)
        .count();
    let grouped = damage::group(damage.clone(), Rectangle::with_size(viewport.logical_size()));
    let area: f32 = grouped.iter().map(|region| region.area()).sum();

    if damage.is_empty() {
""",
    )
    edit(
        present,
        "    on_pre_present();\n",
        """    eprintln!(
        "PROBE present layers={layers} shown={shown} damage={} area={area:.0} us={}",
        grouped.len(),
        began.elapsed().as_micros()
    );
    on_pre_present();
""",
    )
    manifest = ROOT / "Cargo.toml"
    edit(
        manifest,
        'iced_wgpu = { path = "third_party/iced_wgpu" }\n',
        'iced_wgpu = { path = "third_party/iced_wgpu" }\niced_tiny_skia = { path = "probe_tiny_skia" }\n',
    )
    edit(manifest, "\nexclude = [", '\nexclude = ["probe_tiny_skia", ')


def inputs():
    edit(
        SHELL / "app/smooth.rs",
        "                run.drawn.get_mut().changes += 1;\n                match action {",
        '                run.drawn.get_mut().changes += 1;\n                eprintln!("PROBE input {action:?}");\n                match action {',
    )


def switches():
    lib = SHELL / "lib.rs"
    lib.write_text(
        lib.read_text(encoding="utf-8")
        + """
/// Whether a switch of the probe is set.
pub fn probe(word: &str) -> bool {
    static SET: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SET.get_or_init(|| std::env::var("PRECK_PROBE").unwrap_or_default())
        .split(',')
        .any(|set| set == word)
}
""",
        encoding="utf-8",
        newline="\n",
    )
    edit(
        SHELL / "app/view.rs",
        ".with_motion(!settings_window::reduces_motion(",
        '.with_motion(!crate::probe("still") && !settings_window::reduces_motion(',
    )
    edit(SHELL / "tab_view.rs", "    stack![cell, line].into()\n", '    if crate::probe("noline") && !has_line {\n        return cell.into();\n    }\n    stack![cell, line].into()\n')
    edit(SHELL / "tab_view.rs", "    let line: Element<'a, M> = if line {\n", "    let has_line = line;\n    let line: Element<'a, M> = if line {\n")
    edit(
        SHELL / "animate.rs",
        "    let level = match pointer {\n        Pointer::Told(level) => level,\n        Pointer::Reads => REST,\n",
        '    if crate::probe("nofade") {\n        return button.style(style).into();\n    }\n    let level = match pointer {\n        Pointer::Told(level) => level,\n        Pointer::Reads => REST,\n',
    )
    edit(
        SHELL / "animate.rs",
        "fn whole_again(renderer: &mut Renderer, bounds: Rectangle, stamp: f32) {\n",
        'fn whole_again(renderer: &mut Renderer, bounds: Rectangle, stamp: f32) {\n    if crate::probe("nowhole") {\n        return;\n    }\n',
    )
    edit(
        SHELL / "app/motion.rs",
        "    pub(super) fn follow_surfaces(&mut self) {\n",
        '    pub(super) fn follow_surfaces(&mut self) {\n        if crate::probe("nofollow") {\n            return;\n        }\n',
    )


def build(name):
    # mach looks for a servoshell beside the window, as the CI's step does.
    release = ROOT / "target/release"
    release.mkdir(parents=True, exist_ok=True)
    (release / f"servoshell{EXE}").touch()
    mach = ("cmd", "/c", "mach.bat") if WINDOWS else ("./mach",)
    sh(*mach, "build", "--release", "--media-stack", "dummy", "-p", "preck-shell")
    stash = Path(os.environ.get("OUT") or ROOT.parent) / "probe-builds" / name
    stash.mkdir(parents=True, exist_ok=True)
    for file in release.iterdir():
        if file.name == "preck-shell" or file.suffix.lower() in (".exe", ".dll"):
            shutil.copy2(file, stash)
    return stash / f"preck-shell{EXE}"


def tab_part(err):
    """The presents between the first opening of a tab and the first opening of the menu."""
    presents, inputs_seen, inside = [], 0, False
    for line in err.splitlines():
        if line.startswith("PROBE input"):
            if "Menu" in line:
                break
            inside, inputs_seen = True, inputs_seen + 1
        elif inside and line.startswith("PROBE present"):
            presents.append({k: float(v) for k, v in re.findall(r"(\w+)=(-?\d+)", line)})
    return inputs_seen, presents


def figures(out):
    part = out.split("opening and closing a tab", 1)[-1].split("opening and closing the menu", 1)
    second = re.search(r"pictures shown a second: ([\d.]+)", part[0])
    drawing = re.search(r"the window's drawing ([\d.]+) ms", part[0])
    menu = re.search(r"pictures shown a second: ([\d.]+)", part[-1])
    return [found.group(1) if found else "-" for found in (second, drawing, menu)]


def main():
    results = Path(os.environ["JOB_RESULTS"])
    stashed = Path(os.environ.get("OUT") or ROOT.parent) / "probe-builds"
    # --fix builds the tree as it is, and compares it with the stashed parent and dev.
    fix = "--fix" in sys.argv
    # --compare builds the three commits here, one after the other, and measures them in turns.
    compare = "--compare" in sys.argv or WINDOWS  # a job on GitHub passes no arguments
    measure = fix or "--measure" in sys.argv
    names = ((("parent", "dev") if fix else ("parent", "turn", "dev")) if measure else ())
    builds = {name: stashed / name / f"preck-shell{EXE}" for name in names}
    if not WINDOWS:
        sh("sh", "-c", "command -v xvfb-run && command -v Xvfb")
    if compare:
        wanted = (("parent", PARENT), ("dev", DEV), ("fix", FIX))
    elif measure:
        wanted = ()
    else:
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        wanted = (("parent", PARENT), ("turn", TURN), ("dev", head))
    for name, commit in wanted:
        if subprocess.run(["git", "cat-file", "-e", commit]).returncode:
            sh("git", "fetch", "--depth", "1", "origin", commit)
        sh("git", "checkout", "-f", commit)
        renderer()
        inputs()
        if name == "dev" and not compare:
            switches()
        builds[name] = build(name)
    cases = [("parent", ""), ("turn", "")] + [("dev", switch) for switch in SWITCHES]
    if fix:
        renderer()
        inputs()
        builds["fix"] = build("fix")
    if fix or compare:
        cases = [("parent", ""), ("dev", ""), ("fix", "")]
    table = ["round size build switch exit tab draw_ms menu inputs presents layers shown damage area_k present_ms drawn drawn_area_k drawn_ms sum_ms".split()]
    for turn in (1, 2, 3, 4, 5):
        for size in ("1100x800", "1920x1080", "3840x2160"):
            for name, switch in cases:
                run = subprocess.run(
                    ([] if WINDOWS else ["xvfb-run", "-a", "-s", "-screen 0 3840x2400x24"])
                    + [str(builds[name]), "--check-smooth", "--software", "--size", size],
                    capture_output=True,
                    timeout=300,
                    env={**os.environ, "PRECK_PROBE": switch},
                )
                out = run.stdout.decode("utf-8", "replace")
                err = run.stderr.decode("utf-8", "replace")
                label = f"{size}-{name}-{switch.replace(',', '+') or 'base'}-{turn}"
                (results / f"{label}.txt").write_text(out + "\n" + err, encoding="utf-8")
                count, presents = tab_part(err)

                def median(key, over):
                    return f"{statistics.median(p[key] for p in presents) / over:.1f}" if presents else "-"

                second, drawing, menu = figures(out)
                row = [turn, size, name, switch or "base", run.returncode, second, drawing, menu, count,
                       len(presents), median("layers", 1), median("shown", 1), median("damage", 1),
                       median("area", 1000), median("us", 1000)]
                # A picture with nothing damaged costs next to nothing and hides the others.
                drawn = [p for p in presents if p["damage"] > 0]
                row += [len(drawn)] + [
                    f"{statistics.median(p[key] for p in drawn) / 1000:.1f}" if drawn else "-" for key in ("area", "us")
                ] + [f"{sum(p['us'] for p in presents) / 1000:.0f}"]
                table.append([str(cell) for cell in row])
                print("\t".join(table[-1]), flush=True)
    text = "\n".join("\t".join(row) for row in table)
    (results / ("runs-fix.tsv" if fix else "runs.tsv")).write_text(text + "\n", encoding="utf-8")
    (results / "summary.md").write_text(f"```\n{text}\n```\n", encoding="utf-8")


if __name__ == "__main__":
    if "--apply" in sys.argv:
        renderer()
        inputs()
        if "--parent" not in sys.argv:
            switches()
    else:
        main()
