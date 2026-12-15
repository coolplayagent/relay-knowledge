//! Direct contracts for call-target identity and callable classification.

use super::*;

#[test]
fn call_materialization_keeps_source_receiver_without_using_complex_hint_as_lookup_name() {
    assert_eq!(
        materialized_call_name(None, "demo.Missing.process", Some("Missing.process")),
        "Missing.process"
    );
    assert_eq!(
        materialized_call_name(None, "read", Some("table[stage].read")),
        "read"
    );
    assert_eq!(
        materialized_call_name(None, "println", Some("System.out.println")),
        "println"
    );
    assert_eq!(
        materialized_call_name(Some("resolved"), "read", Some("table[stage].read")),
        "resolved"
    );
    assert_eq!(materialized_call_name(None, "foo.", Some("")), "foo.");
}

#[test]
fn cgo_and_ffi_surfaces_add_leaf_candidate() {
    assert_eq!(
        call_target_name_candidates("C.rk_c_decode", "bridge/go_bridge.go"),
        ["C.rk_c_decode", "rk_c_decode"]
    );
    assert_eq!(
        call_target_name_candidates("ffi::rk_c_decode", "src/lib.rs"),
        ["ffi::rk_c_decode", "rk_c_decode"]
    );
    assert_eq!(
        call_target_name_candidates("crate::ffi::rk_c_decode", "src/lib.rs"),
        ["crate::ffi::rk_c_decode", "rk_c_decode"]
    );
    assert_eq!(
        call_target_name_candidates("openssl_sys::rk_c_decode", "src/lib.rs"),
        ["openssl_sys::rk_c_decode", "rk_c_decode"]
    );
}

#[test]
fn ordinary_member_and_namespace_calls_do_not_alias_to_broad_names() {
    assert_eq!(
        call_target_name_candidates("client.connect", "src/lib.rs"),
        ["client.connect"]
    );
    assert_eq!(
        call_target_name_candidates("module::connect", "src/lib.rs"),
        ["module::connect"]
    );
    assert_eq!(
        call_target_name_candidates("module::sys::connect", "src/lib.rs"),
        ["module::sys::connect"]
    );
    assert_eq!(
        call_target_name_candidates("module.raw.connect", "src/lib.rs"),
        ["module.raw.connect"]
    );
    assert_eq!(
        call_target_name_candidates("client.ffi.connect", "src/lib.rs"),
        ["client.ffi.connect"]
    );
    assert_eq!(
        call_target_name_candidates("std::ffi::CString::new", "src/lib.rs"),
        ["std::ffi::CString::new"]
    );
    assert_eq!(
        call_target_name_candidates("C.connect", "src/lib.rs"),
        ["C.connect"]
    );
    assert_eq!(
        call_target_name_candidates("obj.C.connect", "bridge/go_bridge.go"),
        ["obj.C.connect"]
    );
}

#[test]
fn callable_definitions_exclude_signature_only_declarations() {
    assert!(callable_definition_symbol(
        "function",
        "int rk_c_decode(const char *input) {"
    ));
    assert!(callable_definition_symbol(
        "function",
        "int rk_c_decode(const char *input) { return 0; };"
    ));
    assert!(!callable_definition_symbol(
        "function",
        "int rk_c_decode(const char *input);"
    ));
    assert!(!callable_definition_symbol(
        "function",
        "int rk_c_decode(std::array<int, 1> input = {0});"
    ));
    assert!(!callable_definition_symbol(
        "function_declaration",
        "int rk_c_decode(const char *input)"
    ));
}

#[test]
fn value_call_selection_preserves_offsets_and_excludes_rust_bang_macros() {
    use CallTargetMatch::{Ambiguous, Missing, Unique};
    let rust = ("rust", "macro", "macro_rules! hook {", "src/lib.rs");
    let native = ("c", "macro", "#define hook(x)", "src/hooks.h");
    let function = ("rust", "function", "fn hook() {}", "src/tasks.rs");
    let foreign = ("cpp", "function", "void hook() {}", "src/hooks.cpp");
    let decl = ("c", "function_declaration", "void hook();", "src/hooks.h");
    let module = ("rust", "module", "mod hook {}", "src/lib.rs");
    let select = CallTargetMatch::select_value;
    assert_eq!(
        select("src/lib.rs", [rust, native, module].into_iter()),
        Missing
    );
    assert_eq!(
        select("src/lib.RS", [rust, native, function].into_iter()),
        Unique(2)
    );
    assert_eq!(
        select("src/hooks.c", [rust, native, module].into_iter()),
        Unique(1)
    );
    assert_eq!(
        select("src/lib.rs", [decl, foreign, function].into_iter()),
        Ambiguous
    );
    assert_eq!(
        select("src/tasks.rs", [decl, foreign, function].into_iter()),
        Unique(2)
    );
    assert_eq!(
        select("src/hooks.h", [decl, foreign, module].into_iter()),
        Unique(0)
    );
    assert_eq!(
        select("src/hooks.c", [module, decl, decl].into_iter()),
        Ambiguous
    );
    assert_eq!(
        select("src/hooks.h", [module, decl, decl].into_iter()),
        Ambiguous
    );
    assert_eq!(
        select("src/tasks.rs", [module, function, function].into_iter()),
        Ambiguous
    );
}
