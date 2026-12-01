+++
id = "int-ara8g8"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-41: Service Host mode"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-41: Service Host mode/#7e7f37b1"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac116: FR-41: Service Host mode — A Host can run the Engine as a long-running Service Host that owns supervision, metering listeners and enforcement continuously, and drive it through a versioned Control API (loopback by default) instead of l... (line 408)
ac117: FR-41: Supervision, crash detection, budget enforcement and event delivery run continuously while the Service Host runs. On SIGTERM the Service Host drains and stops every Agent Instance within a bounded window, and it never SIGKILLs an ... (line 413)
ac118: FR-41: Exactly one Service Host owns a state directory at a time; a second owner is refused with a clear diagnostic. When none runs, the first CLI command that needs a write or the Metering Proxy starts a local, loopback-only Service Hos... (line 418)
ac119: FR-41: The Control API binds only where configured, requires a bearer resolved through the secret mechanism, requires transport encryption beyond loopback — a non-loopback bind without both is refused at start with a clear diagnostic, ... (line 422)
ac120: FR-41: Events are available live (stream) and by cursor-based pull with one global order across event families, so a Host whose disk is ephemeral can export what it needs before the Service Host exits. (line 424)
ac121: FR-41: The Control API carries its own version and is marked unstable until a second Host validates it. (line 426)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 408)
