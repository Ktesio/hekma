+++
id = "int-nyb6pf"
kind = "intent"
title = "9.1: Remove the legacy skill-manager command surface, modules, and tests"
created = "2026-12-02"
links = ["depends_on:int-3wcx2b", "depends_on:int-dqawfy"]
supersedes = ["int-pf50z1"]
tags = ["bmad", "story", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md#bda30e12"
+++

As the Ktesio maintainer, I want the retired skill-manager commands and every module and test that exists only to serve them deleted from the kt crate, so that the binary carries only the agent runner (plus binary self-maintenance) and no dead skill-manager code.

Split into 2 parts with 8 acceptance checks; each part is an intent this one depends on.

Status: review
Full text: _bmad-output/implementation-artifacts/9-1-remove-the-legacy-skill-manager-command-surface-and-modules.md
