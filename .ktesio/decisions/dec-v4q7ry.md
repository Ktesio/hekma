+++
id = "dec-v4q7ry"
kind = "decision"
title = "Architecture: AD-19 — The engine speaks ACP as a client for the builtin acp kind"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-19 — The engine speaks ACP as a c...#45283118"
+++

- **Binds:** the `acp` builtin kind end to end; AD-4 (no per-OS cfg outside `backends/` — ndJSON/JSON-RPC framing is OS-uniform), AD-7 (metering), AD-8 (estimate honesty), AD-12 (engine-owned interaction/log capture), AD-13 (tokio tasks, bounded lock holds per AD-17/AD-18), AD-18; NFR-6 (no sandbox claims), NFR-8 (lean dependencies); resolves Epic 14 (Sprint Change Proposal 2026-09-19-acp, decisions D1–D8).
- **Prevents:** per-agent bespoke integration cost for every ACP-speaking agent (the friction this AD exists to delete); the frozen adapter contract v1 being re-opened for a transport concern (builtins do not negotiate — epic-6 retro B3 precedent); billing-grain dishonesty via ACP (the protocol's `usage_update` is CONTEXT-grain — used/size — and must never be minted into the billing ledger); silent loss of cached tokens (the pipeline-wide gap: parse ignored `prompt_tokens_details`, `Rate` had no cached price, the ledger no column).
- **Rule:** the engine runs an ACP **client** over the child's stdio — newline-delimited JSON-RPC 2.0 (UTF-8, one message per line, stdout purity), hand-rolled over `serde_json` (NO new crates; the official SDK rejected for v1 under NFR-8 — churn vs. the single-integer protocol version; revisit when the End-Turn Token Usage RFD lands). Client capabilities advertised = the protocol default (no fs/terminal/elicitation; D3); incoming `session/request_permission` is answered denied + one surfaced diagnostic. Version posture: negotiate at `initialize` (client offers its latest; tolerate the pinned set {1}; counter outside it → close with a surfaced, traffic-free error). Lifecycle mapping: `send` = one `session/prompt` (returns after the bounded write; the turn completes asynchronously — `send`'s latency contract stays const...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
