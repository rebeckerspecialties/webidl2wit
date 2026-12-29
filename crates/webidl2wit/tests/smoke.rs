use similar_asserts::assert_eq;
use std::{fs, path::Path};
use webidl2wit::{ConversionOptions, ErrorMapping, HandleUnsupported, ResourceInheritance};

fn assert_wit_parses(path: &str) {
    let mut resolve = wit_parser::Resolve::new();
    resolve
        .push_file(format!("./tests/inputs/{path}.wit"))
        .unwrap();
}

fn compare(path: &str, opts: ConversionOptions) {
    assert_wit_parses(path);
    let webidl_input =
        fs::read_to_string(Path::new(&format!("./tests/inputs/{path}.idl"))).unwrap();
    let wit_input = fs::read_to_string(Path::new(&format!("./tests/inputs/{path}.wit"))).unwrap();

    let webidl_ast = weedle::parse(&webidl_input).unwrap();
    let wit_ast = webidl2wit::webidl_to_wit(webidl_ast, opts).unwrap();
    let wit_output = wit_ast.to_string();

    assert_eq!(wit_input, wit_output)
}

#[test]
fn observable_array() {
    compare("observable-array", Default::default());
}

#[test]
fn async_iterable() {
    compare(
        "async-iterable",
        ConversionOptions {
            resource_inheritance: ResourceInheritance::DuplicateMethods,
            singleton_interface: Some("ChangeFeed".into()),
            ..Default::default()
        },
    );
}

#[test]
fn async_iterable_requires_optional_arguments() {
    let input = fs::read_to_string("./tests/inputs/async-iterable-required.idl").unwrap();
    let ast = weedle::parse(&input).unwrap();
    let err = webidl2wit::webidl_to_wit(ast, Default::default()).unwrap_err();
    assert!(err.to_string().contains("argument `path` must be optional"));
}

#[test]
fn enum_() {
    compare("enum", Default::default());
}

#[test]
fn inheritance() {
    compare(
        "inheritance",
        ConversionOptions {
            resource_inheritance: ResourceInheritance::Both,
            ..Default::default()
        },
    );
}

#[test]
fn option() {
    compare("option", Default::default());
}

#[test]
fn order() {
    compare(
        "order",
        ConversionOptions {
            resource_inheritance: ResourceInheritance::DuplicateMethods,
            ..Default::default()
        },
    );
}

#[test]
fn resource() {
    compare("resource", Default::default());
}

#[test]
fn record() {
    compare("record", Default::default());
}

#[test]
fn empty_dictionary() {
    compare("empty-dictionary", Default::default());
}

#[test]
fn type_() {
    compare("type", Default::default());
}

#[test]
fn borrow_params() {
    compare("borrow-params", Default::default());
}

#[test]
fn webgpu() {
    compare(
        "webgpu",
        ConversionOptions {
            phantom_interface: vec![
                "Navigator".into(),
                "WorkerNavigator".into(),
                "HTMLVideoElement".into(),
                "HTMLImageElement".into(),
                "VideoFrame".into(),
                "ImageBitmap".into(),
                "ImageData".into(),
                "EventTarget".into(),
                "DOMException".into(),
                "Event".into(),
            ],
            phantom_dictionaries: vec![
                "EventInit".into(),
                "PredefinedColorSpace".into(),
                "HTMLCanvasElement".into(),
                "OffscreenCanvas".into(),
            ],
            resource_inheritance: ResourceInheritance::DuplicateMethods,
            ..Default::default()
        },
    );
}

#[test]
fn console() {
    compare(
        "console",
        ConversionOptions {
            singleton_interface: Some("console".into()),
            ..Default::default()
        },
    );
}

#[test]
fn overloading() {
    compare(
        "overloading",
        ConversionOptions {
            singleton_interface: Some("overloading".into()),
            unsupported_features: HandleUnsupported::Warn,
            ..Default::default()
        },
    );
}

#[test]
fn window() {
    compare(
        "window",
        ConversionOptions {
            phantom_interface: vec!["EventTarget".into()],
            phantom_dictionaries: vec!["StructuredSerializeOptions".into()],
            ..Default::default()
        },
    );
}

#[test]
fn custom_resources() {
    compare("custom-resources", Default::default());
}

#[test]
fn unsupported() {
    compare(
        "unsupported",
        ConversionOptions {
            unsupported_features: HandleUnsupported::Warn,
            singleton_interface: Some("Singleton".into()),
            ..Default::default()
        },
    );
}

#[test]
fn html_element() {
    compare(
        "html-element",
        ConversionOptions {
            unsupported_features: HandleUnsupported::Warn,
            ..Default::default()
        },
    );
}

