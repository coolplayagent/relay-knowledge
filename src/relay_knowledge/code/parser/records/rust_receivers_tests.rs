use crate::code::syntax_snapshot_for_tests;

#[test]
fn qualified_calls_keep_distinct_owners_inherent_self_and_external_hints() {
    let s = syntax_snapshot_for_tests(&[(
        "src/lib.rs",
        r#"
struct Red;
struct Blue;
impl Red {
    fn paint() {}
    fn repaint() { Self::paint(); }
}
impl Blue { fn paint() {} }
fn use_palette() {
    Red::paint();
    Blue::paint();
    External::paint();
    tool::Red::paint();
    <Red as Printer>::paint();
}
"#,
    )]);
    let targets = s
        .symbols
        .iter()
        .filter(|item| item.name == "paint")
        .map(|item| {
            (
                item.type_owner.as_ref().unwrap().target_hint.as_str(),
                item.symbol_snapshot_id.as_str(),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(targets.len(), 2);
    assert_eq!(s.calls.len(), 6, "{:?}", s.calls);
    for call in &s.calls {
        let hint = call.target_hint.as_deref().unwrap();
        assert_eq!(call.callee_name, "paint");
        let expected = match hint {
            "Red::paint" | "Self::paint" => Some(targets["Red"]),
            "Blue::paint" => Some(targets["Blue"]),
            "External::paint" | "tool::Red::paint" | "<Red as Printer>::paint" => None,
            other => panic!("unexpected call hint {other}"),
        };
        assert_eq!(
            call.callee_symbol_snapshot_id.as_deref(),
            expected,
            "{hint}"
        );
        assert_eq!(
            call.resolution_state,
            if expected.is_some() {
                "resolved"
            } else {
                "unresolved"
            }
        );
    }
}

#[test]
fn a_single_local_method_never_captures_foreign_or_shadowed_paths() {
    let s = syntax_snapshot_for_tests(&[(
        "src/lib.rs",
        r#"
struct Local;
impl Local { fn allocate() {} }
fn with_type<Local>() { Local::allocate(); }
fn imported() { use other::Local; Local::allocate(); }
fn alias() { type Local = Foreign; Local::allocate(); }
fn foreign() { (pkg::Local::allocate)(); Foreign::allocate(); }
mod adjacent { fn call() { Local::allocate(); } }
fn ordinary() { Local::allocate(); }
"#,
    )]);
    assert_eq!(s.calls.len(), 7, "{:?}", s.calls);
    for call in &s.calls {
        let resolved = call.caller_name.as_deref() == Some("ordinary");
        assert_eq!(call.callee_name, "allocate");
        assert_eq!(
            call.callee_symbol_snapshot_id.is_some(),
            resolved,
            "{call:?}"
        );
        if !resolved {
            assert_eq!(call.confidence_tier, "extracted");
            assert!(call.target_hint.as_deref().unwrap().ends_with("::allocate"));
        }
    }
    assert_eq!(
        s.calls
            .iter()
            .filter(|c| c.resolution_state == "resolved")
            .count(),
        1
    );
}

#[test]
fn rust_generic_calls_never_resolve_to_the_type_argument() {
    let s = syntax_snapshot_for_tests(&[(
        "src/lib.rs",
        r#"
struct Codec;
impl Codec { fn encode<T>() {} }
fn decode<T>() {}
fn use_it(reader: Reader) {
    decode::<Other>();
    Codec::encode::<Other>();
    (Foreign::<Other>::encode::<Other>)();
    reader.decode::<Other>();
}
"#,
    )]);
    assert_eq!(s.calls.len(), 4, "{:?}", s.calls);
    for call in &s.calls {
        assert!(matches!(call.callee_name.as_str(), "decode" | "encode"));
        match call.target_hint.as_deref().unwrap() {
            "decode" | "Codec::encode" => assert!(call.callee_symbol_snapshot_id.is_some()),
            "Foreign::<Other>::encode" | "reader.decode" => {
                assert!(call.callee_symbol_snapshot_id.is_none())
            }
            other => panic!("unexpected generic call hint {other}"),
        }
    }
}

#[test]
fn rust_path_capture_remains_bounded_and_preserves_ffi_resolution() {
    let text = format!(
        "fn call() {{ ffi::native(); {}::native(); }}",
        "VeryLong".repeat(64)
    );
    let s = syntax_snapshot_for_tests(&[("lib.rs", &text), ("native.c", "void native(void) {}")]);
    assert_eq!(s.calls.len(), 2, "{:?}", s.calls);
    let ffi = s
        .calls
        .iter()
        .find(|call| call.target_hint.as_deref() == Some("ffi::native"))
        .unwrap();
    assert_eq!(ffi.callee_name, "native");
    assert_eq!(ffi.resolution_state, "resolved");
    let other = s
        .calls
        .iter()
        .find(|call| call.target_hint.as_deref() == Some("<complex receiver>::native"))
        .unwrap();
    assert_eq!(other.resolution_state, "unresolved");
    assert!(other.callee_symbol_snapshot_id.is_none());
}

#[test]
fn ffi_leaf_uses_native_definitions_even_when_a_local_function_has_the_same_name() {
    let rust =
        "fn render() {} fn invoke() { render(); ffi::render(); sdk_sys::other(); } fn other() {}";
    let snapshot = syntax_snapshot_for_tests(&[
        ("src/lib.rs", rust),
        ("src/render.c", "void render(void) {}"),
    ]);
    assert_eq!(snapshot.calls.len(), 3);
    for call in &snapshot.calls {
        let path = snapshot
            .symbols
            .iter()
            .find(|s| Some(&s.symbol_snapshot_id) == call.callee_symbol_snapshot_id.as_ref())
            .map(|s| s.path.as_str());
        assert_eq!(
            path,
            match call.target_hint.as_deref() {
                Some("render") => Some("src/lib.rs"),
                Some("ffi::render") => Some("src/render.c"),
                Some("sdk_sys::other") => None,
                other => panic!("unexpected call {other:?}"),
            }
        );
    }
}

#[test]
fn module_members_and_ambiguous_specializations_respect_local_visibility() {
    let s = syntax_snapshot_for_tests(&[(
        "src/lib.rs",
        r#"
mod first {
    struct Local;
    impl Local { fn make() {} }
    fn build() { Local::make(); Local::make(); }
}
mod second {
    struct Local;
    impl Local { fn make() {} }
    fn build() { Local::make(); }
}
struct Typed<T>(T);
impl Typed<u8> { fn make() {} }
impl Typed<u16> { fn make() {} }
fn ambiguous() { Typed::make(); }
"#,
    )]);
    assert_eq!(s.calls.len(), 4);
    for call in &s.calls {
        if call.target_hint.as_deref() == Some("Typed::make") {
            assert_eq!(call.resolution_state, "unresolved");
            continue;
        }
        let target = s
            .symbols
            .iter()
            .find(|s| Some(&s.symbol_snapshot_id) == call.callee_symbol_snapshot_id.as_ref())
            .unwrap();
        let expected = if call.line_range.start == 5 {
            "first.Local"
        } else {
            "second.Local"
        };
        assert_eq!(target.type_owner.as_ref().unwrap().target_hint, expected);
    }
}
