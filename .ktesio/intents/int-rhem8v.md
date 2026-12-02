+++
id = "int-rhem8v"
kind = "intent"
title = "Adapter gallery — ten seed entries, honesty tables, CI-validated manifests"
created = "2026-12-02"
supersedes = ["int-j2h9zj"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-20-3-adapter-gallery.md#4a1411f6"
+++

Problem: A newcomer has no validated index of which agents run under Hekma today — docs/agents.md covers four agents, carries no per-capability honesty tables, and nine of the ten seed agents have no entry at all. FR-48 (Epic 20) calls for a curated adapter gallery: each seed agent a docs page with an honesty table in the Capability Declaration vocabulary, plus CI validation of every shipped manifest by the conformance kit.

Acceptance checks:
ac1: Given the gallery test on any OS lane, when a shipped manifest or page-manifest pair drifts, then the build fails with a named reason.
ac2: Given a reader opening any page, every claim carries its evidence class and vocabulary token verbatim; no planning-provenance terms (check_docs green).
ac3: Given python3 scripts/check_docs.py and npm run --prefix docs build, both pass with the 11 pages registered.
ac4: Given the TCK run for aider, the full fixed section suite passes against the PATH-shadowed fake (measure; record runtime in the PR; subset only if a lane grows past ~5 min — record which sections and why). *(Amended 2026-10-24: the kit's fixed set is what ships — the earlier "12-section" count was this spec's slip; the test asserts TckSection::ALL in fixed order, measured ≈3.9 s, no subset needed.)*

Status: done
Full text: _bmad-output/implementation-artifacts/spec-20-3-adapter-gallery.md
