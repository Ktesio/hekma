---
title: Release Process
description: How Hekma release tags build binaries, publish crates, update Homebrew, and refresh release documentation.
---

# Release Process

Hekma releases (v0.8.0+; the pre-rename Ktesio line ended at v0.7.0) are driven by git tags.

## Tag Format

Use semantic version tags:

```text
vMAJOR.MINOR.PATCH
```

Example:

```bash
git tag v0.1.0
git push origin v0.1.0
```

## What the Tag Workflow Does

When a `v*` tag is pushed, `.github/workflows/release.yml`:

1. Builds Tier 1 CLI binaries for macOS Intel, macOS Apple Silicon, Windows x64, and Linux x64.
2. Archives each binary with a deterministic file name.
3. Generates per-asset `.sha256` files and one aggregate checksum file.
4. Creates a draft GitHub Release for the tag.
5. Uploads all release assets.
6. Publishes the `hekma` crate to crates.io (the pre-rename `ktesio` crate is frozen at 0.7.0, preserved, never yanked).
7. Publishes the GitHub Release with a clean asset table.
8. Updates the Homebrew tap formula for macOS Intel, macOS Apple Silicon, and Linux x64.
9. Opens a pull request updating `CHANGELOG.md` and `docs/RELEASE_NOTES.md`.

The docs PR happens after the tag because a tag points at an existing commit. The release page is updated immediately; repository docs are refreshed through the follow-up pull request.

## crates.io

Release tags publish the crate package to crates.io as:

```text
hekma
```

The installed binaries are `hekma` and `hkm` (one package, two commands),
so users can install them with:

```bash
cargo install hekma
```

Configure this repository secret before publishing a tag:

- `CARGO_REGISTRY_TOKEN`: crates.io API token with publish access to the `hekma` crate.

The workflow verifies that `Cargo.toml` version matches the tag without the leading `v`. If the crate version is already published, the workflow skips the publish step so release reruns stay safe.

## Publishing the Engine Crates

Everything needed to publish the embedding crates
(`hekma-engine` + `hekma-adapter-api`, plus the engine's builtin-adapter
dependency `hekma-adapters-hermes`) was prepared up front, and none of the
publish steps execute until authorized. **Every HOLD
gate below opens only on Islam's explicit go** (the standing non-negotiable:
no deployments, no releases, no tags, nothing that costs money). Until that
go (first given 2026-09-09), the internal crate manifests carried
`publish = false`; today only `hekma-conformance` does (`hekma-host` became
publishable with the v0.12.0 go). `scripts/test_automation.py` pins the
three library crates and `hekma-host` as publishable and
`hekma-conformance` as held, so an accidental flip fails CI.
This page is the whole of the publish machinery.

### The go protocol

The go is Islam's EXPLICIT statement on the epic's release-tracking issue or
PR — a drive-by "ship it" elsewhere does not open these gates. The operator
executing this runbook records the go by linking that statement in the
decision log at the end of this section, then works top-to-bottom. Any
failure that stops the chain closes the go: resuming requires
re-confirmation.

### Preconditions (all must hold before the go)

1. CI green on `main`: fmt, clippy, the 3-OS test matrix, boundary, semver,
   coverage, docs.
2. **Versions set and concrete.** The release version bump is a real commit:
   the root `[workspace.package]` `version` (inherited by the `hekma` CLI
   crate) bumped to the release version, the crate-level versions of
   `hekma-adapter-api`, `hekma-adapters-hermes`, `hekma-engine` and
   `hekma-host` each confirmed against its changes since its published
   version (any change under a crate's directory since its published
   version needs a new version: crates.io never replaces one, and the
   `hekma` CLI publish would otherwise build against the old code), and `CHANGELOG.md` / `docs/RELEASE_NOTES.md` current for
   everything shipping. The tag in step 6 goes ON that release commit.
