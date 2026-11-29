+++
id = "dec-tfbp5t"
kind = "decision"
title = "Architecture: AD-10 — Secrets are indirections resolved through SecretResolver; SecretString everywhere a..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-10 — Secrets are indirections res...#a240cf46"
+++

- **Binds:** FR-14, NFR-6
- **Prevents:** plaintext keys in config files, logs, events, or `--json` output.
- **Rule:** config references secrets as `secret:NAME`; v1 resolvers: process env and the engine secrets file (mode 0600). Resolved values live only in a `SecretString` newtype that redacts `Display`/`Debug` and is skipped/masked in serialization. OS-keychain is a Deferred resolver behind the same port.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
