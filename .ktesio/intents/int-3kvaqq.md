+++
id = "int-3kvaqq"
kind = "intent"
title = "Deferred: The Linux installer keeps handing out the glibc archive"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-17-5-static-linux-r...~2#a1893a58"
+++

source_spec: spec-17-5-static-linux-release-and-the-container-recipe.md (installer prefers the static musl archive on Linux — supervisor ruling 2026-10-20) summary: The Linux installer keeps handing out the glibc archive; making it PREFER the static musl archive on Linux (so plain-installed binaries also run on scratch/distroless and musl systems) is DEFERRED — the static archive stays a manual release-page download for containers/scratch. evidence: supervisor ruling 2026-10-20 (spec change log, Ask First ruling 2): switching the Linux default is a real behavioral change — scripts/pub...

Deferred from: Deferred from: implementation of spec-17-5 (2026-10-20)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
