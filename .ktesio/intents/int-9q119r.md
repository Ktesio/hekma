+++
id = "int-9q119r"
kind = "intent"
title = "Exit-code classes and the stable-window reset — declared codes relaunch or land clean; stability resets t..."
created = "2026-12-02"
supersedes = ["int-z4p2wa"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-18-3-exit-code-classes.md#d9861567"
+++

Problem: Every unrequested exit is a crash today (CrashInput::Exited → Crashed cause, plan_restart charges the consecutive-failure counter), and the only reset is a fresh operator start (spawn.rs:665). A service agent that asks its supervisor to restart it with a contract exit code (the exit-75 pattern) is indistinguishable from a crash — it charges the crash loop and can trip the 5-failure terminal; an agent that exits cleanly on a declared code is recorded as crashed; and a genuinely stable run that dies once after an hour still carries its whole failure history into the next classifi...

Acceptance checks:
ac1: Given a manifest declaring restart_requested = [75], an exit-75 run relaunches on the standard backoff with cause RestartRequested { code: 75 } and the consecutive-failure counter is byte-unchanged — and 6+ consecutive exit-75 runs still plan restarts (no crash-loop terminal).
ac2: Given RestartPolicy::Never and an exit-75 run, the instance lands terminal failed with the RestartRequested cause and NO restart plan.
ac3: Given clean = [0], a plain exit-0 run lands stopped with CleanExit { code: 0 }, settled like a requested stop, no plan.
ac4: Given a run that held running ≥ 30 s continuously, its crash charges the counter as failure #1 (reset named in the detail); below 30 s, increments as today. A pause-interval never contributes.
ac5: Given a manifest with no [exit_codes], crash classification and counter behavior are byte-identical to today (pinned).
ac6: Given handoff: the four house gates pass; coverage ≥ 95%; docs state the loop honesty and the FR-9 subsumption.

Status: review
Full text: _bmad-output/implementation-artifacts/spec-18-3-exit-code-classes.md
