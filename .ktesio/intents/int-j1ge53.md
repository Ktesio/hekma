+++
id = "int-j1ge53"
kind = "intent"
title = "1.5: Pause and resume with honest, per-OS semantics"
created = "2026-12-02"
supersedes = ["int-44f50y"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md#fa46af38"
+++

As an Operator, I want pause/resume that tells the truth about what it can guarantee for this agent on this OS, so that I never mistake a best-effort pause for a guaranteed one. (FR-7)

Acceptance checks:
ac1: Guaranteed (Unix signal). Given an adapter declaring pause: guaranteed-via-signal on Unix — i.e. Capability::Pause projects to SupportLevel::Guaranteed on the current (Unix) OsId — when I pause and resume the running instance then SIGSTOP/SIGCONT are used (delivered to the whole process group), states transition running→paused→running, and the Usage Ledger continues from where it left off (ledger untouched by pause — see Dev Notes; there is no metering yet in Epic 1, so "continues from where it left off" = pause/resume do not reset or mutate any usage state).
ac2: Best-effort (cooperative; the Windows default per AD-4). Given an adapter declaring pause: best-effort (Capability::Pause → SupportLevel::BestEffort on the current OS) when I pause then the pause proceeds cooperatively and a visible qualifier is emitted in CLI text (stdout result + a stderr note) AND in the transition-event payload (a dedicated best-effort cause/field) — never a silent success.
ac3: Unsupported (fail fast). Given an adapter declaring pause: unsupported (Capability::Pause → SupportLevel::Unsupported on the current OS, including the honest default when pause is simply not declared for this OS) when I pause then the command fails fast quoting the Capability Declaration and attempts no fake pause — no state change, no process signal.

Status: done
Full text: _bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md
