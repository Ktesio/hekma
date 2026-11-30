+++
id = "int-cqy475"
kind = "intent"
title = "The shared Metering Proxy"
created = "2026-11-29"
links = ["depends_on:int-9zchkw", "depends_on:int-3zkghs"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md#a1a19e70"
+++

Problem: Every engine-observed instance gets its own loopback listener on its own port, and that listener attributes every call to "whatever Run this instance has now", by socket. A client Hekma did not start has nothing to point its base URL at, so a wire Run cannot exist; a child Run receives no calls at all (its usage is test-only); wire Runs read zero usage; block lives on a per-instance flag that dies with the listener; with a pinned --metering-listen port only one observed instance can run at all; a Run Key minted by 22.1 has no data path that reads it; and nothing writes per-call rec...

Split into 2 parts with 23 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md
