+++
id = "int-gzv5xh"
kind = "intent"
title = "Deferred: A Host-opened child's external id lives in the host namespace (21-2), which does not unify with r..."
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-2-self-announce-...~2#5c9d9ceb"
+++

source_spec: spec-23-2-self-announce-run-identities-and-leases.md (Design Notes: one identity across channels) summary: A Host-opened child's external id lives in the host namespace (21-2), which does not unify with run:<parent> beneath the same parent, so a Host-opened child and a header announce of the same id beneath its parent are two Runs. evidence: domain/runs/keys.rs (open_child_as binds host/caller:<run>), domain/runs/announce.rs (AnnounceClaim::key). Trigger: a Host that opens children and lets them announce.

Deferred from: From spec-23-2 (announce and Leases) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
