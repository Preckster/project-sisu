# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Says whether a run of the checks needs the builds (issue #566, docs/checks.md, "Documents only").

Usage:
    python3 etc/ci/builds_needed.py decide      in the first job of the build workflows
    python3 etc/ci/builds_needed.py check       in the Style check
    python3 etc/ci/builds_needed.py --self-test

`decide` reads GITHUB_EVENT_NAME, BASE_REF and HEAD_REF, and writes `build=true` or `build=false` to GITHUB_OUTPUT.
It says `false` only for a pull request into `dev` whose every changed file is a document: Markdown or a picture
under `docs/` that no build and no test reads. In every other case, and in every case of doubt, it says `true`. If it
stops with an error, the required check fails (the workflows see to that).

`check` reads the code and fails when it names a document that `decide` would skip, so that a test cannot start to
read a document without that document being added to READ_BY_TESTS. It also fails for a workflow with a job whose
condition has `always()`: such a job stays in the queue after a newer push has cancelled its run (issue #592).
"""

import fnmatch
import os
import re
import subprocess
import sys

# The kinds of file under `docs/` that no build reads. Everything else under `docs/` (programs, pages, data, expected
# output) builds, and so does everything outside `docs/`.
KINDS = (".md", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg")

# Documents that a build or a test does read: a change to one of them builds. `check` says when one is missing.
READ_BY_TESTS = (
    # preck/blocker/tests/tables.rs reads the model, and the model reads this.
    "docs/design/own-requests.md",
    # preck/broker/tests/embedder.rs
    "docs/design/process-broker/398-embedder-messages.md",
    # components/config/prefs.rs
    "docs/design/process-other-files.md",
    # preck/shell/src/strings/broken/tests.rs
    "docs/design/ux/broken-site.md",
    # preck/shell/src/commands.rs
    "docs/design/ux/commands.md",
    # preck/shell/src/menu/tests.rs
    "docs/design/ux/menu.md",
)

# The licence texts go into the Windows download.
BUILT_FOLDERS = ("docs/third-party-licences/",)

# A branch of the monthly merge of Servo. Servo has documents of its own under `docs/`.
SERVO_MERGE_BRANCH = "upstream-merge/"

# Places where the code names a document and does not read it: (file, the name as written there).
ONLY_NAMED = (
    # Messages, and the README.txt of the Windows download and the text of a release, say where to read more.
    (".github/workflows/build-windows.yml", "docs/checks.md"),
    (".github/workflows/build-windows.yml", "docs/shell.md"),
    (".github/workflows/release-build.yml", "docs/shell.md"),
    # The NOTICE files and made-up packages of its self-test, not a file of `docs/`.
    ("etc/ci/licence_pages.py", "README.md"),
)

# The checks that read documents and run in the Style check, which always runs, and this file.
RUN_BY_STYLE = (
    ".github/workflows/style.yml",
    "etc/ci/builds_needed.py",
    "etc/ci/check_accessibility_claims.py",
    "etc/ci/check_checks_doc.py",
    "etc/ci/check_licence_headers.py",
    "etc/ci/check_repository_address.py",
)

CODE = (".rs", ".py", ".toml", ".yml", ".yaml", ".sh", ".ps1", ".js", ".mjs")
NOT_READ = ("tests/wpt/", "third_party/", "docs/third-party-licences/")

ENDING = "(?:" + "|".join(re.escape(kind) for kind in KINDS) + ")"
QUOTED = re.compile(r"""["']([^"'`\s]*""" + ENDING + r""")["']""", re.I)
# In JavaScript a backtick quotes a string; in a docstring of Python or Rust it quotes a word of prose.
TEMPLATE = re.compile(r"""`([^"'`\s]*""" + ENDING + r""")`""", re.I)
BARE = re.compile(r"""(?<![\w.:-])((?:[\w.*{}-]+[/\\])*docs[/\\][\w./\\*{}-]*""" + ENDING + r""")(?![\w])""", re.I)
# A line that is a comment and nothing else. Not one: a Rust attribute (`#[doc = include_str!(..)]`), a Rust line that
# assigns through a reference (`*text = ..`), and code after a comment that ends on the same line.
COMMENT = re.compile(r"^\s*(//|/\*(?!.*\*/\s*\S)|\*(?:\s|$|/\s*$)|#(?!!?\[))")
POWERSHELL_COMMENT = re.compile(r"<#.*?#>", re.S)
NAMES_DOCS = re.compile(r"""\bdocs\b["'/\\]""")


