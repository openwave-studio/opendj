#!/usr/bin/env python3
"""Which crates' tests can a change affect?

    scripts/affected.py <base-ref> [<head-ref>]     crates changed between the two
    scripts/affected.py --files a.rs b.rs ...       crates for these files
    scripts/affected.py --explain ...               also say why, on stderr
    scripts/affected.py --test <base-ref> [<head-ref>]   run those crates' tests

Prints `all`, or the affected packages one per line (nothing when no test
can be affected). CI uses it to run only those crates' tests on a pull
request; `main` always runs everything.

A crate is affected when one of its files changed, when a crate it depends
on is affected, or when it reads a changed file of another crate (see
`file_reads`). A change to a crate's `Cargo.toml` or to `Cargo.lock` is
read from the dependency graph before and after: a crate is affected when
anything it is built from changed version, features or dependencies.
Anything this can't place with certainty answers `all`: a file outside
`crates/` (the root `Cargo.toml` among them).

`--test` runs what CI's workspace test step runs, cut down to the affected
crates. It still builds every crate's tests with the one `cargo test`
selection CI uses everywhere, then starts only the affected crates' test
programs itself: asking cargo for a few crates with `-p` would switch
dependency features and rebuild half the tree.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Changes here can't reach any crate's tests.
IGNORED = re.compile(
    r"^(openspec/|notes/|\.claude/|\.github/(?!workflows/ci\.yml)|[^/]+\.md$|LICENSE|deny\.toml$|\.gitignore$)"
)
# Folders outside the crates whose files matter only to the crates that
# name them: a test that checks a page of the website, say.
READ_ONLY_BY_NAME = ("website", "docs")
# A path a crate's source names in another crate: "../../app/ui/theme.slint".
OUTSIDE = re.compile(r'"/?((?:\.\./)+[A-Za-z0-9_./-]*)"')
# The same from the top of the repository: "crates/controllers/tests/fixtures".
FROM_TOP = re.compile(r'"[^"\n]*?\b((?:crates|website|docs)/[A-Za-z0-9_-]+(?:/[A-Za-z0-9_./-]*)?)"')


def metadata(root=ROOT):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=root, check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def graph(meta):
    """Every package the workspace is built from -> (its features, its
    dependencies), with the checkout's own path taken out of the names so
    two checkouts compare."""
    here = "file://" + meta["workspace_root"]
    plain = lambda pkg: pkg.replace(here, "")
    return {
        plain(node["id"]): (
            tuple(sorted(node["features"])),
            tuple(sorted(plain(dep["pkg"]) for dep in node["deps"])),
        )
        for node in meta["resolve"]["nodes"]
    }


def graph_at(ref):
    """The graph of commit `ref`, read from a checkout of its own."""
    tmp = tempfile.mkdtemp(prefix="affected-")
    try:
        subprocess.run(
            ["git", "worktree", "add", "--quiet", "--detach", tmp, ref],
            cwd=ROOT, check=True, capture_output=True,
        )
        return graph(metadata(tmp))
    finally:
        subprocess.run(
            ["git", "worktree", "remove", "--force", tmp], cwd=ROOT, capture_output=True
        )
        shutil.rmtree(tmp, ignore_errors=True)


def rebuilt(base, head, meta):
    """Names of the workspace crates that are built from something that
    differs between `base` and `head`: a dependency's version, its
    features, or what it depends on in turn. `meta` is the checked-out
    tree's, used as it is when `head` is what is checked out."""
    commit = lambda ref: subprocess.run(
        ["git", "rev-parse", ref + "^{commit}"], cwd=ROOT, capture_output=True, text=True
    ).stdout.strip()
    before = graph_at(base)
    after = graph(meta) if commit(head) == commit("HEAD") else graph_at(head)
    differs = {pkg for pkg in after if before.get(pkg) != after[pkg]}
    # Upwards: whatever depends on a package that differs, differs.
    grew = True
    while grew:
        grew = False
        for pkg, (_, deps) in after.items():
            if pkg not in differs and differs.intersection(deps):
                differs.add(pkg)
                grew = True
    here = "file://" + meta["workspace_root"]
    members = {p["id"].replace(here, ""): p["name"]
               for p in meta["packages"] if p["id"] in set(meta["workspace_members"])}
    return {members[pkg] for pkg in differs if pkg in members}


