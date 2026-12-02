use super::*;
use serde_json::json;

fn kv(key: &str, value: &str) -> serde_json::Value {
    json!({"key": key, "value": {"stringValue": value}})
}

fn usage_point(token_type: &str, value: serde_json::Value) -> serde_json::Value {
    json!({
        "attributes": [kv("gen_ai.token.type", token_type), kv("gen_ai.request.model", "gpt-demo")],
        "asInt": value,
    })
}

fn resource(
    attributes: Vec<serde_json::Value>,
    metrics: Vec<serde_json::Value>,
) -> serde_json::Value {
    json!({
        "resource": {"attributes": attributes},
        "scopeMetrics": [{"scope": {"name": "SENTINEL-scope"}, "metrics": metrics}],
    })
}

fn token_usage(
    points: Vec<serde_json::Value>,
    temporality: serde_json::Value,
) -> serde_json::Value {
    json!({
        "name": "gen_ai.client.token_usage",
        "unit": "SENTINEL-unit",
        "sum": {"dataPoints": points, "aggregationTemporality": temporality, "isMonotonic": true},
    })
}

fn read(body: serde_json::Value) -> IntakeBatch {
    read_batch(body.to_string().as_bytes()).unwrap()
}

#[test]
fn a_batch_keeps_the_identity_labels_and_cumulative_token_sums_only() {
    let batch = read(json!({"resourceMetrics": [resource(
        vec![
            kv("hekma.run.external_id", "job-7"),
            kv("hekma.label.team", "core"),
            kv("service.name", "SENTINEL-service"),
        ],
        vec![
            token_usage(
                vec![usage_point("input", json!("1200")), usage_point("cached", json!(100))],
                json!(2),
            ),
            json!({"name": "SENTINEL-metric", "sum": {"dataPoints": [{"asInt": "1"}], "aggregationTemporality": 2}}),
        ],
    )]}));
    assert_eq!(batch.identities.len(), 1);
    let identity = &batch.identities[0];
    assert_eq!(identity.external_id, "job-7");
    assert_eq!(
        identity.labels,
        vec![("team".to_string(), "core".to_string())]
    );
    assert_eq!(identity.points.len(), 2);
    assert_eq!(identity.points[0].token_type, TelemetryTokenType::Input);
    assert_eq!(identity.points[0].value, 1200);
    assert_eq!(identity.points[1].value, 100);
    assert_eq!(identity.points[0].model.as_deref(), Some("gpt-demo"));
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&1));
    // Nothing the receiver does not consume survives the read.
    let kept = format!("{batch:?}");
    assert!(!kept.contains("SENTINEL"), "{kept}");
}

#[test]
fn every_unreadable_point_is_skipped_and_counted_by_reason() {
    let many_labels: Vec<serde_json::Value> =
        std::iter::once(kv("hekma.run.external_id", "labelled"))
            .chain((0..17).map(|i| kv(&format!("hekma.label.k{i}"), "v")))
            .collect();
    let cumulative = json!("AGGREGATION_TEMPORALITY_CUMULATIVE");
    let batch = read(json!({"resourceMetrics": [
        // No identity: its points are skipped.
        resource(vec![], vec![token_usage(vec![usage_point("input", json!("5"))], json!(2))]),
        // An id with a space, and one over 128 characters.
        resource(vec![kv("hekma.run.external_id", "has space")],
                 vec![token_usage(vec![usage_point("input", json!("5"))], json!(2))]),
        resource(vec![kv("hekma.run.external_id", &"x".repeat(129))],
                 vec![token_usage(vec![usage_point("input", json!("5"))], json!(2))]),
        // Seventeen labels: past the bound.
        resource(many_labels, vec![token_usage(vec![usage_point("input", json!("5"))], cumulative.clone())]),
        // A delta sum, a gauge, a point without a token type, an unknown type.
        resource(vec![kv("hekma.run.external_id", "shapes")], vec![
            token_usage(vec![usage_point("input", json!("5"))], json!(1)),
            json!({"name": "gen_ai.client.token_usage", "gauge": {"dataPoints": [{}, {}]}}),
            token_usage(vec![json!({"asInt": "3"}), usage_point("reasoning", json!("3")),
                             usage_point("output", json!(7))], cumulative.clone()),
        ]),
    ]}));
    assert_eq!(batch.skipped.get(&SkipReason::Identity), Some(&3));
    assert_eq!(batch.skipped.get(&SkipReason::Bounds), Some(&1));
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&5));
    assert_eq!(batch.identities.len(), 1);
    assert_eq!(batch.identities[0].external_id, "shapes");
    assert_eq!(batch.identities[0].points.len(), 1);
}

