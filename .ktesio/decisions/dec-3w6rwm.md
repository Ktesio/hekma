+++
id = "dec-3w6rwm"
kind = "decision"
title = "Change proposal: Control-Plane Pivot"
created = "2026-11-29"
tags = ["bmad", "change-proposal", "status-approved"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-10-30-control-plane-pivot.md#3ff70c33"
+++

Status: APPROVED by Islam 2026-10-30, as recommended: D1(a) warn default, D2(a), D3(a), D4 left open for

## Section 1 — Issue Summary
**Problem.** Hekma's adoption story leads with cost enforcement: token and dollar budgets that pause or stop an
agent. That is not enough reason to adopt it. The agents it supervises today (OpenCode, Hermes, ACP tools) are
individual-level tools, while businesses build agent workloads with in-process frameworks (CrewAI, LangGraph)
and fear exactly what Hekma does by default: a production workflow paused on a cost threshold.

**Decision from the trigger session.** The accepted value proposition:

> Hekma is the control plane for agent workloads — one way to run, see and steer any agent (CrewAI, LangGraph,
> Hermes, OpenCode or a raw model call), from a laptop to a fleet, without ever being the reason prod stops.

**Principles set by Islam:** signal, don't kill (make it loud); run duration never changes how a run behaves;
callers cannot override non-negotiables; one consistent interface regardless of agent tech; scale to millions of
runs; CLI for emergencies, API + OTel for daily work; scent check off / shadow / enforce.

**Continuity, not reversal.** PRD §1 already says "consistency itself is the product. Agents become
interchangeable workloads." The pivot keeps that bet and widens *what* counts as a workload (in-process framework
runs, raw model calls) and *where* it runs (not only processes Hekma spawned). Everything shipped stays valid as
the deepest control rung, "supervised".

**Evidence.** User pains recorded in the session: Hermes bypasses Hekma by calling the provider directly;
LiteLLM shows usage but cannot control a specific session; framework teams cannot adopt a tool that may pause
prod; a Hekma restart stops every own...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-10-30-control-plane-pivot.md
