+++
id = "les-4teyft"
kind = "lesson"
title = "Copilot CLI updates itself: pin the version its initialize answers with"
created = "2026-12-12"
links = ["depends_on:int-sw2kgm"]
tags = ["adapters", "acp"]
+++

GitHub Copilot CLI installs newer releases in the background. During the run-verification of 2026-12-12 it moved from 1.0.84-4 (the version a Homebrew launcher pinned at 1.0.48 was serving) to 1.0.126-2 between two runs about ten minutes apart, with no operator command. `copilot --version` and the ACP `initialize` reply (`agentInfo.version`, kept in the instance's agent.log) are the only true pins. When verifying an agent that self-updates, read the version from the run's own handshake for every capture, and re-run anything that ran before an update.
