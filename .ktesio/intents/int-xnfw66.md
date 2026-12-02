+++
id = "int-xnfw66"
kind = "intent"
title = "Scale substrate and the Run-scale benchmark"
created = "2026-12-02"
links = ["depends_on:int-5j6vvm", "depends_on:int-xbty4j"]
supersedes = ["int-9hh42m"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md#96caa334"
+++

Problem: Hekma claims every surface holds at a million Runs, and NFR-4's amendment says the placeholders are replaced "after the Epic 24 benchmark" — but the substrate cannot hold that load today. Every snapshot publish clones the whole RunSnapshot (RunSnapshot::with calls self.clone()), so at 1M open Runs each writer batch pays ~1M map copies on its ack path. Ended Runs never leave state.db: their rows, labels and latches accumulate forever, and 21-5's listing window is a read-side filter that hides rows without removing them — explicitly a lie until compaction exists. The calls store ...

Split into 2 parts with 18 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-4-scale-substrate-and-the-run-scale-benchmark.md