#[test]
fn unknown_parent() {
    compare(
        "unknown-parent",
        ConversionOptions {
            unsupported_features: HandleUnsupported::Warn,
            resource_inheritance: ResourceInheritance::Both,
            ..Default::default()
        },
    );
}

#[test]
fn unknown_parent_is_an_error_when_bailing() {
    let webidl_input = fs::read_to_string("./tests/inputs/unknown-parent.idl").unwrap();
    let webidl_ast = weedle::parse(&webidl_input).unwrap();
    let result = webidl2wit::webidl_to_wit(webidl_ast, Default::default());
    assert!(result.is_err());
}

#[test]
fn promise_errors() {
    use ErrorMapping::Promise;
    let input = fs::read_to_string("./tests/inputs/promise-errors.idl").unwrap();
    let ast = weedle::parse(&input).unwrap();
    let opts = ConversionOptions {
        singleton_interface: Some("Picker".into()),
        resource_inheritance: ResourceInheritance::DuplicateMethods,
        ..Default::default()
    };
    let mappings = [
        Promise {
            resource: Some("directory"),
            operation: "resolve",
            error: "access-error",
        },
        Promise {
            resource: Some("directory"),
            operation: "remove-entry",
            error: "access-error",
        },
        Promise {
            resource: Some("speech-recognition"),
            operation: "install",
            error: "access-error",
        },
        Promise {
            resource: None,
            operation: "open-files",
            error: "picker-error",
        },
    ];
    let wit = webidl2wit::webidl_to_wit_with_errors(ast, opts, &mappings).unwrap();
    assert_wit_parses("promise-errors");
    assert_eq!(
        fs::read_to_string("./tests/inputs/promise-errors.wit").unwrap(),
        wit.to_string()
    );
}

#[test]
fn rejects_stale_or_invalid_promise_mappings() {
    let input = fs::read_to_string("./tests/inputs/promise-errors.idl").unwrap();
    let rule = |operation, error| ErrorMapping::Promise {
        resource: Some("directory"),
        operation,
        error,
    };
    let valid = rule("resolve", "access-error");
    for mappings in [
        vec![rule("close", "access-error")],
        vec![rule("missing", "access-error")],
        vec![rule("resolve", "entry")],
        vec![valid, valid],
    ] {
        let ast = weedle::parse(&input).unwrap();
        assert!(webidl2wit::webidl_to_wit_with_errors(ast, Default::default(), &mappings).is_err());
    }
}

#[test]
fn constructor_errors() {
    let input = fs::read_to_string("./tests/inputs/constructor-errors.idl").unwrap();
    let ast = weedle::parse(&input).unwrap();
    let opts = ConversionOptions {
        resource_inheritance: ResourceInheritance::DuplicateMethods,
        ..Default::default()
    };
    let mappings = [
        ErrorMapping::Constructor {
            resource: "audio-context",
            error: "audio-error",
        },
        ErrorMapping::Constructor {
            resource: "audio-worklet-node",
            error: "audio-error",
        },
        ErrorMapping::Promise {
            resource: Some("audio-context"),
            operation: "resume",
            error: "audio-error",
        },
    ];
    let wit = webidl2wit::webidl_to_wit_with_errors(ast, opts, &mappings).unwrap();
    assert_wit_parses("constructor-errors");
    assert_eq!(
        fs::read_to_string("./tests/inputs/constructor-errors.wit").unwrap(),
        wit.to_string()
    );
}

#[test]
fn rejects_missing_and_duplicate_constructors() {
    let input = fs::read_to_string("./tests/inputs/constructor-errors.idl").unwrap();
    let rule = |resource| ErrorMapping::Constructor {
        resource,
        error: "audio-error",
    };
    for mappings in [
        vec![rule("offline-node")],
        vec![rule("audio-context"), rule("audio-context")],
    ] {
        let ast = weedle::parse(&input).unwrap();
        assert!(webidl2wit::webidl_to_wit_with_errors(ast, Default::default(), &mappings).is_err());
    }
}