def workspace(meta):
    """name -> (folder relative to the repository, names of workspace crates it depends on)."""
    members = set(meta["workspace_members"])
    by_id = {p["id"]: p for p in meta["packages"] if p["id"] in members}
    names = {p["name"] for p in by_id.values()}
    crates = {}
    for p in by_id.values():
        folder = os.path.relpath(os.path.dirname(p["manifest_path"]), ROOT)
        deps = {d["name"] for d in p["dependencies"] if d["name"] in names and d.get("path")}
        crates[p["name"]] = (folder.replace(os.sep, "/"), deps)
    return crates


def sources(folder):
    for base, dirs, files in os.walk(os.path.join(ROOT, folder)):
        dirs[:] = [d for d in dirs if d not in ("target", "node_modules")]
        for f in files:
            if f.endswith((".rs", ".slint")):
                yield os.path.join(base, f)


def file_reads(crates):
    """name -> paths (relative to the repository) in other crates, the
    website or the docs that its sources name: `#[path]` modules, `include_str!`, Slint imports, files a
    build script or a test opens. A named path may be relative to the source
    file or to the crate's folder, so both are taken. A Slint file imports
    its neighbours, so naming one counts as reading its whole folder."""
    folders = {f for f, _ in crates.values()} | set(READ_ONLY_BY_NAME)
    reads = {}
    for name, (folder, _) in crates.items():
        found = set()
        for src in sources(folder):
            with open(src, encoding="utf-8", errors="replace") as fh:
                text = fh.read()
            named = [(start, rel) for rel in OUTSIDE.findall(text)
                     for start in (os.path.dirname(src), os.path.join(ROOT, folder))]
            named += [(ROOT, rel) for rel in FROM_TOP.findall(text)]
            for start, rel in named:
                path = os.path.relpath(os.path.normpath(os.path.join(start, rel)), ROOT)
                path = path.replace(os.sep, "/")
                if path.startswith("..") or path == folder or path.startswith(folder + "/"):
                    continue
                if any(path == f or path.startswith(f + "/") for f in folders):
                    if path.endswith(".slint"):
                        path = os.path.dirname(path)
                    found.add(path.rstrip("/"))
        reads[name] = found
    return reads


def owner(path, crates):
    """The crate whose folder holds `path`: the deepest one."""
    best = None
    for name, (folder, _) in crates.items():
        if path.startswith(folder + "/") and (best is None or len(folder) > len(crates[best][0])):
            best = name
    return best


def affected(files, crates, reads, explain=lambda *_: None, built_from=None):
    """`built_from` answers which crates a manifest or lock file change
    reaches (see `rebuilt`); without it such a change answers all."""
    hit = {}
    if built_from and any(os.path.basename(f) in ("Cargo.toml", "Cargo.lock") for f in files):
        try:
            names = built_from()
        except (subprocess.CalledProcessError, OSError) as err:
            explain(f"all: could not read the dependencies before the change ({err})")
            return None
        for name in sorted(names):
            hit[name] = "is built from a dependency that changed"
    for path in files:
        if IGNORED.search(path):
            continue
        for reader, paths in reads.items():
            if any(path == p or path.startswith(p + "/") or p.startswith(path + "/") for p in paths):
                hit.setdefault(reader, f"reads {path}")
        if path.startswith(tuple(r + "/" for r in READ_ONLY_BY_NAME)):
            continue
        name = owner(path, crates)
        if built_from and (path == "Cargo.lock" or (name and path.endswith("/Cargo.toml"))):
            # Read from the dependency graph above. A manifest says more
            # than dependencies (its targets, its lints), so its crate too.
            if name:
                hit.setdefault(name, path)
            continue
        if name is None or os.path.basename(path) == "Cargo.toml":
            explain(f"all: {path} is outside the crates or a manifest")
            return None
        hit.setdefault(name, path)
    for name, why in hit.items():
        explain(f"{name}: {why}")
    # Everything that depends on an affected crate, however far up.
    grew = True
    while grew:
        grew = False
        for name, (_, deps) in crates.items():
            if name not in hit and deps & hit.keys():
                hit[name] = "depends on " + ", ".join(sorted(deps & hit.keys()))
                explain(f"{name}: {hit[name]}")
                grew = True
    return sorted(hit)


