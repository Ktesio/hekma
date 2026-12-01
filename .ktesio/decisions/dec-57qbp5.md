+++
id = "dec-57qbp5"
kind = "decision"
title = "Metering proxy start-check failures: one variant per cause, and BindMissesLoopback is only a specific address"
created = "2026-12-01"
links = ["touches:dec-k0978p"]
supersedes = ["dec-nv7nng"]
paths = ["crates/hekma-engine/src/metering/proxy/mod.rs"]
tags = ["docs-port-findings"]
+++

Decision: supersedes dec-nv7nng where it maps a failed `[::]` start probe to `BindMissesLoopback`. Each start failure has its own variant and text, and `BindMissesLoopback` now means one thing: a specific address beyond loopback, refused before anything binds (host: exit 2, InvalidOptions).

Current variants for a wildcard bind (see dec-k0978p for the runtime posture: the host keeps serving, the note and GET /v0/proxy `error` say why, engine-observed starts are refused): `Ipv6OnlyWildcard` (`[::]` whose 127.0.0.1 gets no answer on an IPv6-only stack), `LoopbackUnanswered` (0.0.0.0 whose 127.0.0.1 gets no answer to the start check), `LoopbackHeldElsewhere` (another process holds 127.0.0.1:P and would receive agents' calls and keys). The rest of dec-nv7nng stands: a loopback bind advertises itself, and only a wildcard is accepted beyond loopback.

The open-time note (`start_failure_note`) adds a remedy only to the bind errors; every other error already ends with its own, so the note adds only "Agents that meter through it cannot start until that is fixed." The full text of each is pinned in a unit test.
