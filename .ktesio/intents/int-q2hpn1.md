+++
id = "int-q2hpn1"
kind = "intent"
title = "An authenticated proxy beyond loopback"
created = "2026-12-02"
links = ["depends_on:int-hxb3c6", "depends_on:int-warks1"]
supersedes = ["int-qhqd7r"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md#4e3be247"
+++

Problem: The shared Metering Proxy binds 127.0.0.1 only — ProxyStartError::NonLoopback is a start error and there is no flag to widen it — so a client on another machine cannot point its base URL at Hekma at all. The hk_pxy_ proxy-access credentials story 23-1 mints through hekma binding are accepted by nothing ("nothing accepts either credential in this release"), which also leaves 23-1's issue output and docs saying so. The port-squatting risk is named in AD-22's Stated limit (another OS user binds the fixed port while no owner holds it) with the socket-activation recommendation expli...

Split into 2 parts with 18 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md
