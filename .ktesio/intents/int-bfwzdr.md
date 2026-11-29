+++
id = "int-bfwzdr"
kind = "intent"
title = "Deferred: Bus delivery is at-most-once in the crash window"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~12#00516d7f"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-2-subscribe-to-engine-events-with-stable-schemas.md summary: Bus delivery is at-most-once in the crash window — a process crash between a durable event append and its bus publish loses that ONE event from the stream (the durable logs stay complete). A resync/gap-detection helper (e.g. a per-instance commit cursor a host could use to detect a gap and re-read through the query APIs) is DEFERRED, not built in-story. evidence: EC1-3 crash-window findings on the 7-2 review triage. Append-then-publish is the story's ratified order ("neve...

Deferred from: Deferred from: implementation of spec-7-2-subscribe-to-engine-events-with-stable-schemas (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
