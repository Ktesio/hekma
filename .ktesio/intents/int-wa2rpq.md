+++
id = "int-wa2rpq"
kind = "intent"
title = "Story 1.5: Pause and resume with honest, per-OS semantics"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want pause/resume that tells the truth about what it can guarantee for this agent on this OS, So that I never mistake a best-effort pause for a guaranteed one. (FR-7)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** an adapter declaring `pause: guaranteed-via-signal` on Unix **When** I pause and resume the running instance **Then** SIGSTOP/SIGCONT are used, states transition `running→paused→running`, and the Usage Ledger continues from where it left off (line 368)
ac2: **Given** an adapter declaring `pause: best-effort` (the Windows default per AD-4) **When** I pause **Then** the pause proceeds cooperatively and a visible qualifier is emitted in CLI text and the event payload — never a silent success (line 371)
ac3: **Given** an adapter declaring `pause: unsupported` **When** I pause **Then** the command fails fast quoting the Capability Declaration and attempts no fake pause (line 374)

Status: done
Story file: _bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md
Full text: _bmad-output/planning-artifacts/epics.md (line 360)
