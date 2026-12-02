+++
id = "int-12hrmh"
kind = "intent"
title = "Deferred: The Linux installer keeps handing out the glibc archive"
created = "2026-12-02"
supersedes = ["int-3kvaqq"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Linux installer keeps handing out the... 163deb5b#1fd59fab"
+++

source_spec: spec-17-5-static-linux-release-and-the-container-recipe.md (installer prefers the static musl archive on Linux — supervisor ruling 2026-10-20) summary: The Linux installer keeps handing out the glibc archive; making it PREFER the static musl archive on Linux (so plain-installed binaries also run on scratch/distroless and musl systems) is DEFERRED — the static archive stays a manual release-page download for containers/scratch. evidence: supervisor ruling 2026-10-20 (spec change log, Ask First ruling 2): switching the Linux default is a real behavioral change — scripts/public/install.sh detect_release_target (:282-295, the target detection with no musl arm; :406, the asset name) and its pinned installer tests (scripts/test_automation.py, the install prebuilt x86_64-unknown-linux-gnu (hekma + hkm) contract) would all move. Trigger: a Host asks for it.

Deferred from: implementation of spec-17-5 (2026-10-20)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
