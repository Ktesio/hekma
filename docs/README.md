---
title: Hekma
description: The control plane for agent workloads — run, see and steer any AI agent. Today Hekma supervises, meters and budgets them, from a single Rust CLI.
---

# Hekma Documentation

![Hekma banner: the control plane for agent workloads](assets/hekma-banner.png)

Welcome to the Hekma docs. Hekma is **the control plane for agent workloads**: one way to run, see and steer any agent — a coding agent, a personal agent, a CrewAI or LangGraph flow, or a raw model call — from a laptop to a fleet, built so that it is never the reason prod stops. Today, in 0.13.0, it supervises, meters and budgets the agents you run, as Runs with Policies, Run Keys and wire control at its metering proxy, and [`hekma top`](top.md) shows and steers them live; the parts still in preview or planned are marked on their pages.

The public docs live at [hekma.ktesio.dev/docs](https://hekma.ktesio.dev/docs/); the [roadmap](https://hekma.ktesio.dev/docs/status/#roadmap) shows what lands next.

By *agent* these pages mean a third-party program you run for yourself that calls a model on your behalf: a personal agent such as Hermes Agent or OpenClaw, or a coding agent such as OpenCode or GitHub Copilot CLI. Hekma runs that program as a supervised, metered process; it is not a framework for writing agents.

Hekma is a [Ktesio](https://ktesio.com) project, developed in the open at [ktesio.dev](https://ktesio.dev) and released under the [Apache License 2.0](https://github.com/Ktesio/hekma/blob/main/LICENSE).

## Start Here

- [Getting started](get-started.md)
- [Installation](installation.md)
- [Command reference](commands.md)
- [Output and colour](output.md)
- [Troubleshooting](troubleshooting.md)

## The control plane

New in 0.12.0, with [`hekma top`](top.md) and its action keys new in 0.13.0. Each page marks what is a preview (key custody, the Shim) or planned (the framework helpers).

- [Runs, Control Depth, ps and top](runs.md)
- [Policies and the warn default](policies.md)
- [Run Keys and key custody](run-keys.md)
- [Attach and wire control](attach.md)

## Concepts

- [Adapter Contract](adapter-contract.md)
- [Adapter manifest (`adapter.toml`)](manifest.md)
- [Adapter gallery](adapters.md)
- [Supported agents](agents.md)
- [Embedding the engine](embedding.md)
- [Governance conformance vectors](governance.md)
- [Architecture](architecture.md)

## Design

- [Metering agents you don't control](design/metering-agents-you-dont-control.md)

## Project Workflows

- [Testing](testing.md)
- [Contributing](contributing.md)
- [Release process](release-process.md)
- [GitHub repository audit checklist](github-repository-audit-checklist.md)
- [Release notes](RELEASE_NOTES.md)