#[test]
fn the_batch_bounds_skip_past_eight_resources_and_sixty_four_points() {
    let resources: Vec<serde_json::Value> = (0..9)
        .map(|i| {
            resource(
                vec![kv("hekma.run.external_id", &format!("r{i}"))],
                vec![token_usage(
                    vec![usage_point("input", json!("1"))],
                    json!(2),
                )],
            )
        })
        .collect();
    let batch = read(json!({ "resourceMetrics": resources }));
    assert_eq!(batch.identities.len(), 8);
    assert_eq!(batch.skipped.get(&SkipReason::Bounds), Some(&1));
    let points: Vec<serde_json::Value> =
        (0..70).map(|_| usage_point("input", json!("1"))).collect();
    let batch = read(json!({"resourceMetrics": [resource(
        vec![kv("hekma.run.external_id", "many")],
        vec![token_usage(points, json!(2))],
    )]}));
    assert_eq!(batch.identities[0].points.len(), 64);
    assert_eq!(batch.skipped.get(&SkipReason::Bounds), Some(&6));
    // One identity across two resources merges its points.
    let twice = |value: &str| {
        resource(
            vec![kv("hekma.run.external_id", "same")],
            vec![token_usage(
                vec![usage_point("input", json!(value))],
                json!(2),
            )],
        )
    };
    let batch = read(json!({"resourceMetrics": [twice("1"), twice("2")]}));
    assert_eq!(batch.identities.len(), 1);
    assert_eq!(batch.identities[0].points.len(), 2);
}

#[test]
fn malformed_bodies_and_content_types_are_told_apart() {
    assert!(read_batch(b"not json").is_err());
    assert!(read_batch(b"{\"resourceMetrics\": 5}").is_err());
    assert_eq!(read_batch(b"{}").unwrap(), IntakeBatch::default());
    let headers = |value: &str| {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(value).unwrap());
        headers
    };
    assert!(is_json(&headers("application/json")));
    assert!(is_json(&headers("Application/JSON; charset=utf-8")));
    assert!(!is_json(&headers("application/x-protobuf")));
    assert!(!is_json(&headers("application/grpc")));
    assert!(!is_json(&HeaderMap::new()));
    assert_eq!(as_u64(Some(&json!("12"))), Some(12));
    assert_eq!(as_u64(Some(&json!(12))), Some(12));
    assert_eq!(as_u64(Some(&json!("x"))), None);
    assert_eq!(as_u64(Some(&json!(true))), None);
    assert!(!cumulative(None));
}

#[test]
fn partial_success_carries_fixed_messages_only() {
    let mut skipped = BTreeMap::new();
    assert_eq!(partial_success(&skipped).status(), StatusCode::OK);
    skipped.insert(SkipReason::WireRun, 2);
    skipped.insert(SkipReason::Shape, 1);
    assert_eq!(partial_success(&skipped).status(), StatusCode::OK);
    for reason in [
        SkipReason::Identity,
        SkipReason::Shape,
        SkipReason::Bounds,
        SkipReason::WireRun,
    ] {
        assert!(!reason.message().is_empty());
    }
}

fn histogram_point(token_type: &str, sum: serde_json::Value) -> serde_json::Value {
    json!({
        "attributes": [kv("gen_ai.token.type", token_type), kv("gen_ai.request.model", "gpt-demo")],
        "count": "4",
        "sum": sum,
        "bucketCounts": ["0", "4", "0"],
        "explicitBounds": [1000.0, 10000.0],
        "min": 10.0,
        "max": 500.0,
    })
}

fn token_histogram(
    points: Vec<serde_json::Value>,
    temporality: serde_json::Value,
) -> serde_json::Value {
    json!({
        "name": "gen_ai.client.token_usage",
        "unit": "{token}",
        "histogram": {"dataPoints": points, "aggregationTemporality": temporality},
    })
}

