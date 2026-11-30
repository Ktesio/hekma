+++
id = "int-70db90"
kind = "intent"
title = "Deferred: Response redaction scans the buffered response"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-2-key-custody.md...~2#0c2cc571"
+++

source_spec: spec-22-2-key-custody.md (Design Notes: the strip/insert set and response redaction) summary: Response redaction scans the buffered response; it moves to a sliding window when incremental relay ships. evidence: metering/proxy/forward.rs redact_response over the whole buffered body; the proxy asks for accept-encoding: identity under custody so the bytes are readable. Trigger: incremental streaming relay.

Deferred from: From spec-22-2 (key custody, a preview) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
