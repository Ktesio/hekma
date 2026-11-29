+++
id = "int-xfv7hr"
kind = "intent"
title = "Deferred: The readiness tests' free_port() helper binds port 0, reads the port, and drops the listener"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-1-readiness-prob...~3#24fce48b"
+++

source_spec: spec-18-1-readiness-probes.md (review round 1, 2026-10-24) summary: The readiness tests' free_port() helper binds port 0, reads the port, and drops the listener — a TOCTOU window where another process can claim the port between the drop and the fake_agent's re-bind. A flake would look like a probe timeout or a bind failure in the wrong test. The std-only fix is a passed prebound TcpListener (the fake_agent inherits or re-uses it), which needs a fixture-side seam. evidence: crates/hekma-engine/tests/readiness.rs free_port() (bind 0 → local_addr → drop); crates/hekma-confor...

Deferred from: Deferred from: review round 1 of spec-18-1 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
