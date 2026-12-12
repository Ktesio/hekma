#!/usr/bin/env python3
"""Generate changelog, release notes, and GitHub Release body for a tag."""

from __future__ import annotations

import argparse
import re
import subprocess
from dataclasses import dataclass
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
REPO = "Ktesio/hekma"
TARGETS = [
    ("macOS Intel", "x86_64-apple-darwin", "tar.gz"),
    ("macOS Apple Silicon", "aarch64-apple-darwin", "tar.gz"),
    ("Windows x64", "x86_64-pc-windows-msvc", "zip"),
    ("Linux x64", "x86_64-unknown-linux-gnu", "tar.gz"),
    ("Linux x64 (static musl)", "x86_64-unknown-linux-musl", "tar.gz"),
]
SECTION_ORDER = [
    ("feat", "Features"),
    ("fix", "Fixes"),
    ("docs", "Documentation"),
    ("test", "Tests"),
    ("ci", "CI"),
    ("refactor", "Refactors"),
    ("chore", "Maintenance"),
    ("other", "Other Changes"),
]
CONVENTIONAL_RE = re.compile(r"^(?P<type>[a-z]+)(?:\([^)]+\))?!?: (?P<summary>.+)$")
# GitHub refuses a release body over 125,000 characters (HTTP 422, "body is
# too long"); v0.12.0's generated body was 148,270 and failed the draft-release
# step. The body keeps a margin under the cap and, when the full list does not
# fit, drops whole sections from the end of SECTION_ORDER (features and fixes
# stay) and names them, pointing at the CHANGELOG, which always has everything.
GITHUB_RELEASE_BODY_LIMIT = 125_000
RELEASE_BODY_BUDGET = 120_000


@dataclass
class Commit:
    sha: str
    subject: str


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="Release tag, e.g. v0.1.0")
    parser.add_argument("--output-dir", type=Path, default=ROOT / "target" / "release-docs")
    parser.add_argument("--update-files", action="store_true")
    args = parser.parse_args()

    args.output_dir.mkdir(parents=True, exist_ok=True)

    previous_tag = previous_semver_tag(args.tag)
    commits = commits_for_range(args.tag, previous_tag)
    section = render_release_section(args.tag, previous_tag, commits)
    body = render_release_body(args.tag, previous_tag, commits)

    (args.output_dir / "CHANGELOG.section.md").write_text(section, encoding="utf-8")
    (args.output_dir / "RELEASE_NOTES.section.md").write_text(section, encoding="utf-8")
    (args.output_dir / "release-body.md").write_text(body, encoding="utf-8")

    if args.update_files:
        upsert_release_section(
            ROOT / "CHANGELOG.md",
            "# Changelog\n\nAll notable changes to Hekma (formerly Ktesio) are generated from git history.\n",
            args.tag,
            section,
        )
        upsert_release_section(
            ROOT / "docs" / "RELEASE_NOTES.md",
            "# Release Notes\n\nRelease notes are generated when a version tag is published.\n",
            args.tag,
            section,
        )

    print(f"Generated release docs for {args.tag}")
    return 0


def previous_semver_tag(tag: str) -> str | None:
    current = semver_key(tag)
    tags = [
        candidate
        for candidate in git("tag", "--list", "v[0-9]*").splitlines()
        if candidate != tag and semver_key(candidate) is not None
        and (current is None or (semver_key(candidate) or (0, 0, 0)) < current)
    ]
    tags.sort(key=lambda candidate: semver_key(candidate) or (0, 0, 0), reverse=True)
    return tags[0] if tags else None


def semver_key(tag: str) -> tuple[int, int, int] | None:
    match = re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)", tag)
    if not match:
        return None
    return tuple(int(part) for part in match.groups())


def resolve_rev(tag: str, previous_tag: str | None, tag_exists: bool) -> str:
    """Pick the `git log` revision range that feeds a release's commit list.

    Post-tag (the release workflow runs after `git push origin vTAG`), the
    range is `previous..tag`. Pre-tag — the documented local dry run of a
    version that has no tag yet — the release commit is HEAD, so HEAD
    stands in for the tag while the previous tag's lower bound survives;
    collapsing to bare `HEAD` there aggregates full history into the
    rehearsal instead of the pending release's range.
    """
    end = tag if tag_exists else "HEAD"
    return f"{previous_tag}..{end}" if previous_tag else end


def commits_for_range(tag: str, previous_tag: str | None) -> list[Commit]:
    rev = resolve_rev(tag, previous_tag, tag_exists=ref_exists(tag))
    output = git("log", "--format=%H%x01%s", rev)
    commits: list[Commit] = []
    for line in output.splitlines():
        sha, subject = line.split("\x01", 1)
        if subject.startswith("Merge "):
            continue
        commits.append(Commit(sha=sha[:7], subject=subject))
    return commits


def render_release_section(tag: str, previous_tag: str | None, commits: list[Commit]) -> str:
    compare = (
        f"[{previous_tag}...{tag}](https://github.com/{REPO}/compare/{previous_tag}...{tag})"
        if previous_tag
        else "Initial release history"
    )
    lines = [f"## {tag}", "", f"Comparison: {compare}", ""]
    lines.extend(render_asset_table(tag))
    lines.append("")
    lines.extend(render_commit_sections(commits))
    return "\n".join(lines).rstrip() + "\n"


