+++
id = "int-07kktp"
kind = "intent"
title = "Deferred: frames_and_both_descriptors_cross_and_the_lock_is_the_same_lock fails now and then in a full run ..."
created = "2026-12-09"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The handoff lock test flakes in parallel ... 3ef7ff0d#1727f071"
+++

The handoff lock test flakes in parallel runs. source_spec: intent int-0m56ax (found while verifying; code untouched) summary: frames_and_both_descriptors_cross_and_the_lock_is_the_same_lock fails now and then in a full run with "released with the last copy" and passes alone; likely another test's spawned child holding an inherited copy of the lock file for a moment (not proven). evidence: crates/hekma-engine/src/backends/unix/handoff.rs. Trigger: a CI failure on it.

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
