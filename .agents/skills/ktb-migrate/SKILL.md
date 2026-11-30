---
name: ktb-migrate
description: "Move a repo that uses BMAD or SpecKit over to Ktesio Build records, keeping every spec, story, PRD, architecture note and clarification. Use when the user wants to switch frameworks or import existing specs."
---

# ktb-migrate

Import is Rust only and costs no model tokens. It never deletes documents.

Migrated on an older ktb? After updating it, run `ktb import --from bmad --dry-run --json` first: a newer import reads more (epics.md stories, NFR groups). If it adds records that duplicate hand-written ones, import, then retire the copies with one decision tagged `history` that supersedes each (`ktb record decision --tag history`, one `--supersedes ID` per copy).

1. Preview: `ktb import --dry-run --json`. If it has `behind`, the checkout is older than its upstream: ask the person to pull first; pass `--force` to later imports only on their yes. If it exits 2 naming both BMAD and SpecKit, ask the person which one is live (it gives each one's counts and newest date), then pass `--from bmad` or `--from speckit`. Summarise `counts` and `by_type` in one line. Name anything that needs the person: `folders` if they look wrong (BMAD's config chose them), `tracker` keys without a file and story files without a key, `skipped` files, `stale` records, `kept` folders.
2. Run: `ktb import --json`. Specs, PRDs, epics and stories become intents with every `acN:` check (source numbers kept) and a `status-*` tag (open, in-progress, done, dropped) from front matter, BMAD's sprint-status.yaml or SpecKit's tasks.md; a document with more checks than one record holds becomes `part` intents its intent depends on; a dropped document arrives superseded by one `history` decision; deferred-work entries become intents tagged `deferred`; architecture, ADRs, plans, research, the constitution, change proposals, course corrections and `_bmad/custom` overrides become decisions; answered clarifications become decisions and open ones questions; API contracts become contracts. Each keeps a `source` link, so running it again skips what is there and supersedes what changed or moved.
3. Check: `ktb check --json`. A `dropped` finding is a record its source marks rejected or superseded but nothing replaced; resolve findings with ktb-check.
4. Spot-check the two most important intents with `ktb recall <id> --full`. If an intent lost its acceptance checks, supersede it with the checks written out. Ask before superseding `stale` records.
5. Cleanup is optional. It removes only scaffolding and the framework's own block in AGENTS.md or CLAUDE.md (`rules_block`), never specs, docs or `kept` folders. First `ktb import --cleanup --dry-run --json`: show the person `references`, the tracked files (scripts, CI, package.json) that still mention a path it removes, and fix or drop those uses. With their yes, `ktb import --cleanup --json`.
6. Rules: if `ktb doctor --json` still shows `rules conflict` (no cleanup, or a block without an end marker), the file it names holds the BMAD or SpecKit block and the Ktesio Build block defers to it. With the person's yes, delete that block from its start marker to its end marker, then run `ktb init`.

Reply in at most 6 lines: counts by kind, questions created, check result, and the next step `/ktb-build <intent id>`.
