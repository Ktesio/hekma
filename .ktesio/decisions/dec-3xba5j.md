+++
id = "dec-3xba5j"
kind = "decision"
title = "Architecture: AD-21 — The host owns a minimal OTLP/HTTP+JSON metrics exporter; the engine stays telemetry..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-21 — The host owns a minimal OTLP...#ebdbc698"
+++

- **Binds:** FR-46; AD-2 (no new crate), AD-8 (estimate honesty crosses into telemetry), AD-10
  (header secrets), AD-14 (third consumer, same schema), AD-17/AD-18 (bounded-work rule on the
  flush task), AD-20 (host scope), PRD §6 (2026-10-23 amendment), NFR-8 (zero new runtime deps).
- **Prevents:** the heaviest dependency in workspace history (`opentelemetry` +
  `opentelemetry-otlp` + transitive) entering for a metric-only v1; telemetry back-pressure ever
  stalling supervision; an unlabeled dollar figure reaching a dashboard (AD-8's failure mode, one
  Grafana panel away); a second event dialect (metrics minted from anything other than the AD-14
  structs).
- **Rule:** the exporter is a module inside `hekma-host` (`src/otlp/`), not a new crate, not in
  the engine — the host is the telemetry adapter exactly as it is the HTTP adapter (AD-20). It
  subscribes **read-only** to the public event bus and derives every metric from the existing
  versioned AD-14 payloads; no new event kinds, no engine API change, no engine instrumentation.
  Around that:
  - **Hand-rolled, zero new runtime deps (option (a), ratified by Islam 2026-10-23).** OTLP/HTTP+JSON
    is a POST of a JSON metrics batch to `<endpoint>/v1/metrics`, serialized with in-tree
    `serde_json` over the hyper+rustls client plumbing the metering channel already proved. House
    precedents: AD-19's hand-rolled ACP client under the identical NFR-8 argument; 17-4's std-only
    SHA-256. The `cargo tree` diff is zero crates. *Alternatives:* **(b)** the otel SDK — rejected
    for v1, the standing alternative; reopen triggers: a real traces consumer (post-19.4) or a
    vendor must-have the hand-rolled path cannot meet. If a second consumer ever appears, that is
    the moment for a `TelemetrySink` port a...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