3. **Registry identity.** `cargo login` has been run locally with an account
   that will own the `hekma-*` crate names (this is what the manual `cargo
   publish` steps authenticate with; `CARGO_REGISTRY_TOKEN` is the CI
   secret the tag workflow uses), and the one-time name-availability check
   below returned 404 (available) for every crate name not yet published
   (the three library names have been taken by these crates since
   2026-09-09).
4. **Dependency chain closed.** Every NORMAL dependency of the four
   publishable crates, and of the `hekma` CLI crate the tag publishes, is
   either external (already on crates.io) or named in this chain. For the
   libraries that is exactly `hekma-adapter-api` + `hekma-adapters-hermes`
   (both in the chain); the CLI also depends on `hekma-engine` and, since
   v0.12.0, on `hekma-host` (in the chain as step 3h). If a new internal crate has
   since become a normal dependency, add it to the chain AHEAD of its
   dependents — the recovery is always "publish the missing dependency
   first", never a `--allow` style bypass.
5. Repository settings in place: `CARGO_REGISTRY_TOKEN` (per
   [crates.io](#cratesio)) and the Homebrew tap settings per
   [Homebrew](#homebrew).
6. The semver gate green against the in-repo freeze baselines (adapter-api,
   engine) in CI.

One-time name-availability check (expect `404` = available today; a `200`
means the name is TAKEN — stop and reconcile before anything else):

```bash
for crate in hekma-adapter-api hekma-adapters-hermes hekma-engine hekma-host; do
  printf '%s: ' "$crate"
  curl -s -o /dev/null -w '%{http_code}\n' "https://crates.io/api/v1/crates/$crate"
done
```

### Safe rehearsals (purely local, allowed any time)

```bash
cargo package --list -p hekma-adapter-api
cargo package --list -p hekma-adapters-hermes
cargo package --list -p hekma-engine
cargo package --list -p hekma-host
```

`cargo package --list` builds nothing remote and contacts no registry. Even
`cargo publish --dry-run` is HELD under the standing instruction — do not run
it against the real registry without the go.

### The ordered publish-day commands

Order matters (precondition 4): crates.io refuses a package whose normal
dependencies are not already published, so the chain is adapter-api →
adapters-hermes → engine → hekma-host, each reviewed, then the
from-crates.io embedder probe and a verifying `cargo package -p hekma`
(step 4) BEFORE the tag (which releases the `hekma` CLI crate, the binaries, the
GitHub Release, and the Homebrew tap update in one automated sweep).

**Step 0 — flip the publish flags (part of the same go).** Done on
2026-09-09 for the three library crates, and in the v0.12.0 release PR
(2026-12-12) for `hekma-host`; a later release flips nothing here unless a
newly published crate joins the chain. Remove
`publish = false` from `crates/hekma-adapter-api/Cargo.toml`,
`crates/hekma-adapters-hermes/Cargo.toml`, and
`crates/hekma-engine/Cargo.toml`, and update the three PUBLISH-HELD
comments, in the release commit from precondition 2.
(`hekma-conformance` KEEPS its flag — it is the dev/test kit, nothing
published depends on it, and publishing it is a separate, undecided step.)
Note: this flip intentionally FAILS the `test_automation.py` hold-pin until
it lands as this step — that is the pin working.

**Steps 1–3h — the publishes (each IRREVERSIBLE).** crates.io versions are
immutable: there is no true delete, only yank. Before EACH publish, build and
review the exact tarball that would be uploaded:

```bash
cargo package --no-verify -p hekma-adapter-api
tar -tzf target/package/hekma-adapter-api-<version>.crate
```

(Read the version off the manifest; extract the `.crate` — a plain
`.tar.gz` — and review the file list and metadata: license file present, no
stray files, version and description match.) Release-surface changes (version bumps, RELEASE_NOTES/changelog entries, crates.io metadata) get the TWO-PASS review treatment — a primary pass plus an independent adversarial pass; see the two-pass review rule in `AGENTS.md`. Then, one at a time, each
**HOLD — requires Islam's explicit go**:

1. `cargo +stable publish --locked -p hekma-adapter-api`
2. `cargo +stable publish --locked -p hekma-adapters-hermes` (a normal
   dependency of the engine — step 3 fails without it)
3. `cargo +stable publish --locked -p hekma-engine`
3h. `cargo +stable publish --locked -p hekma-host` (from v0.12.0: a normal
   dependency of the `hekma` CLI, which the step-6 tag publishes; its only
   internal dependency is `hekma-engine`, so it follows step 3)

A transient registry error: re-running that exact step is safe (crates.io
rejects duplicates).

**Steps 3a–3c — the one-shot deprecation shims (v0.8.0 cutover, ratified
2026-09-16).** With the `hekma-*` libraries now live (steps 1–3), publish
the FINAL versions of the pre-rename names — each a one-time deprecation
shim under `deprecated/` that re-exports its renamed crate so existing
`use ktesio_*::…` paths keep compiling after `cargo update`:
`ktesio-engine` 0.3.1 → `ktesio-adapter-api` 0.1.1 →
`ktesio-adapters-hermes` 0.1.1. Review each tarball first
(`cargo package --no-verify`, as steps 1–3). NEVER publish another
version under these names, and do NOT shim the `ktesio` CLI crate (a
bin-less final version would break old `kt` binaries' harmless
`cargo install ktesio --force` reinstall). **HOLD — each publish
requires Islam's explicit go.**

**Step 4 — POST-PUBLISH VERIFY, before the tag (cheap and decisive).** Prove
the uploaded crate resolves for a real host from a FRESH out-of-tree project
with no git/path override:

```bash
cargo new /tmp/hekma-host-probe
cd /tmp/hekma-host-probe
cargo add hekma-engine@<the engine version just published>
cargo build
```

Then prove the `hekma` CLI itself, which the tag publishes, resolves and
builds against the published crates (no upload; from the repository root):

```bash
cargo package -p hekma
```

Only when the probe pulls `hekma-engine` from crates.io and compiles, and
`cargo package -p hekma` verifies against the published `hekma-engine` and
`hekma-host`, does the chain proceed — the tag below fires release
automation, and it must never fire ahead of a broken publish. Same go;
recorded checkpoint.

**Step 5 — POST-PUBLISH DOCS flip (the docs-currency gate).** On `main`,
in the same release-commit series: switch [Embedding the
engine](embedding.md)'s dependency form from the git pin to the published
version line (`hekma-engine = "<major.minor>"`) and rewrite its Availability section
from held to published; update the ONE remaining PUBLISH-HELD comment
(`hekma-conformance`'s, whose flag stays); move the held-block banners in
`CHANGELOG.md` / `docs/RELEASE_NOTES.md` into their release sections per
their placement notes. **HOLD — requires Islam's explicit go.**

**Step 6 — the tag.** `git tag vX.Y.Z && git push origin vX.Y.Z` on the
release commit — arms release automation ([What the Tag Workflow
Does](#what-the-tag-workflow-does)). **HOLD — requires Islam's explicit go.**

**Step 7 — verify the Homebrew tap formula landed** for the new tag
(automated by the tag workflow; [Homebrew](#homebrew) lists the secrets it
needs). **HOLD — requires Islam's explicit go.** If it did NOT land:
re-run the release workflow first (its crates.io publish step skips
already-published artifacts, so reruns are safe); only if that fails, render
the formula with `python3 scripts/generate_homebrew_formula.py` and push it
to `Ktesio/homebrew-tap` manually, recording the manual push in the decision
log.

### The semver-gate flip at first publish

Once each crate exists on crates.io, the CI `semver` job's per-crate loop
stops skipping it (404 → 200) and release-to-release checking arms
automatically — no workflow edit needed. The recorded default for the in-repo
freeze baselines (adapter-api at the contract-v1 freeze, the engine at the
embedding-surface freeze): **KEEP them as fast pre-publish guards** — they
run on every push and depend on no registry — and revisit (retire or keep)
deliberately at the SECOND published release, once the crates.io baseline
has proven itself. The decision lives in this section's decision log; never
widen a gate or an allowlist to make a baseline pass.

### Decision log

- **Release go (v0.13.0 + engine 0.13.0, host 0.2.0):** GRANTED 2026-12-12 —
  Islam's goal for the terminal plan reads "Apply the entire plan, go with your
  recommendations. Merge PRs you create after they go green. Finally cut a
  release."; the session transcript is the recorded artifact, as for v0.11.0
  and v0.12.0. Scope: two publishes — `hekma-engine` 0.13.0 (step 3) and
  `hekma-host` 0.2.0 (step 3h) — then the step-4 probe and `cargo package -p
  hekma`, the step-5 docs flip, the step-6 tag and the step-7 Homebrew check.
  Steps 1 and 2 skip: `hekma-adapter-api` 0.3.0 and `hekma-adapters-hermes`
  0.3.0 are on crates.io and nothing under their directories changed since
  v0.12.0 (`git diff v0.12.0 -- crates/hekma-adapter-api
  crates/hekma-adapters-hermes` is empty). Step 0 flips nothing and no crate
  joins the chain. Why `hekma-host` moves: its Control API additions changed
  it since 0.1.0 and it depends on engine 0.13.0, so the `hekma` CLI's publish
  would otherwise build against the old host code (precondition 2). The
  in-repo semver baselines (adapter-api, engine) stay where they are (KEEP,
  below; they move only at the next freeze). The coordinator executes the publishes and the
  tag only after both review passes on the release PR and green CI.

- **Release v0.13.0 — steps 1–5 executed (2026-12-13),** by the coordinator under
  the v0.13.0 go recorded above, after both review passes and green CI on the release
  PR (#577, merged as c52d12b5). `hekma-adapter-api` and `hekma-adapters-hermes` stay
  at 0.3.0 (no change since v0.12.0), so steps 1–2 publish nothing. Steps 3 and 3h,
  each tarball reviewed and secret-scanned first, published (crates.io `created_at`,
  UTC): `hekma-engine` 0.13.0 at 11:06:56, `hekma-host` 0.2.0 at 11:07:28. Step 4: the
  fresh out-of-tree probe (`cargo add hekma-engine@0.13.0`, `cargo build`) resolved
  the engine from crates.io and built green, and `cargo package -p hekma` verified
  against the published engine 0.13.0 and host 0.2.0. Step 5 is the docs-flip PR that
  carries this entry: embedding.md's Availability names the published line, and every
  banner that shipped in v0.13.0 is retitled "Shipped in v0.13.0" (moving them now
  would lose them: the tag workflow's release-docs PR replaces a `## v0.13.0` section
  wholesale). Steps 6 (the tag,
  on this PR's merge commit) and 7 (the Homebrew check) follow.

- **Release go (v0.12.0 + engine 0.12.0, adapter-api 0.3.0, adapters-hermes 0.3.0,
  host 0.1.0):** GRANTED 2026-12-12 — Islam's explicit goal set for this release
  session reads "1. Merge all when green (554 to 557) and 2. Verify/evidence Github
  Copilot, Claude, and Gemini. 3. Update docs 4. Cut release"; the release prep then
  posed two protocol questions, and Islam answered both the same day, in direct
  response: "Publish hekma-host 0.1.0" and "Yes, publish hermes 0.3.0". The session
  transcript is the recorded artifact, as for v0.11.0. Scope: the four publishes in
  order — `hekma-adapter-api` 0.3.0, `hekma-adapters-hermes` 0.3.0, `hekma-engine`
  0.12.0, `hekma-host` 0.1.0 (steps 1–3h) — the step-4 host probe, the step-5 docs
  flip, the step-6 tag and the step-7 Homebrew check. Goal items 1–3 came first:
  #554–#557 and the Copilot/Claude/Gemini run evidence (#559) are merged, and the
  docs ship in the release PR. Why each new publish: the adapters-hermes publish does
  NOT self-skip this time — its `HermesAdapter` implements adapter-api's
  `AgentAdapter` trait, and the published 0.2.0 implements the 0.2 trait, so an engine
  0.12.0 built against it fails to compile (proven by a local `cargo package` of
  adapter-api + engine at the release prep). `hekma-host` becomes publishable
  because the `hekma` CLI depends on it normally (added after v0.11.0): with it
  unpublished, the tag workflow's `cargo publish -p hekma` fails, and since that
  publish runs first in the workflow's publish job, the tag would leave the binaries
  built but no GitHub Release, no Homebrew update and no release-docs PR (decision
  17-2 had kept it unpublished until the release story decided). The ktesio-* shims
  do not repeat. The coordinator executes the publishes and the tag only after both
  review passes on the release PR and green CI.

- **Release v0.12.0 — steps 1–5 executed (2026-12-12),** by the coordinator under
  the go above, after both review passes and green CI on the release PR (#561, merged
  as 02a22c0f). Steps 1–3h, each tarball reviewed first, published (crates.io
  `created_at`, UTC): `hekma-adapter-api` 0.3.0 at 12:17:55, `hekma-adapters-hermes`
  0.3.0 at 12:18:11, `hekma-engine` 0.12.0 at 12:19:52, `hekma-host` 0.1.0 at
  12:21:50. Step 4: the fresh out-of-tree probe (`cargo add hekma-engine@0.12.0`,
  `cargo build`) resolved the engine from crates.io and built green, and
  `cargo package -p hekma` verified against the published engine 0.12.0 and host
  0.1.0. Step 5 is the docs-flip PR that carries this entry: embedding.md's
  Availability names the published line, and every banner that shipped in v0.12.0
  is retitled "Shipped in v0.12.0" (moving them now would lose them: the tag
  workflow's release-docs PR replaces a `## v0.12.0` section wholesale). Steps 6
  (the tag, on this PR's merge commit) and 7 (the Homebrew check) follow.

- **Release go (v0.11.0 + engine 0.7.0):** GRANTED 2026-10-17 — Islam's explicit go, given
  in direct response to the orchestrator's protocol question (the tree decision + the go,
  answered "1.b - 2. go" in the release-prep session that posed exactly those two items
  per this section's requirements; the session transcript is the recorded artifact).
  Decision (b) ratified: v0.11.0 ships CURRENT MAIN — the 2026-10-16/17 backlog
  clear-out (six merged story PRs through ea1a9f0) + the hekma-engine 0.7.0 additive surface — in one honest
  minor, superseding the v0.10.0 bump's audited-tree scope (#279). adapter-api 0.2.0 and
  adapters-hermes 0.2.0 are already on crates.io (their publish steps self-skip); the
  ktesio-* deprecation shims were completed at the v0.8.0 cutover and do not repeat.

- **Publish go:** GRANTED 2026-09-09 — Islam's explicit go recorded on the release-tracking issue
  [#176](https://github.com/Ktesio/hekma/issues/176) ("GO — execute steps 0–7 now", libs 0.1.0 +
  kt/tag v0.7.0, #168 dispositions ratified in the same decision round). Steps 0–7 executed by the
  orchestrator same day. The one-time name check returned 200 for all three names — reconciled as
  Islam's OWN v0.0.1 placeholder reservations (created 2026-07-03, owners verified = iMagdy), so
  the publishes supersede his own placeholders.
- **Step 7 tap push — MANUAL (2026-09-09):** the workflow's tap checkout failed on auth (the
  `HOMEBREW_TAP_TOKEN` secret no longer fetches `Ktesio/homebrew-tap` — expired/rotated token;
  renew the secret before the next release). Executed the documented fallback: formula rendered
  locally from the v0.7.0 checksums and pushed manually to `Ktesio/homebrew-tap` (53dadf0).
  Everything else in steps 0–7 ran clean; `ktesio` 0.7.0 and the three library crates are live on
  crates.io; release v0.7.0 is published with all platform binaries.
- **Semver-baseline retire-or-keep:** open by default — KEEP until revisited
  at the second published release, per the flip note above.
- **Publish go (engine 0.2.0):** GRANTED 2026-09-15 — Islam's explicit go in
  the ktesio.dev working session ("Release engine 0.2.0"), scoped to the
  ENGINE crate publish (steps 1–5) only: the tag (step 6 — the `ktesio` CLI
  release, binaries, GitHub Release, Homebrew sweep) is NOT opened by this
  go. Context: the gate forced the version (the crates.io release-to-release
  loop armed on main after `4e12ef8` and correctly demanded a bump for
  `EngineError::ResumeUnsupported`; the source bump landed as `d087ed0` with
  the two-pass record). Steps executed: package + tarball review
  (two-pass), `cargo +stable publish --locked -p ktesio-engine`, the
  from-crates.io host probe, and the step-5 docs flip. adapter-api and
  adapters-hermes stay at 0.1.0 (surfaces unchanged, semver-checked).
- **Publish go (engine 0.3.0):** GRANTED 2026-09-16 — Islam's explicit go in
  the ktesio.dev working session ("Let's go with the publish"), same scoped
  shape as the 0.2.0 go: the ENGINE crate publish only (package + two-pass
  tarball review, `cargo +stable publish --locked -p ktesio-engine`, the
  from-crates.io host probe, the docs flip); the tag (step 6) is NOT opened.
  Context: the gate forced the version (the crates.io loop's second firing —
  the detached-start surface (`DetachRefused` / `SpawnRecord.detach` /
  `ProcessBackend::adopt`) against the published 0.2.0; the source bump
  landed as `394e660`).

- **Publish go (v0.8.0 Hekma rename, full cutover):** GRANTED 2026-09-16 —
  Islam's explicit go in the ktesio.dev working session ("merged, let's
  go", then "Merged" for the name correction after the first rename merge
  was found to have merged the mistyped "Hemaka" tree; the correction
  landed as 54dc79c). Executed same day by the orchestrator:
  - `hekma-adapter-api` 0.2.0, `hekma-adapters-hermes` 0.2.0,
    `hekma-engine` 0.4.0 published (each: tarball review, `cargo +stable
    publish --locked`, registry verify) + the from-crates.io host probe
    (fresh /tmp project, `cargo add hekma-engine@0.4.0`, build — green).
  - One-shot deprecation shims published: `ktesio-engine` 0.3.1,
    `ktesio-adapter-api` 0.1.1, `ktesio-adapters-hermes` 0.1.1 (final-ever
    versions under the old names; re-export their hekma-* successors;
    lockfiles committed with this release series). The `ktesio` CLI crate
    is NOT shimmed by design.
  - Fresh in-repo semver baselines pinned to 54dc79c (the hekma correction
    merge) in ci.yml + test_automation.py together; the rename surface
    checks (old freeze revs 4119db3/49da96b) stay armed as the old-vs-new
    compat guard.
  - Step-5 docs flip: embedding.md Availability switched to the published
    hekma-* version line.
- - **Hekma rename (v0.8.0) — RATIFIED 2026-09-16** (owner decisions D1–D8,
  recorded in docs/proposals/hekma-migration-spec-draft.md): product Hekma;
  binaries `hekma` + `hkm`; `kt` dropped (clean break, D7); crate `hekma`
  (ktesio frozen at 0.7.0); libraries continue their lines (engine 0.4.0,
  adapter-api 0.2.0, adapters-hermes 0.2.0); docs canonical at
  hekma.ktesio.dev; NO compatibility window on release artifacts (D4) —
  migration via the installer for ALL old versions (D5). Semver baselines:
  the pre-rename freeze revs cannot serve same-name diffs, so the rename
  SURFACE CHECK (external consumers, scripts/rename_surface_check.sh) holds
  the line until fresh `--baseline-rev` pins land on this change's
  main-side merge SHA (post-merge follow-up, mirrored in
  scripts/test_automation.py). Two-pass review of the release surface
  completes before the tag.
- **Semver-baseline retire-or-keep — DECIDED: KEEP (2026-09-15, at the
  second published release as scheduled).** The in-repo freeze baselines
  (adapter-api @ 4119db3, engine @ bee7d48) stay as fast pre-publish guards:
  they run on every push, depend on no registry, and catch breaks BEFORE a
  publish attempt. The crates.io release-to-release loop proved itself in
  its first week — it armed on main and forced the 0.2.0 bump for the
  announced `ResumeUnsupported` extension exactly as designed. Two
  independent guards with different jobs (pre-publish vs release-to-release);
  neither was widened to make a baseline pass.

## Homebrew

Homebrew publishing updates a tap formula from the release checksums. By default, the workflow writes:

```text
Formula/hekma.rb
```

plus the tap-root `formula_renames.json` (`{"ktesio": "hekma"}`), so
`brew install|upgrade ktesio` resolves to the renamed formula and legacy
kegs migrate on upgrade. Both are written by the tag workflow (other
`formula_renames.json` entries are preserved).

to:

```text
Ktesio/homebrew-tap
```

Configure these repository settings before publishing a tag:

- `HOMEBREW_TAP_TOKEN` secret: token with write access to the tap repository.
- `HOMEBREW_TAP_REPOSITORY` variable: optional `owner/repo` override. Defaults to `<release-owner>/homebrew-tap`.
- `HOMEBREW_TAP_BRANCH` variable: optional target branch override. Defaults to `main`.

The generated formula installs the prebuilt macOS or Linux archive for the user's platform and ships the prebuilt archive for the user's platform.

## Installer Hosting

The public installer files live under:

```text
scripts/public/
```

Cloudflare Pages should serve only that isolated directory, not the full
automation-focused `scripts/` directory.

Pages configuration:

- Project: `ktesio-cli`
- Repository: `Ktesio/hekma`
- Production branch: `main`
- Build command: `exit 0`
- Output directory: `scripts/public`
- Custom domain: `cli.ktesio.dev`

Use Cloudflare Pages Git integration for this project so deployments track the
repository. The installer endpoint should be configured through the Pages
custom-domain flow before relying on DNS records alone.

The installer binary fallback resolves the latest GitHub Release, downloads the
matching archive and `.sha256` file, verifies the checksum, and installs `hekma` + `hkm`.
The canonical v0.8.0+ installer URLs add the `/hekma/` prefix
(`cli.ktesio.dev/hekma/install.sh|.ps1`); `scripts/public/_redirects` makes
those routes rewrites of the root files (single source, no duplication), and
the legacy root URLs keep serving.
Keep the asset names below stable or update `scripts/public/install.sh`,
`scripts/public/install.ps1`, and the installer tests in the same change.

## Local Dry Run

Generate release notes without publishing anything:

```bash
python3 scripts/generate_release_docs.py v0.1.0 --output-dir target/release-docs-test
```

Before the tag exists, the generator ranges `previous-tag..HEAD` — the rehearsal
matches what the tag workflow will produce for that release (after the tag
exists, the range is `previous-tag..tag` exactly).

Update local docs for inspection:

```bash
python3 scripts/generate_release_docs.py v0.1.0 --update-files
```

## Asset Names

```text
hekma-<tag>-x86_64-apple-darwin.tar.gz
hekma-<tag>-aarch64-apple-darwin.tar.gz
hekma-<tag>-x86_64-pc-windows-msvc.zip
hekma-<tag>-x86_64-unknown-linux-gnu.tar.gz
hekma-<tag>-checksums.txt
```

Each archive carries BOTH binaries (`hekma` + `hkm`). There is NO legacy
`ktesio-*` asset family (ratified no-compatibility-window decision,
2026-09-16): old `kt` self-updaters cannot reach these releases and the
curl installer is the documented migration path (docs/migration.md).
