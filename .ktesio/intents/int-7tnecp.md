+++
id = "int-7tnecp"
kind = "intent"
title = "Story 19.2: The wire fence — a `block` Breach Action (D4, AD-7 amendment)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 19: Wire Governance for Hosts.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: *(Amended 2026-10-30.)* `block` is never a default Breach Action; once configured it always refuses, whatever the Scent-Check Mode (PRD FR-43 amendment). Built on today's per-instance listener so the waiting Host is not blocked on Epic 23; Story 23.1 carries it into the shared proxy's disposition snapshot so the fence never lapses, and 23.4 reuses its response for `reject` (AD-7, AD-26). (line 1290)
ac2: On breach, the pipeline flips a lock-free per-instance flag. (line 1295)
ac3: `forward()` refuses further model calls with a typed, non-retryable response (not 429), until the Run ends (operator stop/start); raising a ceiling un-fences a live Run once 21.6 lands. (line 1296)
ac4: The breach event and log record the fence like any action. (line 1298)
ac5: Docs state its cooperative scope (NFR-6). (line 1299)
ac6: *(Readiness 2026-10-30.)* The spec records the refusal response as the first slice of `proxy-wire v1`: a status code common SDKs do not retry, a JSON error body with a stable type and code naming dimension and scope, never content (AD-7). (line 1300)
ac7: The flag is rebuilt from the durable breach record on engine restart and adoption, as the latch is; `block` is refused at configuration on an instance with no listener (self-reported metering). (line 1303)
ac8: The new `BreachAction` variant is a semver-visible engine change: bump per the armed gate. After 21.1 the store writer sets the flag (AD-27). (line 1305)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1289)
