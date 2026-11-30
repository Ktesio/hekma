+++
id = "int-9c3jdb"
kind = "intent"
title = "Deferred: Host memory hardening is Linux-only (non-dumpable, RLIMIT_CORE 0)"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-2-key-custody.md...~3#d54b1d15"
+++

source_spec: spec-22-2-key-custody.md (Ask First O10) summary: Host memory hardening is Linux-only (non-dumpable, RLIMIT_CORE 0); macOS and Windows are documented, not set. evidence: backends/unix harden_host_memory under target_os = "linux"; the hosting docs' per-OS table. Trigger: a macOS or Windows host deployment that needs it (PT_DENY_ATTACH and the WER exclusion are the candidates).

Deferred from: From spec-22-2 (key custody, a preview) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
