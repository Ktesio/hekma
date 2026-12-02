//! What the crash-detection reaper says when part of it panics.
//!
//! The reaper's tick runs its work as separate tasks: the provider-host
//! refresh, the poll, and each delayed restart. A panic in one of them used
//! to end with `let _ =` or `unwrap_or_default()`: the default panic-hook
//! line on stderr and nothing on the diagnostic sink an embedder or the
//! Service Host reads. These notes put each panic on that sink (surfaced,
//! not silent). A failing stretch is reported once, with repeats counted
//! and reported when the part works again, so a lock a panic poisoned
//! cannot repeat the note four times a second.

use tokio::task::JoinError;

/// The part of the reaper's tick a panic came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReaperPart {
    /// The poll, or the tick around it: crash detection itself.
    Poll,
    /// The provider-host list refresh pushed to live Shims.
    BypassRefresh,
}

impl ReaperPart {
    fn panicked(self, payload: &str) -> String {
        match self {
            ReaperPart::Poll => format!(
                "crash detection panicked ({payload}): until it runs cleanly again, no agent \
                 crash is noticed and nothing is restarted. Restart the host to recover, and \
                 report this"
            ),
            ReaperPart::BypassRefresh => format!(
                "refreshing the provider-host list for Shims panicked ({payload}): live Shims \
                 keep their last list until a refresh succeeds. Report this if it repeats"
            ),
        }
    }

    fn recovered(self, repeats: u64) -> String {
        let what = match self {
            ReaperPart::Poll => "crash detection runs cleanly again",
            ReaperPart::BypassRefresh => "the provider-host list refreshes cleanly again",
        };
        match repeats {
            0 => format!("{what}"),
            1 => format!("{what}, after 1 more panic"),
            n => format!("{what}, after {n} more panics"),
        }
    }
}

/// One part's failing stretch.
#[derive(Debug, Default)]
struct Stretch {
    failing: bool,
    repeats: u64,
}

/// The reaper's panic notes, kept across ticks.
#[derive(Debug, Default)]
pub(crate) struct ReaperWatch {
    poll: Stretch,
    refresh: Stretch,
}

impl ReaperWatch {
    /// Read one finished run of `part`: its value when it ran cleanly, and
    /// the note to emit, if any (the first panic of a stretch, or the first
    /// clean run after one). A cancelled task (the runtime shutting down) is
    /// neither a value nor a note.
    pub(crate) fn outcome<T>(
        &mut self,
        part: ReaperPart,
        outcome: Result<T, JoinError>,
    ) -> (Option<T>, Option<String>) {
        let stretch = match part {
            ReaperPart::Poll => &mut self.poll,
            ReaperPart::BypassRefresh => &mut self.refresh,
        };
        match outcome {
            Ok(value) if stretch.failing => {
                let repeats = std::mem::take(&mut stretch.repeats);
                stretch.failing = false;
                (Some(value), Some(part.recovered(repeats)))
            }
            Ok(value) => (Some(value), None),
            Err(err) if err.is_panic() && stretch.failing => {
                stretch.repeats += 1;
                (None, None)
            }
            Err(err) if err.is_panic() => {
                stretch.failing = true;
                (None, Some(part.panicked(&panic_text(err))))
            }
            Err(_) => (None, None),
        }
    }
}

/// The note for a delayed restart that panicked. Each restart is its own
/// plan (one per crash, after its backoff), so each panic is reported.
pub(crate) fn restart_panicked(name: &str, err: JoinError) -> Option<String> {
    err.is_panic().then(|| {
        format!(
            "{name}: the restart after its crash panicked ({}): the agent was not restarted. \
             Start it with `hekma agent start {name}`, and report this",
            panic_text(err)
        )
    })
}

/// The note for the reaper's own task ending in a panic (outside the parts
/// it runs as tasks of their own). Nothing restarts it, so the note says the
/// host must.
pub(crate) fn reaper_stopped(err: JoinError) -> Option<String> {
    err.is_panic().then(|| {
        format!(
            "crash detection stopped: its task panicked ({}). No agent crash is noticed and \
             nothing is restarted until the host restarts. Restart it, and report this",
            panic_text(err)
        )
    })
}