fn one_run(metrics: Vec<serde_json::Value>) -> IntakeBatch {
    read(json!({"resourceMetrics": [resource(
        vec![kv("hekma.run.external_id", "job-7")],
        metrics,
    )]}))
}

fn values(batch: &IntakeBatch) -> Vec<(TelemetryTokenType, u64)> {
    batch
        .identities
        .iter()
        .flat_map(|identity| identity.points.iter())
        .map(|point| (point.token_type, point.value))
        .collect()
}

#[test]
fn a_cumulative_histogram_is_read_by_its_sum_per_token_type() {
    // The GenAI semantic conventions' own form: a histogram whose `sum` is
    // the running total of the tokens observed. The model prices; the
    // buckets, bounds, min and max are never read.
    let batch = one_run(vec![token_histogram(
        vec![
            histogram_point("input", json!(1200.0)),
            histogram_point("output", json!(40)),
            histogram_point("cached", json!(100.0)),
        ],
        json!(2),
    )]);
    assert_eq!(
        values(&batch),
        vec![
            (TelemetryTokenType::Input, 1200),
            (TelemetryTokenType::Output, 40),
            (TelemetryTokenType::Cached, 100),
        ]
    );
    assert_eq!(
        batch.identities[0].points[0].model.as_deref(),
        Some("gpt-demo")
    );
    assert!(batch.skipped.is_empty(), "{:?}", batch.skipped);
    // The string form of cumulative reads too, and a histogram beside a sum
    // for the same Run adds to the same identity.
    let batch = one_run(vec![
        token_histogram(
            vec![histogram_point("input", json!("1200"))],
            json!("AGGREGATION_TEMPORALITY_CUMULATIVE"),
        ),
        token_usage(vec![usage_point("output", json!("7"))], json!(2)),
    ]);
    assert_eq!(
        values(&batch),
        vec![
            (TelemetryTokenType::Input, 1200),
            (TelemetryTokenType::Output, 7)
        ]
    );
}

#[test]
fn only_cumulative_histograms_are_read() {
    // Delta (`1`), unspecified (`0` or absent) and exponential histograms
    // are skipped, every point counted.
    let point = || histogram_point("input", json!(10.0));
    let batch = one_run(vec![
        token_histogram(vec![point(), point()], json!(1)),
        token_histogram(vec![point()], json!(0)),
        token_histogram(vec![point()], json!(null)),
        token_histogram(vec![point()], json!("AGGREGATION_TEMPORALITY_DELTA")),
        json!({"name": "gen_ai.client.token_usage",
               "exponentialHistogram": {"dataPoints": [{}, {}], "aggregationTemporality": 2}}),
    ]);
    assert!(batch.identities.is_empty());
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&7));
}

#[test]
fn a_total_that_is_not_a_whole_token_count_is_skipped() {
    // Tokens are whole: a double is read only when it is a finite whole
    // number from 0 to 2^53; `asInt` wins over `asDouble` when both are set.
    let double = |token_type: &str, value: serde_json::Value| json!({"attributes": [kv("gen_ai.token.type", token_type)], "asDouble": value});
    let batch = one_run(vec![token_usage(
        vec![
            double("input", json!(1200.0)),
            double("input", json!("1500")),
            double("input", json!(1200.5)),
            double("input", json!(-1.0)),
            double("input", json!("NaN")),
            double("input", json!("Infinity")),
            double("input", json!(1.0e16)),
            double("input", json!(true)),
            json!({"attributes": [kv("gen_ai.token.type", "output")], "asInt": "5", "asDouble": 9.0}),
            json!({"attributes": [kv("gen_ai.token.type", "output")]}),
        ],
        json!(2),
    )]);
    assert_eq!(
        values(&batch),
        vec![
            (TelemetryTokenType::Input, 1200),
            (TelemetryTokenType::Input, 1500),
            (TelemetryTokenType::Output, 5),
        ]
    );
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&7));
    // The same rule for a histogram's `sum`; a point with no `sum` is
    // `0` only when it counts no observation.
    let no_sum = |count: serde_json::Value| json!({"attributes": [kv("gen_ai.token.type", "input")], "count": count});
    let batch = one_run(vec![token_histogram(
        vec![
            histogram_point("input", json!(1200.5)),
            histogram_point("input", json!(-3)),
            no_sum(json!("0")),
            no_sum(json!("3")),
            no_sum(json!(null)),
        ],
        json!(2),
    )]);
    // proto3 JSON omits a zero `count`, so a point with neither `sum` nor
    // `count` is a total of 0 too.
    assert_eq!(
        values(&batch),
        vec![
            (TelemetryTokenType::Input, 0),
            (TelemetryTokenType::Input, 0)
        ]
    );
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&3));
    // A `count` that is not a number is not an absent one.
    let batch = one_run(vec![token_histogram(
        vec![no_sum(json!("many")), no_sum(json!(true))],
        json!(2),
    )]);
    assert!(batch.identities.is_empty());
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&2));
}