def changed(base, head):
    # Since the two parted, as a pull request shows it; the plain difference
    # where history is too shallow to find that point.
    for span in (f"{base}...{head}", f"{base}..{head}"):
        run = subprocess.run(
            ["git", "diff", "--name-only", span], cwd=ROOT, capture_output=True, text=True
        )
        if run.returncode == 0:
            return [line for line in run.stdout.splitlines() if line]
    sys.exit(run.stderr)


# The selection of CI's workspace test step: the app and its generated UI
# are built and tested in steps of their own.
SELECTION = ["--workspace", "--exclude", "opendj", "--exclude", "opendj-ui"]
APART = {"opendj", "opendj-ui"}


def run_tests(names, crates):
    """Runs the tests of `names` (None: every crate); the exit code."""
    if names is None:
        return subprocess.run(["cargo", "test", *SELECTION], cwd=ROOT).returncode
    names = [n for n in names if n not in APART]
    if not names:
        print("No crate in the workspace test step is affected: nothing to run.")
        return 0
    print("Affected crates: " + ", ".join(names), flush=True)
    build = subprocess.run(
        ["cargo", "test", *SELECTION, "--no-run", "--message-format=json-render-diagnostics"],
        cwd=ROOT, stdout=subprocess.PIPE, text=True,
    )
    if build.returncode != 0:
        return build.returncode
    programs = []
    for line in build.stdout.splitlines():
        if not line.startswith("{"):
            continue
        unit = json.loads(line)
        if unit.get("reason") != "compiler-artifact" or not unit.get("executable"):
            continue
        if not unit["profile"]["test"]:
            continue
        # "path+file:///…/crates/engine#opendj-engine@0.9.9" or "…/crates/skin#0.9.9".
        folder = os.path.dirname(unit["manifest_path"])
        name = next((n for n, (f, _) in crates.items() if os.path.join(ROOT, f) == folder), None)
        if name in names:
            programs.append((name, unit["target"]["name"], unit["executable"], folder))
    target = os.path.join(ROOT, "target", "debug")
    failed = []
    for name, what, program, folder in programs:
        print(f"\n     Running {name} {what} ({os.path.relpath(program, ROOT)})", flush=True)
        env = dict(os.environ, CARGO_MANIFEST_DIR=folder, CARGO_PKG_NAME=name)
        env.setdefault("CARGO", "cargo")
        env["LD_LIBRARY_PATH"] = os.pathsep.join(
            [os.path.join(target, "deps"), target, env.get("LD_LIBRARY_PATH", "")]
        )
        # As cargo does: each test program starts in its crate's folder.
        if subprocess.run([program], cwd=folder, env=env).returncode != 0:
            failed.append(f"{name} {what}")
    # Examples in doc comments: few and quick, so all of them.
    if subprocess.run(["cargo", "test", "--doc", *SELECTION], cwd=ROOT).returncode != 0:
        failed.append("doc tests")
    if failed:
        print("\nFailed: " + "; ".join(failed), file=sys.stderr)
        return 1
    print(f"\n{len(programs)} test programs of {len(names)} affected crates passed.")
    return 0


def main(argv):
    explain = lambda *_: None
    if "--explain" in argv:
        argv = [a for a in argv if a != "--explain"]
        explain = lambda line: print(line, file=sys.stderr)
    test = "--test" in argv
    argv = [a for a in argv if a != "--test"]
    base = None
    if argv and argv[0] == "--files":
        files = argv[1:]
    elif argv:
        head = argv[1] if len(argv) > 1 else "HEAD"
        files = changed(argv[0], head)
        # Where the two parted; the base itself where history is too shallow.
        found = subprocess.run(
            ["git", "merge-base", argv[0], head], cwd=ROOT, capture_output=True, text=True
        )
        base = found.stdout.strip() if found.returncode == 0 else argv[0]
    else:
        print(__doc__, file=sys.stderr)
        return 2
    meta = metadata()
    crates = workspace(meta)
    built_from = (lambda: rebuilt(base, head, meta)) if base else None
    names = affected(files, crates, file_reads(crates), explain, built_from)
    if test:
        return run_tests(names, crates)
    print("all" if names is None else "\n".join(names))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