def is_document(path: str) -> bool:
    """Whether a change to this file alone needs no build."""
    return (
        path.startswith("docs/")
        and path.lower().endswith(KINDS)
        and path not in READ_BY_TESTS
        and not path.startswith(BUILT_FOLDERS)
    )


def decide(event: str, base: str, head: str, changed: list[str]) -> tuple[bool, str]:
    """Whether to build, and why."""
    if event != "pull_request":
        return True, f"the event is `{event}`, and only a pull request can skip the builds"
    if base != "dev":
        return True, f"the pull request is into `{base}` and not into `dev` (a release builds everything)"
    if head.startswith(SERVO_MERGE_BRANCH):
        return True, "a merge of Servo builds everything"
    if not changed:
        return True, "the list of changed files is empty"
    for path in changed:
        if not is_document(path):
            return True, f"`{path}` is not a document that the builds can do without"
    return False, f"all {len(changed)} changed files are documents that no build and no test reads"


def git(*arguments: str) -> str:
    return subprocess.run(["git", *arguments], check=True, capture_output=True, text=True, encoding="utf-8").stdout


def changed_files() -> list[str]:
    """What a pull request changes: the checked-out merge commit against its first parent, the base branch."""
    parents = git("rev-list", "--parents", "-n", "1", "HEAD").split()[1:]
    if len(parents) != 2:
        return []
    # Without rename detection, a renamed file is listed under its old name and its new one.
    return [path for path in git("diff", "--name-only", "--no-renames", "-z", parents[0], "HEAD").split("\0") if path]


def run_decide() -> int:
    event = os.environ["GITHUB_EVENT_NAME"]
    changed = changed_files() if event == "pull_request" else []
    build, reason = decide(event, os.environ.get("BASE_REF", ""), os.environ.get("HEAD_REF", ""), changed)
    for path in changed:
        print(f"changed: {path}")
    said = f"{'The builds are needed' if build else 'The builds are skipped'}: {reason}."
    print(said)
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
        # The reason holds a file name, which must stay on its line.
        one_line = " ".join(said.split())
        file.write(f"build={'true' if build else 'false'}\nreason={one_line}\n")
    return 0


def named_documents(path: str, text: str, documents: list[str]) -> set[str]:
    """The documents that a file of code names, other than in a comment."""
    if path.endswith(".ps1"):
        text = POWERSHELL_COMMENT.sub("", text)
    lines = [line for line in text.split("\n") if not COMMENT.match(line)]
    names_docs = path.startswith("docs/") or any(NAMES_DOCS.search(line) for line in lines)
    bare = path.endswith((".yml", ".yaml", ".sh", ".ps1"))
    found: set[str] = set()
    for line in lines:
        literals = QUOTED.findall(line) + (BARE.findall(line) if bare else [])
        if path.endswith((".js", ".mjs")):
            literals += TEMPLATE.findall(line)
        for literal in literals:
            name = re.sub(r"/+", "/", literal.replace("\\", "/"))
            if (path, name) in ONLY_NAMED:
                continue
            # `format!("{name}.md")` can be any name.
            name = re.sub(r"\{[^}]*\}", "*", name)
            if "docs/" in name:
                name = name[name.index("docs/") :]
                if "*" in name:
                    found.update(d for d in documents if fnmatch.fnmatchcase(d, name))
                elif is_document(name):
                    found.add(name)
            elif names_docs:
                # A name that is joined to a folder of `docs/` somewhere else in the file.
                name = re.sub(r"^(\.{0,2}/)+", "", name)
                if name.lower() in KINDS:
                    continue
                found.update(d for d in documents if fnmatch.fnmatchcase(d, "*/" + name))
    return {d for d in found if is_document(d)}


def code_to_read(files: list[str], read) -> list[str]:
    """The code that a build or a test can run: all of it outside `docs/`, and what that code names inside."""
    code = [p for p in files if p.endswith(CODE) and not p.startswith(NOT_READ) and p not in RUN_BY_STYLE]
    outside = [p for p in code if not p.startswith("docs/")]
    inside = [p for p in code if p.startswith("docs/")]
    words: set[str] = set()
    pending = outside
    while pending:
        for path in pending:
            lines = (line for line in read(path).split("\n") if not COMMENT.match(line))
            words.update(word for line in lines for word in re.findall(r"[\w-]+(?:\.[\w-]+)+", line))
        # A program of `docs/` that is run can run another one.
        pending = [p for p in inside if os.path.basename(p) in words]
        inside = [p for p in inside if p not in pending]
        outside += pending
    return outside


