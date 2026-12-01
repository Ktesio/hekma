#!/usr/bin/env python3
"""Decide whether a CI run needs the Rust jobs (the `changes` job in ci.yml).

A push that touches only planning records, docs or Markdown does not need
clippy, the 3-OS test matrix, coverage and the other Rust jobs. Those jobs
still RUN (a skipped job leaves a required check unreported); their steps
are skipped when this script writes `rust=false` to $GITHUB_OUTPUT.

Which commits are compared (the first base that applies wins):

1. The push's `before` commit, when it is an ancestor of HEAD and a CI run
   on it concluded `success`. Only what this push added is checked, and the
   Rust it builds on is already proven green.
2. The merge-base with origin/main, when HEAD is not on main. The whole
   branch is checked, so a docs push on top of a Rust commit whose own run
   was cancelled (the concurrency group cancels in-progress runs) still runs
   the Rust jobs.
3. Otherwise, or on any error, or for a non-push event (schedule,
   workflow_dispatch): everything runs. When in doubt, run the Rust jobs.

Fail-safe: the Rust steps run unless the output is exactly `rust=false`,
and the gated jobs run even when this job fails (`!cancelled()`), so a
crash here can only make CI slower, never wave Rust through.

Usage in CI: `python3 scripts/ci_changes.py` (reads GITHUB_EVENT_NAME,
GITHUB_EVENT_PATH, GITHUB_REPOSITORY, GITHUB_OUTPUT; GH_TOKEN for `gh`).
Locally: `python3 scripts/ci_changes.py --paths FILE...` classifies paths.
"""

from __future__ import annotations

import fnmatch
import json
import os
import subprocess
import sys
from typing import Callable, Iterable, Optional

# Paths that never affect the Rust jobs. Everything else does.
DOCS_ONLY_GLOBS = (
    ".ktesio/*",
    "_bmad-output/*",
    "docs/*",
    "*.md",
)

# Files under the docs-only globs that Rust code READS at test time, so a
# change to them must run the Rust jobs. Keep in step with the crates:
# scripts/test_automation.py fails when a crate reads a docs path that this
# list does not cover.
RUST_READS_GLOBS = (
    "docs/adapters/*",  # hekma-conformance/tests/gallery_manifests.rs
    "docs/adapters.md",  # gallery_manifests.rs
    "docs/meta.json",  # gallery_manifests.rs
    "docs/source.config.ts",  # gallery_manifests.rs
    "docs/manifest.md",  # hekma-conformance/src/gateway.rs
)

ZERO_SHA = "0" * 40


def needs_rust(path: str) -> bool:
    """True when a change to `path` must run the Rust jobs."""
    path = path.replace("\\", "/")
    if any(fnmatch.fnmatchcase(path, g) for g in RUST_READS_GLOBS):
        return True
    return not any(fnmatch.fnmatchcase(path, g) for g in DOCS_ONLY_GLOBS)


def rust_paths(paths: Iterable[str]) -> list[str]:
    return [p for p in paths if needs_rust(p)]


def _git(*args: str) -> Optional[str]:
    proc = subprocess.run(["git", *args], capture_output=True, text=True)
    return proc.stdout.strip() if proc.returncode == 0 else None


def _ci_green_on(sha: str) -> bool:
    """Did any CI run on `sha` conclude success? (`gh`, actions: read.)"""
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    proc = subprocess.run(
        [
            "gh", "api",
            # Only this repository's own push runs count: a fork PR's run
            # executes the fork's edited ci.yml and proves nothing here.
            f"repos/{repo}/actions/workflows/ci.yml/runs?head_sha={sha}&status=success&event=push&per_page=20",
            "--jq", f'[.workflow_runs[] | select(.head_repository.full_name == "{repo}")] | length',
        ],
        capture_output=True,
        text=True,
    )
    return proc.returncode == 0 and proc.stdout.strip() not in ("", "0")


def choose_base(
    event: str,
    before: str,
    git: Callable[..., Optional[str]] = _git,
    green: Callable[[str], bool] = _ci_green_on,
) -> tuple[Optional[str], str]:
    """Return (base sha or None for "run everything", reason)."""
    if event != "push":
        return None, f"{event or 'unknown'} event: full CI"
    head = git("rev-parse", "HEAD")
    if head is None:
        return None, "cannot resolve HEAD: full CI"
    if before and before != ZERO_SHA:
        is_ancestor = git("merge-base", "--is-ancestor", before, head) is not None
        if is_ancestor and green(before):
            return before, f"since {before[:9]} (its CI run passed)"
    main_base = git("merge-base", "origin/main", head)
    if main_base and main_base != head:
        return main_base, f"since the merge-base with main {main_base[:9]}"
    return None, "no proven-green base: full CI"


def decide(
    event: str,
    before: str,
    git: Callable[..., Optional[str]] = _git,
    green: Callable[[str], bool] = _ci_green_on,
) -> tuple[bool, str]:
    """Return (rust needed, one-line reason)."""
    base, why = choose_base(event, before, git, green)
    if base is None:
        return True, why
    # --no-renames: a rename must list BOTH paths, or `git mv` of a Rust
    # file into docs/ would read as a docs-only change.
    diff = git("diff", "--name-only", "--no-renames", base, "HEAD")
    if diff is None:
        return True, f"git diff failed {why}: full CI"
    files = [f for f in diff.splitlines() if f]
    if not files:
        return True, f"no changed files {why}: full CI"
    hits = rust_paths(files)
    if hits:
        shown = ", ".join(hits[:5]) + (" …" if len(hits) > 5 else "")
        return True, f"{len(hits)} of {len(files)} changed files need Rust {why}: {shown}"
    return False, f"all {len(files)} changed files are docs/records-only {why}"


def main(argv: list[str]) -> int:
    if argv[:1] == ["--paths"]:
        for p in argv[1:]:
            print(f"{'rust' if needs_rust(p) else 'docs-only'}\t{p}")
        return 0
    event = os.environ.get("GITHUB_EVENT_NAME", "")
    before = ""
    event_path = os.environ.get("GITHUB_EVENT_PATH")
    try:
        if event_path and os.path.exists(event_path):
            with open(event_path, encoding="utf-8") as fh:
                before = json.load(fh).get("before") or ""
    except (OSError, ValueError, AttributeError):
        before = ""  # no `before`: falls back to the merge-base or full CI
    try:
        rust, why = decide(event, before)
    except Exception as exc:  # noqa: BLE001 - any failure means run everything
        rust, why = True, f"change detection failed ({exc!r}): full CI"
    print(f"rust={'true' if rust else 'false'}: {why}")
    if not rust:
        # Surfaced, not silent (AI-18): the skip shows on the run page.
        print(f"::notice title=Rust jobs skipped::{why}")
    out = os.environ.get("GITHUB_OUTPUT")
    if out:
        with open(out, "a", encoding="utf-8") as fh:
            fh.write(f"rust={'true' if rust else 'false'}\n")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as fh:
            fh.write(f"**Rust jobs {'run' if rust else 'skipped'}**: {why}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
