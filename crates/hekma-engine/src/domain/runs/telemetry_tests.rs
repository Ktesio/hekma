use super::*;

#[test]
fn a_cumulative_counter_diffs_forward_and_rebases_on_a_reset() {
    assert_eq!(
        delta(None, 1200),
        (1200, false),
        "the first post is its value"
    );
    assert_eq!(delta(Some(1200), 1500), (300, false));
    assert_eq!(delta(Some(1500), 1500), (0, false), "a repeat is zero");
    assert_eq!(delta(Some(1500), 200), (200, true), "a restart re-bases");
    assert_eq!(delta(Some(0), 0), (0, false));
}

#[test]
fn token_types_round_trip_their_wire_form() {
    for token_type in TelemetryTokenType::ALL {
        assert_eq!(
            TelemetryTokenType::from_wire(token_type.as_str()),
            Some(token_type)
        );
    }
    assert_eq!(TelemetryTokenType::from_wire("reasoning"), None);
    assert_eq!(TelemetryTokenType::Input as usize, 0);
    assert_eq!(TelemetryTokenType::Output as usize, 1);
    assert_eq!(TelemetryTokenType::Cached as usize, 2);
}

#[test]
fn an_older_batch_arriving_after_a_newer_one_reads_as_a_restart_and_counts_again() {
    // Documented in docs/telemetry.md: a retry of a batch is safe, and so is
    // a retry after a 503, but an OLDER batch delivered after a NEWER one
    // carries a lower total, which is indistinguishable from a client
    // restart. It is recorded as an increase, so its tokens count twice.
    // (A total alone cannot tell the two apart; telling them apart would
    // need the series' start and observation times stored beside it.)
    let mut last = None;
    let mut recorded = 0;
    for total in [1200, 1500, 1200, 1600] {
        let (increase, _) = delta(last, total);
        recorded += increase;
        last = Some(total);
    }
    // 1200 + 300, then the late 1200 again (re-based), then 1600 - 1200.
    assert_eq!(recorded, 1200 + 300 + 1200 + 400);
    assert!(recorded > 1600, "the client's real total is 1600");
}