# A job (not a step) with `always()` in its condition: the `if:` of a job is indented by four spaces, and the lines that
# a folded condition goes on in by more.
JOB_ALWAYS = re.compile(r"^    if:(?:.*\n(?= {5}|\n))*?.*\balways\(\)", re.M)


def jobs_that_outlive_their_run(files: list[str], read) -> list[str]:
    """A job with `always()` still waits for a runner when a newer push has cancelled its run."""
    return [
        f'{path} has a job with `always()`: use `!cancelled()` (docs/checks.md, "Concurrency")'
        for path in files
        if path.startswith(".github/workflows/") and JOB_ALWAYS.search(read(path))
    ]


def check(files: list[str], read) -> list[str]:
    documents = [path for path in files if is_document(path)]
    problems = []
    for path in code_to_read(files, read):
        for document in sorted(named_documents(path, read(path), documents)):
            problems.append(f"{path} names {document}")
    for document in READ_BY_TESTS:
        if document not in files:
            problems.append(f"READ_BY_TESTS holds {document}, which is not in the tree")
    return problems


def run_check() -> int:
    root = git("rev-parse", "--show-toplevel").strip()
    os.chdir(root)
    files = [path for path in git("ls-files", "-z").split("\0") if path and os.path.isfile(path)]

    def read(path: str) -> str:
        with open(path, encoding="utf-8", errors="replace") as file:
            return file.read()

    problems = check(files, read)
    outliving = jobs_that_outlive_their_run(files, read)
    for problem in [*problems, *outliving]:
        print(f"error: {problem}")
    if problems:
        print(
            "A pull request that changes only such a document would not build (etc/ci/builds_needed.py).\n"
            "If a build or a test reads the document, add it to READ_BY_TESTS. If the code only names it,\n"
            "add the pair to ONLY_NAMED."
        )
    if problems or outliving:
        return 1
    print(f"Every document that the code names builds: {len(READ_BY_TESTS)} documents.")
    return 0