fn typed_events(events: &[webidl2wit::EventMapping<'_>]) -> anyhow::Result<String> {
    let input = fs::read_to_string("./tests/inputs/typed-events.idl")?;
    let opts = ConversionOptions {
        singleton_interface: Some("Context".into()),
        ..Default::default()
    };
    let mut mappings = webidl2wit::Mappings::default();
    mappings.events = events;
    let wit =
        webidl2wit::webidl_to_wit_with_mappings(weedle::parse(&input).unwrap(), opts, mappings)?;
    Ok(wit.to_string())
}

#[test]
fn explicit_event_payloads() {
    use webidl2wit::EventMapping;
    let wit = typed_events(&[
        EventMapping {
            resource: Some("speech-recognition"),
            attribute: "onresult",
            payload: "recognition-event",
        },
        EventMapping {
            resource: Some("file-observer"),
            attribute: "onchange",
            payload: "change",
        },
        EventMapping {
            resource: None,
            attribute: "onstatechange",
            payload: "state",
        },
    ])
    .unwrap();
    assert_wit_parses("typed-events");
    assert_eq!(
        fs::read_to_string("./tests/inputs/typed-events.wit").unwrap(),
        wit
    );
    let unchanged = typed_events(&[]).unwrap();
    assert!(unchanged.contains("onresult: func() -> stream;"));
    assert!(!unchanged.contains("change-owned"));
}

#[test]
fn reject_invalid_event_mappings() {
    use webidl2wit::EventMapping;
    let event = EventMapping {
        resource: Some("speech-recognition"),
        attribute: "onresult",
        payload: "recognition-event",
    };
    for (mappings, reason) in [
        (vec![event, event], "duplicate event"),
        (
            vec![EventMapping {
                resource: None,
                ..event
            }],
            "no matching EventHandler",
        ),
        (
            vec![EventMapping {
                attribute: "continuous",
                ..event
            }],
            "expected EventHandler",
        ),
        (
            vec![EventMapping {
                payload: "file-system-handle",
                ..event
            }],
            "expected an event record or enum",
        ),
        (
            vec![EventMapping {
                payload: "missing",
                ..event
            }],
            "expected an event record or enum",
        ),
    ] {
        let error = typed_events(&mappings).unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
    }
}

#[test]
fn invalid_event_attribute_is_a_conversion_error() {
    let input = fs::read_to_string("./tests/inputs/invalid-event.idl").unwrap();
    let ast = weedle::parse(&input).unwrap();
    let error = webidl2wit::webidl_to_wit(ast, Default::default()).unwrap_err();
    assert!(error.to_string().contains("player.started"), "{error}");
}

fn snapshots(path: &str, selections: &[webidl2wit::SnapshotMapping<'_>]) -> anyhow::Result<String> {
    let input = fs::read_to_string(format!("./tests/inputs/{path}.idl"))?;
    let mut mappings = webidl2wit::Mappings::default();
    mappings.snapshots = selections;
    let ast = weedle::parse(&input).unwrap();
    Ok(webidl2wit::webidl_to_wit_with_mappings(ast, Default::default(), mappings)?.to_string())
}

#[test]
fn scalar_snapshot_preserves_getters_and_requested_order() {
    use webidl2wit::SnapshotMapping;
    let wit = snapshots(
        "snapshots",
        &[
            SnapshotMapping {
                resource: "gamepad-button",
                fields: &["value", "pressed", "touched"],
            },
            SnapshotMapping {
                resource: "screen-orientation",
                fields: &["type", "angle"],
            },
        ],
    )
    .unwrap();
    assert_wit_parses("snapshots");
    assert_eq!(
        fs::read_to_string("./tests/inputs/snapshots.wit").unwrap(),
        wit
    );
    assert!(!snapshots("snapshots", &[]).unwrap().contains("snapshot"));
}

#[test]
fn reject_invalid_snapshots() {
    use webidl2wit::SnapshotMapping;
    for (resource, fields, reason) in [
        ("device", &[][..], "empty snapshot"),
        ("device", &["label", "label"], "duplicate snapshot field"),
        ("device", &["label"], "expected scalar"),
        ("device", &["peer"], "expected scalar"),
        ("device", &["axes"], "expected scalar"),
        ("device", &["enabled"], "expected readonly"),
        ("device", &["supported"], "expected readonly"),
        ("device", &["poll"], "expected readonly"),
        ("device", &["absent"], "expected readonly"),
        ("meter", &["value"], "name conflict: meter.snapshot"),
        ("sensor", &["value"], "name conflict: sensor-snapshot"),
    ] {
        let err =
            snapshots("invalid-snapshots", &[SnapshotMapping { resource, fields }]).unwrap_err();
        assert!(
            err.to_string().contains(reason),
            "{resource}.{fields:?}: {err}"
        );
    }
    let mapping = SnapshotMapping {
        resource: "gamepad-button",
        fields: &["value"],
    };
    let err = snapshots("snapshots", &[mapping, mapping]).unwrap_err();
    assert!(err.to_string().contains("duplicate snapshot for"), "{err}");
}