#[test]
fn the_shape_message_names_both_forms_and_delta() {
    let message = SkipReason::Shape.message();
    for word in ["cumulative", "sums", "histograms", "delta"] {
        assert!(message.contains(word), "{message}");
    }
}

#[test]
fn one_form_is_read_per_token_type_and_the_sum_wins() {
    // The same tokens exported as a sum and as a histogram are one count:
    // where a sum of a type is present, that type's histogram points are
    // skipped (named, as a shape skip), never added to it.
    let cumulative_sum = |token_type: &str, value: &str| {
        token_usage(vec![usage_point(token_type, json!(value))], json!(2))
    };
    let cumulative_histogram = |token_type: &str, sum: f64| {
        token_histogram(vec![histogram_point(token_type, json!(sum))], json!(2))
    };
    // Two metrics in one resource.
    let batch = one_run(vec![
        cumulative_sum("input", "1200"),
        cumulative_histogram("input", 1200.0),
        // A type only the histogram carries is still read.
        cumulative_histogram("output", 40.0),
    ]);
    assert_eq!(
        values(&batch),
        vec![
            (TelemetryTokenType::Input, 1200),
            (TelemetryTokenType::Output, 40)
        ]
    );
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&1));
    // The histogram first, the sum second: the sum still wins.
    let batch = one_run(vec![
        cumulative_histogram("input", 1200.0),
        cumulative_sum("input", "1200"),
    ]);
    assert_eq!(values(&batch), vec![(TelemetryTokenType::Input, 1200)]);
    // One Metric carrying both keys (not valid OTLP, but it parses).
    let both = json!({
        "name": "gen_ai.client.token_usage",
        "sum": {"dataPoints": [usage_point("input", json!("1200"))], "aggregationTemporality": 2},
        "histogram": {"dataPoints": [histogram_point("input", json!(1200.0))], "aggregationTemporality": 2},
    });
    let batch = one_run(vec![both]);
    assert_eq!(values(&batch), vec![(TelemetryTokenType::Input, 1200)]);
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&1));
    // Across two resources naming the same identity.
    let batch = read(json!({"resourceMetrics": [
        resource(
            vec![kv("hekma.run.external_id", "job-7")],
            vec![cumulative_sum("input", "1200")],
        ),
        resource(
            vec![kv("hekma.run.external_id", "job-7")],
            vec![cumulative_histogram("input", 1200.0)],
        ),
    ]}));
    assert_eq!(values(&batch), vec![(TelemetryTokenType::Input, 1200)]);
    assert_eq!(batch.skipped.get(&SkipReason::Shape), Some(&1));
    // A sum that cannot be read does not shadow the histogram.
    let batch = one_run(vec![
        token_usage(vec![usage_point("input", json!("x"))], json!(2)),
        cumulative_histogram("input", 1200.0),
    ]);
    assert_eq!(values(&batch), vec![(TelemetryTokenType::Input, 1200)]);
    // Two different identities do not shadow each other.
    let batch = read(json!({"resourceMetrics": [
        resource(vec![kv("hekma.run.external_id", "a")], vec![cumulative_sum("input", "5")]),
        resource(vec![kv("hekma.run.external_id", "b")], vec![cumulative_histogram("input", 6.0)]),
    ]}));
    assert_eq!(batch.identities.len(), 2);
}
