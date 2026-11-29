+++
id = "int-krxr44"
kind = "intent"
title = "Deferred: Real Windows Ctrl+C e2e for the host needs a console-event harness"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-17-2-hekma-serve-th...#8171e445"
+++

source_spec: spec-17-2-hekma-serve-the-long-running-host.md (review round 1, 2026-10-19) summary: Real Windows Ctrl+C e2e for the host needs a console-event harness — the serve CLI e2e's POSIX legs use kill/SIGTERM shapes that have no Windows equivalent a test can inject without a helper that attaches to the child's console and fires CTRL_C_EVENT; on Windows the same host surface is exercised by the signal-injected factory tests (the lib-level serve_with_signal runs with an immediate factory) and by the real ctrl_c stream registration, but no test drives a REAL console event into a servin...

Deferred from: Deferred from: three-layer review of spec-17-2 (2026-10-19)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
