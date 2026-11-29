+++
id = "int-j1xxt6"
kind = "intent"
title = "Deferred: The installer has neither a version pin nor a musl target knob"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-2-agents-in-ci.m...#b4c40bf9"
+++

source_spec: spec-20-2-agents-in-ci.md (installer version pin / musl target knob) summary: The installer has neither a version pin nor a musl target knob — scripts/public/install.sh resolves the LATEST release and hands out the glibc archive only — so a CI workflow wanting a reproducible, checksum-verified binary must download the static musl archive directly (curl + sha256sum -c, the docs/agents-in-ci.md recipe) instead of using the installer. Growing the knob touches the installer contract (a public release surface) and its pinned installer tests (test_automation.py's install contract...

Deferred from: Deferred from: implementation of spec-20-2-agents-in-ci (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
