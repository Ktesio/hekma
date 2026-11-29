+++
id = "dec-c9znhd"
kind = "decision"
title = "Architecture: AD-22 — The Run Key is the provider key the agent holds; tokens are opaque and hashed at rest"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-22 — The Run Key is the provider ...#3e0359c6"
+++

- **Binds:** FR-51, FR-52, FR-53, FR-54; AD-10, AD-20 (credential matrix), AD-26; PRD §8 (no sandbox claim), NFR-6.
- **Prevents:** the real provider key reaching an agent process; two token formats between the proxy, the Control API and the helpers; a revocation that does not apply on the next call; an agent breaking because its API key expired mid-run.
- **Rule:** **the Run Key is the virtual provider key** (ruled by Islam 2026-10-30): one token per Run, which the client presents in its provider API-key slot (`Authorization: Bearer` or `x-api-key`); the proxy identifies the Run from it and swaps in the real key. Hekma delivers it to a supervised agent through a reserved invocation-override key mapped to the agent's API-key variable (the `metering.base_url` pattern; no Adapter Contract change), and returns it from announce (AD-26, AD-28). A Run Key is valid for its Run's life and is revoked when the Run ends or on demand; it does not expire on a clock. Rotation is optional, through the separate **refresh credential**, which goes only to the announcing process or to the process the Shim launched (a relaunch gets a fresh one). Possession is the binding; there is no OS attestation, and the docs say so.
  - **Token format and handling:** `hk_run_`, `hk_ref_` and `hk_ann_` tokens are 256 random bits from the OS CSPRNG (`getrandom`), Crockford base32, held in `SecretString` from mint to delivery, shown to their holder once, and stored only as an unsalted SHA-256 hash (adequate for 256-bit tokens) using the engine's existing std-only SHA-256 — no `sha2` edge in the engine. Records, logs and events name a token by its **token id** (the first 12 hex chars of its hash), never the token. Tokens never travel in a URL path or query string, and a token may be delivered only th...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
