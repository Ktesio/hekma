+++
id = "int-41zr5n"
kind = "intent"
title = "One Shim per supervised process"
created = "2026-12-02"
links = ["depends_on:int-n01c07", "depends_on:int-ve7z8z"]
supersedes = ["int-bvndpw"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md#0c5957f3"
+++

Problem: The engine process IS the supervisor: it spawns each agent into a process group / Job Object it holds, owns the stdin/stdout pipes, the raw-log redirects and the output.log tailer, and writes the write-ahead spawn record only AFTER exec plus a ~300 ms startup watch (AD-5's recorded orphan window). Whatever happens to the engine therefore happens to every agent — asymmetrically: a crashed engine leaves Unix agents alive to be adopted, while Windows agents die with it through Job kill-on-close; an adopted process loses its stdin pipe and its attributed log goes stale between comman...

Split into 2 parts with 17 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-1-one-shim-per-supervised-process.md