/// A panic's message, when it carried a string one.
fn panic_text(err: JoinError) -> String {
    let Ok(payload) = err.try_into_panic() else {
        return "no message".to_string();
    };
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panicked(message: &'static str) -> JoinError {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async move { tokio::spawn(async move { panic!("{message}") }).await })
            .unwrap_err()
    }

    fn cancelled() -> JoinError {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let task = tokio::spawn(std::future::pending::<()>());
            task.abort();
            task.await
        })
        .unwrap_err()
    }

    #[test]
    fn a_poll_panic_is_reported_once_with_its_message_and_its_recovery_counts_the_repeats() {
        let mut watch = ReaperWatch::default();
        let first = watch
            .outcome::<()>(ReaperPart::Poll, Err(panicked("registry mutex poisoned")))
            .1
            .expect("the first panic is reported");
        assert!(
            first.contains("crash detection panicked (registry mutex poisoned)"),
            "{first}"
        );
        assert!(first.contains("nothing is restarted"), "{first}");
        assert!(first.contains("Restart the host"), "{first}");
        for _ in 0..3 {
            assert_eq!(
                watch
                    .outcome::<()>(ReaperPart::Poll, Err(panicked("again")))
                    .1,
                None,
                "a repeat inside the stretch is counted, not reported"
            );
        }
        assert_eq!(
            watch.outcome(ReaperPart::Poll, Ok(())).1.as_deref(),
            Some("crash detection runs cleanly again, after 3 more panics")
        );
        assert_eq!(
            watch.outcome(ReaperPart::Poll, Ok(())).1,
            None,
            "clean runs say nothing"
        );
        assert!(
            watch
                .outcome::<()>(ReaperPart::Poll, Err(panicked("later")))
                .1
                .is_some(),
            "a new stretch is reported again"
        );
        assert_eq!(
            watch.outcome(ReaperPart::Poll, Ok(())).1.as_deref(),
            Some("crash detection runs cleanly again")
        );
    }

    #[test]
    fn the_refresh_and_the_poll_keep_their_own_stretches() {
        let mut watch = ReaperWatch::default();
        assert!(watch
            .outcome::<()>(ReaperPart::Poll, Err(panicked("poll")))
            .1
            .is_some());
        let refresh = watch
            .outcome::<()>(ReaperPart::BypassRefresh, Err(panicked("dns")))
            .1
            .expect("a refresh panic is reported while the poll is failing");
        assert!(
            refresh.contains("provider-host list for Shims panicked (dns)"),
            "{refresh}"
        );
        assert!(refresh.contains("keep their last list"), "{refresh}");
        assert_eq!(
            watch
                .outcome(ReaperPart::BypassRefresh, Ok(()))
                .1
                .as_deref(),
            Some("the provider-host list refreshes cleanly again")
        );
        assert_eq!(
            watch
                .outcome::<()>(ReaperPart::Poll, Err(panicked("poll")))
                .1,
            None,
            "the poll's stretch is still open"
        );
        assert_eq!(
            watch.outcome(ReaperPart::Poll, Ok(())).1.as_deref(),
            Some("crash detection runs cleanly again, after 1 more panic")
        );
    }

    #[test]
    fn a_cancelled_task_is_not_a_panic() {
        let mut watch = ReaperWatch::default();
        assert_eq!(
            watch.outcome::<()>(ReaperPart::Poll, Err(cancelled())).1,
            None
        );
        assert_eq!(watch.outcome(ReaperPart::Poll, Ok(())).1, None);
        assert_eq!(restart_panicked("bot", cancelled()), None);
    }

    #[test]
    fn a_restart_panic_names_the_agent_and_how_to_start_it() {
        let note = restart_panicked("bot", panicked("spawn failed")).unwrap();
        assert_eq!(
            note,
            "bot: the restart after its crash panicked (spawn failed): the agent was not \
             restarted. Start it with `hekma agent start bot`, and report this"
        );
    }

    #[test]
    fn the_reaper_task_ending_in_a_panic_says_the_host_must_restart() {
        let note = reaper_stopped(panicked("tick")).unwrap();
        assert!(
            note.starts_with("crash detection stopped: its task panicked (tick)"),
            "{note}"
        );
        assert!(note.contains("until the host restarts"), "{note}");
        assert_eq!(
            reaper_stopped(cancelled()),
            None,
            "an aborted reaper (engine drop) is quiet"
        );
    }

    #[test]
    fn a_panic_with_no_string_message_says_so() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let err = rt
            .block_on(async { tokio::spawn(async { std::panic::panic_any(7_u8) }).await })
            .unwrap_err();
        let note = restart_panicked("bot", err).unwrap();
        assert!(note.contains("panicked (no message)"), "{note}");
    }
}
