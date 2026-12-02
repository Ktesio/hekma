+++
id = "int-8ebmvx"
kind = "intent"
title = "Per-call records for Hosts"
created = "2026-12-02"
links = ["depends_on:int-3bb4kz", "depends_on:int-0966mc"]
supersedes = ["int-3anqje"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md#a9e04da5"
+++

Problem: The shared Metering Proxy (23.1) writes one content-free record per proxied call into the calls store, and nothing reads it. A Host that runs agent workloads through Hekma cannot see which calls a Run made, which key made them, how each was answered (passed, refused by the block fence, an upstream error, a client that hung up), how long they took or what they used; it can only see the Run's rolled-up usage. It cannot answer "why did that call fail" or "which calls did this Run Key make", and the embedder has no facade method for any of it. The records also have no stated contract f...

Split into 2 parts with 17 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-19-4-per-call-records-for-hosts.md
