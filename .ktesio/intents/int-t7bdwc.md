+++
id = "int-t7bdwc"
kind = "intent"
title = "1.5: Pause and resume with honest, per-OS semantics"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md#ad65ee13"
+++

As an Operator, I want pause/resume that tells the truth about what it can guarantee for this agent on this OS, so that I never mistake a best-effort pause for a guaranteed one. (FR-7)

Acceptance checks:
ac1: Guaranteed (Unix signal). Given an adapter declaring pause: guaranteed-via-signal on Unix — i.e. Capability::Pause projects to SupportLevel::Guaranteed on the current (Unix) OsId — when I pause and resume the running instance then SI... (line 22)
ac2: Best-effort (cooperative; the Windows default per AD-4). Given an adapter declaring pause: best-effort (Capability::Pause → SupportLevel::BestEffort on the current OS) when I pause then the pause proceeds cooperatively and a visible qu... (line 24)
ac3: Unsupported (fail fast). Given an adapter declaring pause: unsupported (Capability::Pause → SupportLevel::Unsupported on the current OS, including the honest default when pause is simply not declared for this OS) when I pause then the ... (line 26)
ac4: Transition-table additions (AD-15). Pause and Resume commands and the paused state join the pure transition table: running --Pause--> paused, paused --Resume--> running. Every invalid pair (e.g. Pause on stopped/registered/paused/startin... (line 30)
ac5: Effective declaration is READ, not re-derived. The pause level is obtained from the persisted AdapterSnapshot's FULL per-OS declaration projected onto OsId::current() at read time (the 1-3 F3 mechanism), via a new supervisor/registry rea... (line 32)
ac6: CLI surface. kt agent pause <name> and kt agent resume <name> exist, drive the engine blocking() facade, and honor the output discipline (AD-12: result → stdout, diagnostics/qualifier notes → stderr). On unsupported, fail fast with a... (line 34)
ac7: Conformance fixtures prove all three levels. The fake_agent becomes observably suspendable (prints a periodic heartbeat; paused = heartbeat stops, resume = heartbeat resumes). Integration tests prove: (a) a declaration with pause guarant... (line 36)
ac8: Windows honesty stated. The Windows best-effort/cooperative pause path is BEHAVIOR-verified only on the windows-latest CI matrix (as 1-4). Locally on Unix hosts it is compile-checked only. No undocumented Windows suspend API (no NtSuspen... (line 38)

Status: done
Full text: _bmad-output/implementation-artifacts/1-5-pause-and-resume-with-honest-per-os-semantics.md
