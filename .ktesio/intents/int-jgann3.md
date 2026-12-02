+++
id = "int-jgann3"
kind = "intent"
title = "Set the Ktesio Noncommercial-Attribution License"
created = "2026-12-02"
supersedes = ["int-pr3tqz"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-set-the-noncommercial-attribution-license.md#0fc2c82b"
+++

Problem: The owner wants the license to explicitly require visible credit — any product or distribution using Ktesio must prominently credit the Ktesio project and its author, Islam Magdy — while keeping everything the current PolyForm Noncommercial 1.0.0 already provides (noncommercial use free, commercial use prohibited without the owner's prior written approval). PolyForm does not impose display credit, so the license must become a custom license: the PolyForm Noncommercial 1.0.0 terms plus an added Attribution condition. The project stays labeled source-available — never "open sou...

Acceptance checks:
ac1: Given the merged LICENSE, when reading it, then it is titled "Ktesio Noncommercial-Attribution License 1.0.0", contains the ratified Attribution section verbatim, keeps the PolyForm Noncommercial body verbatim otherwise, and retains the commercial-requires-written-approval terms.
ac2: Given the repo after the change, when grepping for "PolyForm-Noncommercial-1.0.0" and "PolyForm Noncommercial License 1.0.0" outside LICENSE's derivation note, then no stale references remain.
ac3: Given cargo +1.96.1 verify-project --workspace, then every manifest's license-file metadata resolves cleanly.
ac4: Given the Homebrew formula generator, when run, then it renders a formula whose license is :any (or equivalent valid Homebrew form) without error.
ac5: Given python3 scripts/check_docs.py, then it validates (README/docs links intact).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-set-the-noncommercial-attribution-license.md
