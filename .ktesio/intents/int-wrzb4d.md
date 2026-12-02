+++
id = "int-wrzb4d"
kind = "intent"
title = "Deferred: Credentialed and uncredentialed announce, and proxy-access-only calls, have no Scent-Check rows yet"
created = "2026-12-01"
supersedes = ["int-ssrhqa"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-3-scent-check-mo...~3#a2c7a373"
+++

source_spec: spec-22-3-scent-check-modes.md (the I/O matrix's reserved rows) summary: Credentialed and uncredentialed announce, and proxy-access-only calls, have no Scent-Check rows yet. evidence: the matrix's reserved row. Trigger: 23.2 (announce) and 22.5 (proxy-access acceptance). partly-absorbed: story 23-2 (2026-11-13) — the announce rows are filled: an announcing call is served under every mode (enforce included) and its Run takes unscented under shadow (metering/proxy/forward.rs). Proxy-access-only calls stay with 22.5. resolved: story 22-5 (the proxy-access-only row: a hk_pxy_ cal...

Deferred from: From spec-22-3 (Scent-Check Modes) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
