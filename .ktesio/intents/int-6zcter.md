+++
id = "int-6zcter"
kind = "intent"
title = "Deferred: Real Windows Ctrl+C e2e for the host needs a console-event harness"
created = "2026-12-02"
supersedes = ["int-krxr44"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Real Windows Ctrl+C e2e for the host need... 8b61d75f#3cfbe059"
+++

source_spec: spec-17-2-hekma-serve-the-long-running-host.md (review round 1, 2026-10-19) summary: Real Windows Ctrl+C e2e for the host needs a console-event harness — the serve CLI e2e's POSIX legs use kill/SIGTERM shapes that have no Windows equivalent a test can inject without a helper that attaches to the child's console and fires CTRL_C_EVENT; on Windows the same host surface is exercised by the signal-injected factory tests (the lib-level serve_with_signal runs with an immediate factory) and by the real ctrl_c stream registration, but no test drives a REAL console event into a serving child. evidence: crates/hekma/tests/serve_cli.rs (the is_windows runtime-skip arms); crates/hekma-host/src/signals.rs (the windows arm registers the real handler; only the event injection is missing). Trigger: the first Windows-specific serve-shutdown defect — build the console-event harness (a helper that GenerateConsoleCtrlEvent(CTRL_C_EVENT) into a shared-console child) rather than arguing the path works.

Deferred from: three-layer review of spec-17-2 (2026-10-19)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
