#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The frozen benchmark of issue #561: how fast the scripts of the heavy sites run.

Usage: bench.py freeze OUT_DIR SITES_CSV [--jobs N]
       bench.py run    OUT_DIR SITES_CSV --label NAME [--runs N] [--count-runs N] [--configs a,b,c]
                       [--sites 001,002] [--jobs N] [--timed-jobs N] [--no-kernels] [--first-only]
                       [--keep-profiles DIR] [--builds before=PATH,after=PATH]
       bench.py report FILE [BASELINE_FILE]

`docs/design/boa-speed.md` says what the figures mean. OUT_DIR holds the recording that
`../boa-vs-spidermonkey/record_sites.py` made (`scripts/<position>/<NNN>.js`); it is never committed.

`freeze` runs every recorded site once on each configuration and writes `frozen.tsv` next to this
file: the sites that take over a second on Boa, and for each of their scripts its size, its SHA-256
sum, and how it ended on each configuration. It is run once, and again only for a new recording,
which needs a new baseline.

`run` is the one command. It refuses scripts that are not those of `frozen.tsv`. For each run, site and
configuration it starts one process for a first visit and then another for a later visit, and at the
end one for the six kernels. It writes `results/<label>.tsv` next to this file and prints the report.
First come the N timed runs, `--timed-jobs` processes at a time (default 4: one at a time takes hours),
then the counted runs under Callgrind, `--jobs` at a time, because a count does not depend on what else
the machine does. The kernels run one at a time.

`--builds` compares builds of Boa with each other: every site runs on each of them in turn before the next
site starts, so that a busy hour of the machine falls on all of them. The first one is the "before".

What is added up: the steps that `frozen.tsv` marks as counted, which are those that ran to their end on
all three configurations when the list was frozen. All other steps run too, because later scripts
can depend on them, and are not counted. A step that every configuration stopped at its limit when the
list was frozen (a loop that waits for a real page) gets a twentieth of the limit, so that the run does
not wait for it; it is not counted in any case. A counted step that now ends differently is printed, and
the command fails. A site where that happened, or whose process did not reach its end, is taken out of every
row of the report and named below it: a program that stops early must not look like a fast one.

