+++
id = "int-dm9d65"
kind = "intent"
title = "Deferred: The recently-revoked set (Run Keys revoked in the last 24 hours, told apart from unknown ones) is..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~5#615f0118"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Identification) summary: The recently-revoked set (Run Keys revoked in the last 24 hours, told apart from unknown ones) is bounded at 100 000 hashes, oldest out; past that an older revoked key answers "unknown". evidence: domain/runs/snapshot.rs (RevokedSet, RECENTLY_REVOKED_MAX), pinned by the_revoked_set_keeps_at_most_its_bound_oldest_out. Trigger: story 24.4 (snapshot scale).

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
