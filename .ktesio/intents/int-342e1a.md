+++
id = "int-342e1a"
kind = "intent"
title = 'Deferred: a child held with no hold of its own under a held ancestor is refused "held by parent … until t...'
created = "2026-12-12"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A set resume or release refused, at plan ... 2eacebb6#42895c37"
+++

A set resume or release refused, at plan time, a child held only by its parent, even when the same set resumed that parent. source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj) summary: a child held with no hold of its own under a held ancestor is refused "held by parent … until that ancestor resumes" when the set plans, from the state before any member acts. If the same set resumes or releases that ancestor, the child ends active under a refused row (exit 4): the same stale answer the still_parked fix removed, on a refused row. The ruling kept refusals as they are, so this needs Islam's call. evidence: crates/hekma-engine/src/engine.rs (plan_run_verb, the held-ancestor refusal) and crates/hekma-engine/src/domain/runs/dispositions.rs (apply, the release arm). Found from code only. evidence: a_set_resume_lifts_a_child_held_only_by_a_run_the_set_resumes failed with left: [("run_R2_00", "resumed", None), ("run_01M9KGA61HHD39Z6J83YMP3C55", "refused", Some("verb-unavailable"))] right: [("run_R2_00", "resumed", None), ("run_01M9KGA61HHD39Z6J83YMP3C55", "resumed", None)], and a_set_release_frees_a_child_held_only_by_a_run_the_set_releases with left: [("run_L2_0", […] it was refused). resolved: docs-port findings item 32 (point 1, intent int-2278v7), Islam's ruling dec-qdv10h (extends dec-j6cet5): act_set (resume) and disposition_set (release) defer a member that is refused alone but passes Engine::plan_run_verb_in_set / plan_disposition_in_set (every Run above it that holds it is a member the set lifts); it acts after every other member, planned again at its turn, and a Run found freed answers resumed or released. --dry-run uses the same planners. 2026-12-11
(153 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
