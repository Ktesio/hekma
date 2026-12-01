+++
id = "int-44f50y"
kind = "intent"
title = "1.5: Pause and resume with honest, per-OS semantics"
created = "2026-12-01"
supersedes = ["int-t7bdwc"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md#02ca72a1"
+++

As an Operator, I want pause/resume that tells the truth about what it can guarantee for this agent on this OS, so that I never mistake a best-effort pause for a guaranteed one. (FR-7)

Acceptance checks:
ac1: Guaranteed (Unix signal). Given an adapter declaring pause: guaranteed-via-signal on Unix — i.e. Capability::Pause projects to SupportLevel::Guaranteed on the current (Unix) OsId — when I pause and resume the running instance then SI... (line 22)
ac2: Best-effort (cooperative; the Windows default per AD-4). Given an adapter declaring pause: best-effort (Capability::Pause → SupportLevel::BestEffort on the current OS) when I pause then the pause proceeds cooperatively and a visible qu... (line 24)
ac3: Unsupported (fail fast). Given an adapter declaring pause: unsupported (Capability::Pause → SupportLevel::Unsupported on the current OS, including the honest default when pause is simply not declared for this OS) when I pause then the ... (line 26)

Status: done
Full text: _bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md