Three figures: milliseconds of processor time (all threads of the process), which is the one to compare
because the machine is shared; milliseconds on the clock, which is what a user waits for and which other
programs make longer; and instructions executed during the counted steps, which nothing else on the machine
changes. Callgrind counts them (the build
machine is a virtual machine without the processor's own counters): `preck-js-measure --count NAME` runs
a counted step inside the function `counted_step`, and Callgrind collects inside that function only.
`--keep-profiles DIR` keeps Callgrind's files, which say in which functions the instructions were
(`profile.py` reads them).

Environment: PJM_BOA and PJM_SPIDERMONKEY name the two builds of `preck-js-measure`, VALGRIND the program
(default `valgrind`).
"""

import collections
import concurrent.futures
import csv
import hashlib
import os
import re
import statistics
import subprocess
import sys
import tempfile
from typing import NamedTuple

HERE = os.path.dirname(os.path.abspath(__file__))
OLD = os.path.join(HERE, "../boa-vs-spidermonkey")
SHIM = os.path.join(OLD, "shim.js")
PRINT = os.path.join(OLD, "print.js")
KERNELS = os.path.join(HERE, "../../design/boa-swap/probe/bench/kernels.js")
FROZEN = os.path.join(HERE, "frozen.tsv")
CONFIGS = {
    "boa": ("PJM_BOA", []),
    "sm-nojit": ("PJM_SPIDERMONKEY", ["--no-jit"]),
    "sm-jit": ("PJM_SPIDERMONKEY", []),
}
PROCESS_LIMIT = 180  # seconds for one site in one process
MEMORY_LIMIT = 7_000_000  # kB of address space for Boa, as in the measurement of issue #496
HEAVY_MS = 1000.0
COUNT_SLOWDOWN = 60  # how many times longer a process may take under Callgrind
KERNEL_LINE = re.compile(r"^BENCH (.+?) (\d+) ms(?: checksum (.*))?$")


# Builds of Boa that `--builds` names. Each is held against the frozen outcomes of `boa`.
BUILDS: dict[str, str] = {}


class Step(NamedTuple):
    outcome: str
    ms: float
    parse_ms: float
    cpu_ms: float


class Done(NamedTuple):
    status: str
    steps: dict[str, Step]
    instructions: int
    printed: list[str]


def frozen_column(config: str) -> str:
    """The column of `frozen.tsv` that says how the steps ended on `config`."""
    return "boa" if config in BUILDS else config


def execute(config: str, arguments: list[str], counted: list[str] | None = None, profile: str | None = None) -> Done:
    """One process of one engine. With `counted` it runs under Callgrind, which counts those steps."""
    if config in BUILDS:
        command = [BUILDS[config]]
    else:
        variable, extra = CONFIGS[config]
        command = [os.environ[variable], *extra]
    limit, counts = PROCESS_LIMIT, ""
    with tempfile.TemporaryDirectory() as folder:
        if counted is not None:
            limit = PROCESS_LIMIT * COUNT_SLOWDOWN
            counts = profile or f"{folder}/counts"
            for name in counted:
                arguments = ["--count", name, *arguments]
            command = [
                os.environ.get("VALGRIND", "valgrind"), "--tool=callgrind", "--toggle-collect=*counted_step*",
                f"--callgrind-out-file={counts}", *command, "--abort-ms", str(10_000 * COUNT_SLOWDOWN),
            ]  # fmt: skip
        elif frozen_column(config) == "boa":
            command = ["sh", "-c", f'ulimit -v {MEMORY_LIMIT}; exec "$@"', "sh", *command]
        status, text = "ok", ""
        try:
            done = subprocess.run(
                [*command, *arguments], capture_output=True, text=True, errors="replace", timeout=limit
            )
            text = done.stdout
            if done.returncode != 0:
                status = "failed"
                last = (done.stderr.strip().splitlines() or ["no message"])[-1]
                print(
                    f"bench.py: {config} ended with status {done.returncode}: {last[:200]}", file=sys.stderr, flush=True
                )
        except subprocess.TimeoutExpired as error:
            status = "killed"
            text = error.stdout.decode(errors="replace") if isinstance(error.stdout, bytes) else (error.stdout or "")
        instructions = 0
        if counts and os.path.exists(counts):
            with open(counts, encoding="utf-8", errors="replace") as handle:
                for line in handle:
                    if line.startswith(("summary:", "totals:")):
                        instructions = max(instructions, int(line.split()[1]))
    steps, printed = {}, []
    for line in text.splitlines():
        fields = line.split("\t")
        if fields[0] == "RESULT" and len(fields) >= 5:
            parse, cpu = (0.0 if len(fields) <= at or fields[at] == "-" else float(fields[at]) for at in (4, 6))
            steps[fields[1]] = Step(fields[2], float(fields[3]), parse, cpu)
        elif fields[0] == "PRINT":
            printed.append(line.split("\t", 1)[1])
    return Done(status, steps, instructions, printed)


def short_arguments(steps: dict[str, dict[str, str]]) -> list[str]:
    """The options that stop sooner what every configuration stopped when the list was frozen."""
    names = [name for name, row in steps.items() if all(row[config] == "aborted" for config in CONFIGS)]
    return [argument for name in names for argument in ("--short", name)]


def site_arguments(out: str, position: str, site: str) -> list[str]:
    folder = f"{out}/scripts/{position}"
    prelude = f"{folder}/site.js"
    text = f"globalThis.__site = 'https://{site}/';\n"
    if not os.path.exists(prelude):
        with open(prelude, "w", encoding="utf-8") as handle:
            handle.write(text)
    files = sorted(name for name in os.listdir(folder) if name.endswith(".js") and name != "site.js")
    return ["--prelude", prelude, "--prelude", SHIM, "--after", "__drain()", *(f"{folder}/{name}" for name in files)]


def read_sites(sites_csv: str) -> dict[str, str]:
    with open(sites_csv, newline="", encoding="utf-8") as handle:
        return {row["position"].zfill(3): row["site"] for row in csv.DictReader(handle)}


def digest(path: str) -> tuple[int, str]:
    with open(path, "rb") as handle:
        data = handle.read()
    return len(data), hashlib.sha256(data).hexdigest()


def freeze(out: str, sites: dict[str, str], jobs: int) -> None:
    positions = [position for position in sorted(sites) if os.path.isdir(f"{out}/scripts/{position}")]
    results: dict[tuple[str, str], Done] = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = {
            (position, config): pool.submit(execute, config, site_arguments(out, position, sites[position]))
            for position in positions
            for config in CONFIGS
        }
        for key, future in futures.items():
            results[key] = future.result()
    rows, heavy, light, stopped = [], [], [], []
    for position in positions:
        done = {config: results[position, config] for config in CONFIGS}
        if any(d.status != "ok" for d in done.values()):
            stopped.append(position + ":" + "/".join(d.status for d in done.values()))
            continue
        names = list(done["boa"].steps)
        counted = [n for n in names if all(d.steps[n].outcome == "ok" for d in done.values())]
        total = sum(done["boa"].steps[name].ms for name in counted)
        if total <= HEAVY_MS:
            light.append(position)
            continue
        heavy.append(position)
        for name in names:
            path = f"{out}/scripts/{position}/{name}"
            size, checksum = digest(path) if name != "after" else (0, "-")
            outcomes = [done[config].steps[name].outcome for config in CONFIGS]
            rows.append([position, name, str(size), checksum, *outcomes, str(int(name in counted))])
    with open(FROZEN, "w", encoding="utf-8") as handle:
        handle.write("\t".join(["position", "step", "bytes", "sha256", *CONFIGS, "counted"]) + "\n")
        handle.writelines("\t".join(row) + "\n" for row in rows)
    print(f"{len(positions)} sites recorded: {len(heavy)} heavy, {len(light)} not, {len(stopped)} did not finish")
    print("did not finish (boa/sm-nojit/sm-jit):", " ".join(stopped))


def read_frozen(out: str, only: list[str]) -> dict[str, dict[str, dict[str, str]]]:
    """position -> step -> row, of the sites in `only` or of all; stops if a script is not the frozen one."""
    frozen: dict[str, dict[str, dict[str, str]]] = collections.defaultdict(dict)
    with open(FROZEN, newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            if not only or row["position"] in only:
                frozen[row["position"]][row["step"]] = row
    wrong = []
    for position, steps in frozen.items():
        for name, row in steps.items():
            path = f"{out}/scripts/{position}/{name}"
            if name != "after" and (not os.path.exists(path) or digest(path)[1] != row["sha256"]):
                wrong.append(f"{position}/{name}")
    if wrong:
        sys.exit(f"bench.py: {len(wrong)} scripts are not the frozen ones, for example {wrong[0]}")
    return frozen


def run(out: str, sites: dict[str, str], label: str, runs: int, count_runs: int, configs: list[str],
        only: list[str], jobs: int, timed_jobs: int, kernels: bool, profiles: str, visits: list[str]) -> bool:  # fmt: skip
    frozen = read_frozen(out, only)
    positions = sorted(frozen)
    os.makedirs(f"{HERE}/results", exist_ok=True)
    path = f"{HERE}/results/{label}.tsv"
    changed: set[str] = set()

    def visit(kind: str, number: int, position: str, config: str) -> list[str]:
        """The two visits of one site; `kind` is `time` or `count`."""
        rows = []
        counted = [name for name, row in frozen[position].items() if row["counted"] == "1"]
        arguments = short_arguments(frozen[position]) + site_arguments(out, position, sites[position])
        for measure in visits:
            profile = f"{profiles}/{config}-{position}-{measure}.callgrind" if profiles and number == 1 else None
            done = execute(config, arguments, counted if kind == "count" else None, profile)
            for name, row in frozen[position].items():
                now = done.steps[name].outcome if name in done.steps else done.status
                # Callgrind makes everything slower, so a limit of time can be met there and not here.
                was = row[frozen_column(config)]
                if now != was and (kind == "time" or row["counted"] == "1"):
                    changed.add(f"{kind} {config} {position}/{name}: was {was}, is {now}")
            steps = [done.steps[name] for name in counted if name in done.steps]
            ms, parse = sum(step.ms for step in steps), sum(step.parse_ms for step in steps)
            cpu = sum(step.cpu_ms for step in steps)
            whole = int(
                all(
                    name in done.steps and done.steps[name].outcome == frozen[position][name][frozen_column(config)]
                    for name in counted
                )
            )
            figures = f"{ms:.3f}\t{parse:.3f}\t{cpu:.3f}\t" if kind == "time" else f"\t\t\t{done.instructions}"
            rows.append(f"{kind}\t{number}\t{config}\t{measure}\t{position}\t{figures}\t{whole}\n")
        return rows

    def kernel(kind: str, number: int, config: str) -> list[str]:
        arguments = ["--prelude", PRINT, "--after", "__flush()", KERNELS]
        done = execute(config, arguments, ["kernels.js"] if kind == "count" else None)
        if kind == "count":
            return [f"count\t{number}\t{config}\tkernels\ttotal\t\t\t\t{done.instructions}\t1\n"]
        matches = [match for line in done.printed if (match := KERNEL_LINE.match(line))]
        # The kernels time themselves; the processor time is that of the whole file, in the line of the total.
        cpu = f"{done.steps['kernels.js'].cpu_ms:.3f}" if "kernels.js" in done.steps else ""
        return [
            f"time\t{number}\t{config}\tkernels\t{match[1]}\t{match[2]}\t0\t{cpu if match[1] == 'total' else ''}\t\t1\n"
            for match in matches
        ]

    if profiles:
        os.makedirs(profiles, exist_ok=True)
    work = [(position, config) for position in positions for config in configs]
    with open(path, "w", encoding="utf-8") as results:
        results.write("kind\trun\tconfig\tmeasure\tname\tms\tparse_ms\tcpu_ms\tinstructions\twhole\n")
        for number in range(1, runs + 1):
            with concurrent.futures.ThreadPoolExecutor(max_workers=timed_jobs) as pool:
                for future in [pool.submit(visit, "time", number, *item) for item in work]:
                    results.writelines(future.result())
            for config in configs if kernels else []:
                results.writelines(kernel("time", number, config))
            results.flush()
            print(f"timed run {number} of {runs} done", flush=True)
        for number in range(1, count_runs + 1):
            with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
                pending = [pool.submit(visit, "count", number, *item) for item in work]
                pending += [pool.submit(kernel, "count", number, config) for config in configs if kernels]
                for future in pending:
                    results.writelines(future.result())
            results.flush()
            print(f"counted run {number} of {count_runs} done", flush=True)
    report(path, None)
    groups: dict[tuple[str, str], list[str]] = collections.defaultdict(list)
    for line in sorted(changed):
        place, how = line.split(": ", 1)
        site, step = place.rsplit("/", 1)
        groups[site, how].append(step)
    for (site, how), steps in groups.items():
        print(f"CHANGED {site}: {len(steps)} steps, the first {steps[0]}: {how}")
    return not changed


def sites_of(path: str) -> tuple[dict[str, set[str]], set[str]]:
    """The sites that every configuration has, for each measure, and those that one of them did not finish."""
    seen: dict[tuple[str, str], set[str]] = collections.defaultdict(set)
    broken = set()
    with open(path, newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            seen[row["measure"], row["config"]].add(row["name"])
            if row["whole"] == "0":
                broken.add(row["name"])
    common: dict[str, set[str]] = {}
    for (measure, _), names in seen.items():
        common[measure] = common.get(measure, names) & names
    return common, broken


def totals(path: str, wanted: dict[str, set[str]]) -> dict[tuple[str, str], list[list[float]]]:
    """(measure, config) -> for each run the sums over the sites in `wanted`: ms, parse_ms, cpu_ms, instructions."""
    sums: dict[tuple[str, str], dict[tuple[str, str], list[float]]] = collections.defaultdict(dict)
    with open(path, newline="", encoding="utf-8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            if row["name"] not in wanted.get(row["measure"], set()):
                continue
            if row["measure"] == "kernels" and row["name"] != "total":
                continue
            entry = sums[row["measure"], row["config"]].setdefault((row["kind"], row["run"]), [0.0] * 4)
            for index, column in enumerate(("ms", "parse_ms", "cpu_ms", "instructions")):
                entry[index] += float(row[column] or 0)
    return {
        key: [
            [entry[index] for (kind, _), entry in by_run.items() if kind == figure]
            for index, figure in enumerate(("time", "time", "time", "count"))
        ]
        for key, by_run in sums.items()
    }


def report(path: str, baseline: str | None) -> None:
    common, broken = sites_of(path)
    if baseline:
        # Against a baseline only what both have is added up, so that a run of ten sites can be compared too.
        old_common, old_broken = sites_of(baseline)
        common = {measure: names & old_common.get(measure, set()) for measure, names in common.items()}
        broken |= old_broken
    common = {measure: names - broken for measure, names in common.items()}
    now = totals(path, common)
    before = totals(baseline, common) if baseline else {}
    present = list(dict.fromkeys(config for _, config in now))
    builds = [config for config in present if config not in CONFIGS]
    heads = ["Measure", "Configuration", "Processor ms, median (smallest to largest)", "Clock ms", "of it parse"]
    heads += ["Instructions, millions"]
    # With a baseline: against the same configuration there. With `--builds`: against the first build.
    heads += ["Times less processor time", "Times fewer instructions"] if before or builds else []
    print("| " + " | ".join(heads) + " |")
    print("| --- | --- |" + " ---: |" * (len(heads) - 2))

    def ratio(old: list[float], new: list[float]) -> str:
        return f"{statistics.median(old) / statistics.median(new):.2f}" if old and new and all(new) else "-"

    for measure in ("first", "later", "kernels"):
        for config in present:
            if (measure, config) not in now:
                continue
            ms, parse, cpu, count = now[measure, config]
            cells = [measure, config, "-", "-", "-", "-"]
            if ms:
                cells[2] = f"{statistics.median(cpu):,.0f} ({min(cpu):,.0f} to {max(cpu):,.0f})"
                cells[3] = f"{statistics.median(ms):,.0f}"
                cells[4] = f"{statistics.median(parse):,.0f}"
            if count:
                cells[5] = f"{statistics.median(count) / 1e6:,.0f}"
                if len(count) > 1:
                    cells[5] += f" ({min(count) / 1e6:,.0f} to {max(count) / 1e6:,.0f})"
            if before or builds:
                old = before.get((measure, config)) if before else now.get((measure, builds[0]))
                _, _, old_cpu, old_count = old or [[], [], [], []]
                cells += [ratio(old_cpu, cpu), ratio(old_count, count)]
            print("| " + " | ".join(cells) + " |")
    print(f"\nAdded up over {len(common.get('first', []))} sites.", end="")
    print(
        f" Left out of every row, because one configuration did not finish them: {' '.join(sorted(broken))}."
        if broken
        else ""
    )


def option(args: list[str], flag: str, default: str) -> str:
    if flag not in args:
        return default
    index = args.index(flag)
    value = args[index + 1]
    del args[index : index + 2]
    return value


def main() -> None:
    args = sys.argv[1:]
    jobs = int(option(args, "--jobs", "1"))
    timed_jobs = int(option(args, "--timed-jobs", "4"))
    runs = int(option(args, "--runs", "5"))
    count_runs = int(option(args, "--count-runs", "1"))
    profiles = option(args, "--keep-profiles", "")
    label = option(args, "--label", "")
    BUILDS.update(entry.split("=", 1) for entry in option(args, "--builds", "").split(",") if entry)
    configs = option(args, "--configs", ",".join(BUILDS or CONFIGS)).split(",")
    only = [position for position in option(args, "--sites", "").split(",") if position]
    kernels = "--no-kernels" not in args
    visits = ["first"] if "--first-only" in args else ["first", "later"]
    args = [argument for argument in args if argument not in ("--no-kernels", "--first-only")]
    if len(args) in (2, 3) and args[0] == "report":
        report(args[1], args[2] if len(args) == 3 else None)
    elif len(args) == 3 and args[0] == "freeze":
        freeze(os.path.abspath(args[1]), read_sites(args[2]), jobs)
    elif len(args) == 3 and args[0] == "run" and label:
        if not run(os.path.abspath(args[1]), read_sites(args[2]), label, runs, count_runs, configs, only, jobs, timed_jobs,
                   kernels, profiles, visits):  # fmt: skip
            sys.exit(1)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
