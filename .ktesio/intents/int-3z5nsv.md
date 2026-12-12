+++
id = "int-3z5nsv"
kind = "intent"
title = """Deferred: SET_VERB_AFTER_HELP (hekma agent stop|pause|resume|drain --help) lists "(a child Run, a binding's..."""
created = "2026-12-12"
tags = ["bmad", "deferred", "status-open"]
source = """_bmad-output/implementation-artifacts/deferred-work.md@The set verbs' --help still gives "a chil... 50de56d6#69e412d2"""
+++

The set verbs' --help still gives "a child Run" unqualified as a Run with a wire path, and the hold-family refusal only for a Run reached "only through a Run Key". source_spec: docs-port findings item 33 (points 2 and 6, the clap text; intent int-hczvr7) summary: SET_VERB_AFTER_HELP (hekma agent stop|pause|resume|drain --help) lists "(a child Run, a binding's Run, an announced client)" as Runs with a wire path, though a child of a self-reported agent has none, and says a Run "whose calls reach the proxy only through a Run Key is refused", though a keyless Run with a keyed Run beneath it gets the same refusal. The docs pages say both correctly since this round. evidence: crates/hekma/src/lib.rs (SET_VERB_AFTER_HELP). Found from code only; a code change, left out of the docs-only PR.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
