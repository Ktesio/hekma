+++
id = "int-2tjt54"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-41: Service Host mode"
created = "2026-11-29"
supersedes = ["int-1fm1ek"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Supervision, crash detection, budget enforcement and event delivery run continuously while the Service Host runs. On SIGTERM the Service Host drains and stops every Agent Instance within a bounded window, and it never SIGKILLs an agent on its own exit before that window ends — unless the Service Host runs in Handoff Mode (FR-55), in which case Runs stay up and a restarted Service Host reattaches. *(Amended 2026-10-30.)* (line 413)
ac2: Exactly one Service Host owns a state directory at a time; a second owner is refused with a clear diagnostic. When none runs, the first CLI command that needs a write or the Metering Proxy starts a local, loopback-only Service Host in the background and every CLI command routes through it; read-only commands work without one. *(Amended 2026-10-30, ruled by Islam.)* (line 418)
ac3: The Control API binds only where configured, requires a bearer resolved through the secret mechanism, requires transport encryption beyond loopback — a non-loopback bind without both is refused at start with a clear diagnostic, and it is how `hekma top` (FR-57) and a Hub (FR-58) reach a remote Service Host *(amended 2026-10-30)* — and returns no secrets and no raw agent output unless explicitly enabled. (line 422)
ac4: Events are available live (stream) and by cursor-based pull with one global order across event families, so a Host whose disk is ephemeral can export what it needs before the Service Host exits. (line 424)
ac5: The Control API carries its own version and is marked unstable until a second Host validates it. (line 426)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