def render_release_body(tag: str, previous_tag: str | None, commits: list[Commit]) -> str:
    compare = (
        f"[{previous_tag}...{tag}](https://github.com/{REPO}/compare/{previous_tag}...{tag})"
        if previous_tag
        else "Initial release history"
    )
    lines = [
        f"# Hekma {tag}",
        "",
        "Install the archive for your platform, unpack it, and place `hekma` and `hkm` on your PATH.",
        "",
    ]
    # v0.8.0+ (the Hekma rename): every release body points kt users at
    # the migration guide — the old self-updater cannot reach these
    # releases by design (no compatibility window, ratified 2026-09-16).
    if semver_key(tag) is not None and semver_key(tag) >= (0, 8, 0):
        lines += [
            "> **Coming from `kt` (Ktesio ≤ 0.7.0)?** Your data directory is "
            "untouched and `kt self-update` cannot reach this release by "
            "design — re-run the installer (or `cargo install hekma "
            "--force` / `brew upgrade ktesio/tap/hekma). See the "
            "[migration guide](https://hekma.ktesio.dev/docs/migration/).",
            "",
        ]
    lines += ["## Downloads", ""]
    lines.extend(render_asset_table(tag))
    lines += ["", "## Changes", "", f"Comparison: {compare}", ""]

    sections = commit_sections(commits)
    full = "\n".join(lines + [line for _title, block in sections for line in block]).rstrip() + "\n"
    if len(full) <= RELEASE_BODY_BUDGET:
        return full

    changelog = f"https://github.com/{REPO}/blob/{tag}/CHANGELOG.md"
    kept: list[str] = []
    omitted: list[str] = []
    for title, block in sections:
        if omitted:
            omitted.append(title)
            continue
        candidate = "\n".join(lines + kept + block)
        # Leave room for the closing note below.
        if len(candidate) + 1_000 <= RELEASE_BODY_BUDGET:
            kept.extend(block)
        else:
            omitted.append(title)
    note = [
        "### More changes",
        "",
        f"This release has {len(commits)} changes, more than a GitHub release body can hold. "
        f"Not listed here: {', '.join(omitted)}. Every change is in "
        f"[CHANGELOG.md]({changelog}) and in the comparison above.",
        "",
    ]
    return "\n".join(lines + kept + note).rstrip() + "\n"


def commit_sections(commits: list[Commit]) -> list[tuple[str, list[str]]]:
    sections: list[tuple[str, list[str]]] = []
    grouped = group_commits(commits)
    for key, title in SECTION_ORDER:
        items = grouped.get(key, [])
        if not items:
            continue
        block = [f"### {title}", ""]
        for commit in items:
            block.append(
                f"- {clean_subject(commit.subject)} ([{commit.sha}](https://github.com/{REPO}/commit/{commit.sha}))"
            )
        block.append("")
        sections.append((title, block))

    if not commits:
        sections.append(("Changes", ["### Changes", "", "- No commits found for this release range.", ""]))

    return sections


def render_commit_sections(commits: list[Commit]) -> list[str]:
    return [line for _title, block in commit_sections(commits) for line in block]


def render_asset_table(tag: str) -> list[str]:
    lines = [
        "| Platform | Target | Archive | Checksum |",
        "|----------|--------|---------|----------|",
    ]
    for platform, target, extension in TARGETS:
        archive = f"hekma-{tag}-{target}.{extension}"
        url = f"https://github.com/{REPO}/releases/download/{tag}/{archive}"
        checksum = f"{url}.sha256"
        lines.append(f"| {platform} | `{target}` | [{archive}]({url}) | [sha256]({checksum}) |")
    aggregate = f"https://github.com/{REPO}/releases/download/{tag}/hekma-{tag}-checksums.txt"
    lines.append(f"| All | checksums | [hekma-{tag}-checksums.txt]({aggregate}) | - |")
    return lines


def group_commits(commits: list[Commit]) -> dict[str, list[Commit]]:
    grouped: dict[str, list[Commit]] = {}
    for commit in commits:
        match = CONVENTIONAL_RE.match(commit.subject)
        key = match.group("type") if match else "other"
        if key not in {item[0] for item in SECTION_ORDER}:
            key = "other"
        grouped.setdefault(key, []).append(commit)
    return grouped


def clean_subject(subject: str) -> str:
    match = CONVENTIONAL_RE.match(subject)
    return match.group("summary") if match else subject


def upsert_release_section(path: Path, header: str, tag: str, section: str) -> None:
    text = path.read_text(encoding="utf-8") if path.exists() else header.rstrip() + "\n"
    pattern = re.compile(rf"^## {re.escape(tag)}\n.*?(?=^## |\Z)", re.DOTALL | re.MULTILINE)
    if pattern.search(text):
        text = pattern.sub(section, text)
    else:
        first_section = re.search(r"^## ", text, re.MULTILINE)
        if first_section:
            text = text[: first_section.start()] + section + "\n" + text[first_section.start():]
        else:
            text = text.rstrip() + "\n\n" + section
    path.write_text(text.rstrip() + "\n", encoding="utf-8")


def ref_exists(ref: str) -> bool:
    return subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", ref],
        cwd=ROOT,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    ).returncode == 0


def git(*args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True)


if __name__ == "__main__":
    raise SystemExit(main())
