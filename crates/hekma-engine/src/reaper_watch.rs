//! What the crash-detection reaper says when part of it panics.
//!
//! The reaper's tick runs its work as separate tasks: the provider-host
//! refresh, the poll, and each delayed restart. A panic in one of them used
//! to end with `let _ =` or `unwrap_or_default()`: the default panic-hook
//! line on stderr and nothing on the diagnostic sink an embedder or the
//! Service Host reads. These notes put each panic on that sink (surfaced,
//! not silent).
//!
//! Most of that work runs under the engine's registry and supervisor
//! locks, so a panic there usually poisons them for good: every later
//! engine call panics too, the host can no longer serve a command, and only
//! a new process recovers. The reaper checks for that after each panic and
//! says so plainly, once, then stops (polling a poisoned engine would only
//! panic four times a second). A panic that leaves the locks whole is
//! reported once per failing stretch, and again when the part runs cleanly.

use tokio::task::JoinError;

/// The longest panic message a note quotes.
const PAYLOAD_LIMIT: usize = 200;

/// The part of the reaper's tick a panic came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReaperPart {
    /// The poll: crash detection itself.
    Poll,
    /// The provider-host list refresh pushed to live Shims.
    BypassRefresh,
}

impl ReaperPart {
    fn cause(self, payload: &str) -> String {
        match self {
            ReaperPart::Poll => format!("crash detection panicked ({payload})"),
            ReaperPart::BypassRefresh => {
                format!("refreshing the provider-host list for Shims panicked ({payload})")
            }
        }
    }

    fn panicked(self, payload: &str) -> String {
        let cause = self.cause(payload);
        match self {
            ReaperPart::Poll => format!(
                "{cause}: no agent crash is noticed and nothing is restarted until a poll \
                 succeeds. Report this"
            ),
            ReaperPart::BypassRefresh => format!(
                "{cause}: live Shims keep the list they have until the next refresh pushes \
                 one. Report this if it repeats"
            ),
        }
    }

    fn recovered(self, repeats: u64) -> String {
        let what = match self {
            ReaperPart::Poll => "crash detection runs cleanly again",
            ReaperPart::BypassRefresh => "the provider-host list refreshes cleanly again",
        };
        match repeats {
            0 => what.to_string(),
            1 => format!("{what}, after 1 more panic"),
            n => format!("{what}, after {n} more panics"),
        }
    }
}

/// The note for an engine whose state a panic left unusable: `cause` says
/// which panic, when the reaper saw it.
pub(crate) fn engine_lost(cause: &str) -> String {
    format!(
        "{cause}, and the engine's state is now unusable: every command to this host fails \
         and crash detection has stopped. End the host's process (for a Service Host, \
         `control.json` names its pid) and start it again, then check your agents with \
         `hekma agent list`. Report this"
    )
}

/// The cause [`engine_lost`] names when the panic was not the reaper's.
pub(crate) const EARLIER_PANIC: &str = "an engine call panicked earlier";

/// One finished run of a reaper part, read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome<T> {
    /// What the part returned, when it ran cleanly.
    pub(crate) value: Option<T>,
    /// The note to emit, if any.
    pub(crate) note: Option<String>,
    /// The engine is lost: emit the note and stop the reaper.
    pub(crate) stop: bool,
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
    /// Read one finished run of `part`. `engine_lost`: the engine's locks
    /// were poisoned when the run ended. A panic then is the end of the
    /// engine (one note, then stop); otherwise the first panic of a stretch
    /// and the first clean run after one each make a note. A cancelled task
    /// (the runtime shutting down) is neither a value nor a note.
    pub(crate) fn outcome<T>(
        &mut self,
        part: ReaperPart,
        outcome: Result<T, JoinError>,
        engine_lost: bool,
    ) -> Outcome<T> {
        let stretch = match part {
            ReaperPart::Poll => &mut self.poll,
            ReaperPart::BypassRefresh => &mut self.refresh,
        };
        let (value, note, stop) = match outcome {
            Ok(value) if stretch.failing => {
                let repeats = std::mem::take(&mut stretch.repeats);
                stretch.failing = false;
                (Some(value), Some(part.recovered(repeats)), false)
            }
            Ok(value) => (Some(value), None, false),
            Err(err) if err.is_panic() && engine_lost => (
                None,
                Some(self::engine_lost(&part.cause(&panic_text(err)))),
                true,
            ),
            Err(err) if err.is_panic() && stretch.failing => {
                stretch.repeats += 1;
                (None, None, false)
            }
            Err(err) if err.is_panic() => {
                stretch.failing = true;
                (None, Some(part.panicked(&panic_text(err))), false)
            }
            Err(_) => (None, None, false),
        };
        Outcome { value, note, stop }
    }
}