def self_test() -> int:
    failures = []

    def expect(what: str, got, wanted) -> None:
        if got != wanted:
            failures.append(f"{what}: got {got!r}, wanted {wanted!r}")

    def builds(changed, event="pull_request", base="dev", head="someone/1-thing") -> bool:
        return decide(event, base, head, changed)[0]

    spec = "docs/design/proxy.md"
    expect("a specification", builds([spec]), False)
    expect("a picture", builds(["docs/design/ux/a.PNG", spec]), False)
    expect("a push", builds([spec], event="push"), True)
    expect("another event", builds([spec], event="merge_group"), True)
    expect("a release", builds([spec], base="main"), True)
    expect("no base", builds([spec], base=""), True)
    expect("a merge of Servo", builds([spec], head="upstream-merge/2026-12-16"), True)
    expect("no files", builds([]), True)
    for path in READ_BY_TESTS:
        expect(path, builds([path]), True)
    for path in (
        "components/script/lib.rs",
        "README.md",
        "preck/shell/README.md",
        "docs/design/probe/probe.py",
        "docs/media-probe/media-probe.html",
        "docs/media-probe/media-probe.expected.txt",
        "docs/third-party-licences/windows-build/index.md",
        "docs.md",
        ".github/workflows/clippy.yml",
    ):
        expect(path, builds([path]), True)
        expect(f"a specification and {path}", builds([spec, path]), True)

    documents = [spec, "docs/design/ux/tabs.md", "docs/a/notes.md"]

    def named(text: str, path: str = "preck/x/src/lib.rs") -> set[str]:
        return named_documents(path, text, documents)

    expect("include_str", named('include_str!("../../../docs/design/proxy.md");'), {spec})
    expect("concat", named('    "/../../docs/design/proxy.md"'), {spec})
    expect("backslashes", named("$page = 'docs\\design\\proxy.md'", "etc/ci/a.ps1"), {spec})
    expect("not in the tree yet", named('read("docs/new.md")'), {"docs/new.md"})
    expect("a joined name", named('root.join("../../docs/design").join("proxy.md")'), {spec})
    expect("a joined path", named('let d = "../../docs/design";\nd.join("ux/tabs.md")'), {"docs/design/ux/tabs.md"})
    expect("a made-up name", named('format!("../../docs/a/{n}.md")'), {"docs/a/notes.md"})
    expect("unquoted in a workflow", named("run: cat docs/a/notes.md", ".github/workflows/a.yml"), {"docs/a/notes.md"})
    expect("a template", named("read(`docs/design/proxy.md`)", "preck/a.mjs"), {spec})
    expect("prose in a docstring", named('"""As `docs/design/proxy.md` says."""', "etc/a.py"), set())
    expect("a comment", named('// include_str!("docs/design/proxy.md")\n# "docs/design/proxy.md"'), set())
    for line in (
        '#[doc = include_str!("../../../docs/design/proxy.md")]',
        '#![doc = include_str!("../../../docs/design/proxy.md")]',
        '#[test_case("../../docs/design/proxy.md")]',
        '#[cfg(test)] const A: &str = include_str!("../../../docs/design/proxy.md");',
        '    *text = read("../../docs/design/proxy.md");',
        '/* why */ include_str!("../../../docs/design/proxy.md");',
    ):
        expect(line, named(line), {spec})
    expect("block comments", named('/* "docs/a/notes.md"\n * "docs/a/notes.md"\n */\n/* "docs/a/notes.md" */'), set())
    texts = {"x.rs": '#[test_case("docs/a/run.py")]', "docs/a/run.py": f'"{spec}"'}
    expect(
        "a program of docs that an attribute names",
        check([*texts, spec, *READ_BY_TESTS], lambda p: texts.get(p, "")),
        [f"docs/a/run.py names {spec}"],
    )
    expect("another proxy.md", named('dir.join("proxy.md")'), set())
    expect("a listed one", named('include_str!("docs/design/ux/commands.md")'), set())
    expect("only named", named("see docs/shell.md", ".github/workflows/build-windows.yml"), set())
    tree = ["x.rs", spec, *READ_BY_TESTS]
    expect("check finds it", check(tree, lambda _: f'"{spec}"'), [f"x.rs names {spec}"])
    texts = {
        "x.py": 'run("docs/a/run.py")',
        "docs/a/run.py": 'open("docs/design/proxy.md")',
        "docs/a/idle.py": f'"{spec}"',
    }
    expect(
        "a program of docs that is run",
        check([*texts, spec, *READ_BY_TESTS], lambda p: texts.get(p, "")),
        [f"docs/a/run.py names {spec}"],
    )
    expect("a PowerShell comment", named('<#\n  "docs/design/proxy.md"\n#>', "etc/ci/a.ps1"), set())
    expect("check passes", check(tree, lambda _: ""), [])

    def outliving(text: str, path: str = ".github/workflows/a.yml") -> int:
        return len(jobs_that_outlive_their_run([path], lambda _: text))

    expect("a job with always()", outliving("  a:\n    if: ${{ always() }}\n"), 1)
    expect("always() beside another test", outliving("    if: ${{ always() && x }}\n"), 1)
    expect("a job with !cancelled()", outliving("    if: ${{ !cancelled() }}\n"), 0)
    expect("a step with always()", outliving("        if: ${{ always() }}\n"), 0)
    expect("not a workflow", outliving("    if: always()\n", "etc/a.py"), 0)
    expect("a folded condition", outliving("    if: >-\n      ${{ always() }}\n    runs-on: x\n"), 1)
    expect(
        "a folded step",
        outliving("      - if: >-\n          ${{ always() }}\n        if: >-\n          ${{ always() }}\n"),
        0,
    )
    expect("a step after a job's condition", outliving("    if: x\n    steps:\n      - if: always()\n"), 0)
    expect("a listed file that is gone", len(check(["x.rs"], lambda _: "")), len(READ_BY_TESTS))

    for failure in failures:
        print(f"self-test failed: {failure}")
    if not failures:
        print("self-test passed")
    return 1 if failures else 0


def main() -> int:
    commands = {"decide": run_decide, "check": run_check, "--self-test": self_test}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        print(__doc__)
        return 2
    return commands[sys.argv[1]]()


if __name__ == "__main__":
    sys.exit(main())
