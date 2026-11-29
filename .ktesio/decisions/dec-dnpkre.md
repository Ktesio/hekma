+++
id = "dec-dnpkre"
kind = "decision"
title = "Architecture: AD-23 — One Shim per supervised process; Handoff Mode releases, never kills"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-23 — One Shim per supervised proc...#fea6c7c6"
+++

- **Binds:** FR-41, FR-54, FR-55, NFR-1, NFR-9; AD-4, AD-5, AD-12, AD-20; amends AD-4/AD-5/AD-12 per OS (see *Amendments (2026-10-30)*).
- **Prevents:** a Service Host restart, upgrade or crash killing agents; a single supervisor daemon becoming the new single point of failure; pid-based re-adoption that loses ACP pipes and Windows job semantics; another local user driving an agent through its Shim.
- **Rule:** every supervised process is launched and owned by its own **Shim** — `hekma shim`, an internal, hidden subcommand of the same binary (not a CLI surface; its protocol is versioned, AD-20) whose logic lives in `hekma-engine::shim` (OS parts under `backends/`), so a Host embedding the engine can point at any binary that calls it. The Shim detaches from the Service Host's session (`setsid` on Unix; `DETACHED_PROCESS` plus a new process group on Windows) so terminal signals never reach it. It owns the process group (Unix, as the reaping parent; `PR_SET_CHILD_SUBREAPER` on Linux, with the Shim — not the engine — reaping) or the Job Object with kill-on-close (Windows), the stdin/stdout pipes, the raw-log redirects, the `output.log` tailer, and **bypass detection** for its process tree (PRD FR-54: per OS in `backends/`, comparing the tree's TCP connections against the resolved provider-host list; an OS without an implementation reports "unavailable"). The engine reaches a Shim through a **third `ProcessBackend` implementation** whose handle is a socket / named-pipe client: spawn asks the Shim, stop/pause/poll are RPCs, adopt reconnects, and exit is pushed by the Shim.
  - **Access control:** Shim sockets live in a `0700` directory inside the state directory, with paths kept under the `sun_path` limit (a short hashed name); the Shim checks the peer's uid (`SO_PEE...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
