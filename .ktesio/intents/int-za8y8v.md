+++
id = "int-za8y8v"
kind = "intent"
title = "TCK hardening: public seams where they exist, error honesty, stage-differentiated failures, configurability"
created = "2026-11-29"
tags = ["bmad", "type-refactor", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-3-tck-hardening.md#b73d0c9c"
+++

Problem: The Conformance Test Kit reads engine STORAGE internals instead of public seams (adapter.json snapshot layout, state.db SQL, agents/<name>/logs/agent.log literals — breaks silently if engine storage changes), conflates DB errors with zero rows ("have 0" timeout reasons hide the real error), mislabels every post-registration failure as "registration failed" across all 8 sections, and is non-configurable (private 30s section timeout, fixed temp state root, no section selection) — limiting third-party CI use (Fibery 173, the four 6-4 deferred findings).

Acceptance checks:
ac1: Given a state.db that fails to open, when the usage sections run, then the section fails FAST with the open error named (no 30s "have 0" timeout) — the inverted pin proves it.
ac2: Given each pre-section stage failing, then every section of the selected set carries THAT stage's prefix (all-sections-complete preserved) — the pure-render test covers all five arms.
ac3: Given run_conformance(adapter) with no config, then behavior and report shape are byte-identical to today (hermes_tck + third_party_manifest suites green UNTOUCHED).
ac4: Given TckConfig with a subset + caller state root + custom timeout, then exactly the selected sections run over the caller's root with the caller's timeout.
ac5: No agents/<name>/logs/agent.log or state.db path literal remains outside PathLayout routing; no adapter.json read remains where a public seam exists.
ac6: Gates: fmt/clippy/workspace tests/check_docs green; tarpaulin-covered new arms.

Status: implemented
Full text: _bmad-output/implementation-artifacts/spec-15-3-tck-hardening.md