/// The note for a delayed restart that panicked. Each restart is its own
/// plan (one per crash, after its backoff), so each panic that leaves the
/// engine whole is reported; one that poisons it is the end of the engine.
pub(crate) fn restart_panicked(name: &str, err: JoinError, engine_lost: bool) -> Option<String> {
    if !err.is_panic() {
        return None;
    }
    let cause = format!(
        "{name}: the restart after its crash panicked ({})",
        panic_text(err)
    );
    Some(if engine_lost {
        self::engine_lost(&cause)
    } else {
        format!(
            "{cause}, so it may not have been restarted. Check it with `hekma agent show \
             {name}` and start it with `hekma agent start {name}` if it is not running. Report \
             this"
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
             nothing is restarted until the host restarts. End the host's process (for a \
             Service Host, `control.json` names its pid) and start it again. Report this",
            panic_text(err)
        )
    })
}

/// A panic's message, when it carried a string one: its first line, cut to
/// [`PAYLOAD_LIMIT`] characters, so a note stays one diagnostic line.
fn panic_text(err: JoinError) -> String {
    let Ok(payload) = err.try_into_panic() else {
        return "no message".to_string();
    };
    let text = payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned());
    let Some(text) = text else {
        return "no message".to_string();
    };
    let first = text.lines().next().unwrap_or_default();
    if first.chars().count() > PAYLOAD_LIMIT {
        let cut: String = first.chars().take(PAYLOAD_LIMIT).collect();
        format!("{cut}…")
    } else {
        first.to_string()
    }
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

    fn note<T>(outcome: Outcome<T>) -> Option<String> {
        assert!(!outcome.stop, "a whole engine never stops the reaper");
        outcome.note
    }

    #[test]
    fn a_poll_panic_is_reported_once_with_its_message_and_its_recovery_counts_the_repeats() {
        let mut watch = ReaperWatch::default();
        let first = note(watch.outcome::<()>(ReaperPart::Poll, Err(panicked("boom")), false))
            .expect("the first panic is reported");
        assert!(
            first.starts_with("crash detection panicked (boom): "),
            "{first}"
        );
        assert!(
            first.contains("nothing is restarted until a poll succeeds"),
            "{first}"
        );
        for _ in 0..3 {
            assert_eq!(
                note(watch.outcome::<()>(ReaperPart::Poll, Err(panicked("again")), false)),
                None,
                "a repeat inside the stretch is counted, not reported"
            );
        }
        assert_eq!(
            note(watch.outcome(ReaperPart::Poll, Ok(()), false)).as_deref(),
            Some("crash detection runs cleanly again, after 3 more panics")
        );
        assert_eq!(
            note(watch.outcome(ReaperPart::Poll, Ok(()), false)),
            None,
            "clean runs say nothing"
        );
        assert!(
            note(watch.outcome::<()>(ReaperPart::Poll, Err(panicked("later")), false)).is_some(),
            "a new stretch is reported again"
        );
        assert_eq!(
            note(watch.outcome(ReaperPart::Poll, Ok(()), false)).as_deref(),
            Some("crash detection runs cleanly again")
        );
    }

    #[test]
    fn a_panic_that_loses_the_engine_says_so_and_stops_the_reaper() {
        let mut watch = ReaperWatch::default();
        let outcome = watch.outcome::<()>(
            ReaperPart::Poll,
            Err(panicked("registry mutex poisoned: PoisonError { .. }")),
            true,
        );
        assert!(outcome.stop);
        let text = outcome.note.unwrap();
        assert!(
            text.starts_with(
                "crash detection panicked (registry mutex poisoned: PoisonError { .. }), and \
                 the engine's state is now unusable: every command to this host fails"
            ),
            "{text}"
        );
        assert!(text.contains("End the host's process"), "{text}");
        assert!(!text.contains("until a poll succeeds"), "{text}");
        // Even inside an open stretch, a lost engine is said.
        let mut watch = ReaperWatch::default();
        let _ = watch.outcome::<()>(ReaperPart::BypassRefresh, Err(panicked("dns")), false);
        let lost = watch.outcome::<()>(ReaperPart::BypassRefresh, Err(panicked("dns")), true);
        assert!(lost.stop);
        assert!(lost
            .note
            .unwrap()
            .starts_with("refreshing the provider-host list for Shims panicked (dns), and"));
    }

    #[test]
    fn the_refresh_and_the_poll_keep_their_own_stretches() {
        let mut watch = ReaperWatch::default();
        assert!(
            note(watch.outcome::<()>(ReaperPart::Poll, Err(panicked("poll")), false)).is_some()
        );
        let refresh =
            note(watch.outcome::<()>(ReaperPart::BypassRefresh, Err(panicked("dns")), false))
                .expect("a refresh panic is reported while the poll is failing");
        assert!(
            refresh.contains("provider-host list for Shims panicked (dns)"),
            "{refresh}"
        );
        assert!(
            refresh.contains("until the next refresh pushes one"),
            "{refresh}"
        );
        assert_eq!(
            note(watch.outcome(ReaperPart::BypassRefresh, Ok(()), false)).as_deref(),
            Some("the provider-host list refreshes cleanly again")
        );
        assert_eq!(
            note(watch.outcome::<()>(ReaperPart::Poll, Err(panicked("poll")), false)),
            None,
            "the poll's stretch is still open"
        );
        assert_eq!(
            note(watch.outcome(ReaperPart::Poll, Ok(()), false)).as_deref(),
            Some("crash detection runs cleanly again, after 1 more panic")
        );
    }

    #[test]
    fn a_cancelled_task_is_not_a_panic() {
        let mut watch = ReaperWatch::default();
        let outcome = watch.outcome::<()>(ReaperPart::Poll, Err(cancelled()), true);
        assert_eq!(
            outcome,
            Outcome {
                value: None,
                note: None,
                stop: false
            }
        );
        assert_eq!(note(watch.outcome(ReaperPart::Poll, Ok(()), false)), None);
        assert_eq!(restart_panicked("bot", cancelled(), true), None);
        assert_eq!(reaper_stopped(cancelled()), None);
    }

    #[test]
    fn a_restart_panic_names_the_agent_and_what_to_do() {
        let whole = restart_panicked("bot", panicked("spawn failed"), false).unwrap();
        assert_eq!(
            whole,
            "bot: the restart after its crash panicked (spawn failed), so it may not have been \
             restarted. Check it with `hekma agent show bot` and start it with `hekma agent \
             start bot` if it is not running. Report this"
        );
        let lost = restart_panicked("bot", panicked("spawn failed"), true).unwrap();
        assert!(
            lost.starts_with(
                "bot: the restart after its crash panicked (spawn failed), and the engine's \
                 state is now unusable"
            ),
            "{lost}"
        );
        assert!(!lost.contains("hekma agent start"), "{lost}");
    }

    #[test]
    fn the_reaper_task_ending_in_a_panic_says_the_host_must_restart() {
        let note = reaper_stopped(panicked("tick")).unwrap();
        assert!(
            note.starts_with("crash detection stopped: its task panicked (tick)"),
            "{note}"
        );
        assert!(note.contains("End the host's process"), "{note}");
    }

    #[test]
    fn a_note_quotes_one_line_of_the_panic_and_says_when_there_is_none() {
        let note = restart_panicked("bot", panicked("first line\nsecond line"), false).unwrap();
        assert!(note.contains("panicked (first line)"), "{note}");
        assert!(!note.contains('\n'), "{note}");
        let long: &'static str = Box::leak("x".repeat(PAYLOAD_LIMIT + 50).into_boxed_str());
        let note = restart_panicked("bot", panicked(long), false).unwrap();
        assert!(
            note.contains(&format!("({}…)", "x".repeat(PAYLOAD_LIMIT))),
            "{note}"
        );
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let err = rt
            .block_on(async { tokio::spawn(async { std::panic::panic_any(7_u8) }).await })
            .unwrap_err();
        let note = restart_panicked("bot", err, false).unwrap();
        assert!(note.contains("panicked (no message)"), "{note}");
        assert_eq!(
            engine_lost(EARLIER_PANIC).split(',').next(),
            Some(EARLIER_PANIC)
        );
    }
}
