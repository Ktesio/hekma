+++
id = "int-nc9tf5"
kind = "intent"
title = "Story 17.5: Static Linux release and the container recipe"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 17: Service Host.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Static musl `x86_64` release artifacts, checksummed, in the release matrix; `aarch64` is deferred. (line 1220)
ac2: A docs page, "running Hekma as a container supervisor", covering: - the host as the container command or as an init-supervised service; - how drain meets the container's stop grace; - state-directory placement; - the cooperative-meter caveat (NFR-6). (line 1221)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1219)
