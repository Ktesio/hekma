+++
id = "int-94k4zq"
kind = "intent"
title = "Host-provided diagnostic sink"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-open"]
source = "_bmad-output/implementation-artifacts/spec-10-2-host-provided-diagnostic-sink.md#ea7a0a51"
+++

Problem: The engine writes two operational diagnostics straight to stderr with eprintln! (the DC-10 memory-delivery notice and the enforcement breadcrumb — the only two, pinned by embed_clean's audit allowlist). A host embedding the engine owns stderr; uninvited writes pollute it and force the audit allowlist to exist. Retro item (7-3 deferred, ratified in the epic review round).

Acceptance checks:
ac1: Given a sink installed, when the two diagnostics fire, then the sink receives their exact texts and stderr stays silent.
ac2: Given no sink, when the diagnostics fire, then stderr output is byte-identical to today's.
ac3: Given the audit, when any production eprintln! appears or disappears, then CI fails (teeth retained in the new shape).
ac4: Given the workspace battery, then everything passes.

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/spec-10-2-host-provided-diagnostic-sink.md
