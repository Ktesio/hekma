+++
id = "int-nftpsy"
kind = "intent"
title = "Deferred: Some test runs leave fake_agent processes behind, SIGSTOPped (state T), so they never reach their..."
created = "2026-12-02"
supersedes = ["int-4s2wnc"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Some test runs leave fake_agent processes... fdec9d2a#709e99ec"
+++

source_spec: spec-24-3-crash-recovery-and-registry-completeness.md (found while building phase 9) summary: Some test runs leave fake_agent processes behind, SIGSTOPped (state T), so they never reach their --linger-ms exit. 19 were found on the build machine, up to three days old, all with --emit-usage 1 --linger-ms 600000. A paused agent whose test ends without a stop keeps running stopped forever. evidence: ps -eo pid,etime,stat,command | grep debug/fake_agent. Trigger: the next test-harness pass; a TestContext drop that SIGCONTs and kills its agents, or fake_agent exiting when its parent dies.

Deferred from: From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
