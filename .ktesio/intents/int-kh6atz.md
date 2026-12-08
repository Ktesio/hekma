+++
id = "int-kh6atz"
kind = "intent"
title = "serde_json is upgraded past two security advisories"
created = "2026-12-08"
supersedes = ["int-bpedz4"]
paths = ["Cargo.lock"]
tags = ["security", "deps", "status-done"]
+++

CI's `audit` job began failing on every pull request on 2026-12-07: two advisories were published against serde_json 1.0.154 (RUSTSEC-2026-0649, deserializing a RawValue from a Map skips JSON validation; RUSTSEC-2026-0650, parsing a Value from untrusted input can overflow the stack), both patched in >=1.0.157. Islam approved the upgrade as its own PR on 2026-12-07 (asked directly): a lockfile-only `cargo update -p serde_json`.

Acceptance:
- ac1: `cargo audit` finds no vulnerability in Cargo.lock (the two allowed yanked-crate warnings remain).
- ac2: the repo gates pass on the upgraded lockfile.
