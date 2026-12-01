+++
id = "dec-ypams4"
kind = "decision"
title = "Port-squatting guidance no longer recommends socket activation, which Hekma cannot accept"
created = "2026-12-01"
paths = ["docs/metering-proxy.md", "crates/hekma-host/src/lib.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Decision: the port-squatting note and docs stop recommending socket activation; they say Hekma does not take sockets from systemd or launchd.

Evidence: no code reads LISTEN_FDS, sd_listen_fds or launchd's check-in; the only inherited listener is the `hekma serve --upgrade` hand-over from the host being replaced (InheritedListener, spec 24-2). A socket unit or plist on the proxy's port therefore makes Hekma's own bind fail. Spec 22-5 and AD-20 had recommended socket activation; that recommendation is dropped until Hekma can accept an activated socket (a possible later story: read LISTEN_FDS and launchd's `launch_activate_socket` in place of bind). Remaining mitigations in the note: a machine you do not share, or a privileged port.
