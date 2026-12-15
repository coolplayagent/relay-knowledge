//! Native aliases share one bounded selection per candidate name. Offsets
//! refer to the immutable symbol group supplied by each indexing backend.

use std::collections::BTreeSet;

use super::{CallTargetMatch, callable_definition_symbol};

pub(crate) struct NativeTargets {
    pub cgo: CallTargetMatch,
    pub rust_ffi: CallTargetMatch,
}

impl NativeTargets {
    pub(crate) fn select<'a>(
        symbols: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)> + Clone,
    ) -> Option<Self> {
        let mut c = false;
        let mut cpp = false;
        for (language, kind, _, _) in symbols.clone() {
            if matches!(kind, "function" | "function_declaration") {
                c |= language == "c";
                cpp |= language == "cpp";
            }
        }
        if !c && !cpp {
            return None;
        }
        let cgo = if c {
            select(symbols.clone(), false)
        } else {
            CallTargetMatch::Missing
        };
        let rust_ffi = if cpp { select(symbols, true) } else { cgo };
        Some(Self { cgo, rust_ffi })
    }
}

fn select<'a>(
    symbols: impl Iterator<Item = (&'a str, &'a str, &'a str, &'a str)> + Clone,
    include_cpp: bool,
) -> CallTargetMatch {
    let native = |language: &str| language == "c" || (include_cpp && language == "cpp");
    // A definition inherits a prior static declaration in its translation unit.
    // Index traversal order must not change that linkage evidence.
    let internal_paths = symbols
        .clone()
        .filter(|(language, kind, signature, _)| {
            native(language)
                && matches!(*kind, "function" | "function_declaration")
                && !proven_external_linkage(signature)
        })
        .map(|(_, _, _, path)| path)
        .collect::<BTreeSet<_>>();
    let mut declaration = None;
    let mut declaration_count = 0u8;
    let mut definition = None;
    for (symbol, (language, kind, signature, path)) in symbols.enumerate() {
        if !native(language)
            || !matches!(kind, "function" | "function_declaration")
            || internal_paths.contains(path)
        {
            continue;
        }
        if callable_definition_symbol(kind, signature) {
            if definition.is_some() {
                return CallTargetMatch::Ambiguous;
            }
            definition = Some(symbol);
        } else {
            declaration = Some(symbol);
            declaration_count = declaration_count.saturating_add(1).min(2);
        }
    }
    if let Some(symbol) = definition {
        return CallTargetMatch::Unique(symbol);
    }
    match (declaration_count, declaration) {
        (0, _) => CallTargetMatch::Missing,
        (1, Some(symbol)) => CallTargetMatch::Unique(symbol),
        _ => CallTargetMatch::Ambiguous,
    }
}

fn proven_external_linkage(signature: &str) -> bool {
    let bytes = signature.as_bytes();
    let mut position = 0;
    let mut depth = 0usize;
    while position < bytes.len() {
        let rest = &bytes[position..];
        if rest.starts_with(b"/*") {
            position += rest
                .windows(2)
                .position(|pair| pair == b"*/")
                .map_or(rest.len(), |end| end + 2);
            continue;
        }
        if rest.starts_with(b"//") {
            // Display signatures collapse source lines, potentially hiding a
            // later storage class inside a line comment.
            return false;
        }
        match bytes[position] {
            b'"' | b'\'' => {
                let quote = bytes[position];
                position += 1;
                while position < bytes.len() {
                    let byte = bytes[position];
                    position += 1;
                    if byte == b'\\' {
                        position = (position + 1).min(bytes.len());
                    } else if byte == quote {
                        break;
                    }
                }
                continue;
            }
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b'{' | b';' if depth == 0 => return true,
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = position;
                position += 1;
                while position < bytes.len()
                    && (bytes[position].is_ascii_alphanumeric() || bytes[position] == b'_')
                {
                    position += 1;
                }
                if depth == 0 && &bytes[start..position] == b"static" {
                    return false;
                }
                continue;
            }
            _ => {}
        }
        position += 1;
    }
    // A bounded excerpt without a terminator cannot prove external linkage.
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cgo_linkage_ignores_parameters_bodies_comments_and_attribute_strings() {
        for signature in [
            "int decode(int a[static 1]) {",
            "int decode(void) { static int cache; }",
            "/* static */ int decode(void);",
            "__attribute__((annotate(\"static \\\" marker\"))) int decode(void);",
        ] {
            assert!(proven_external_linkage(signature), "{signature}");
        }
        assert!(!proven_external_linkage(
            "__attribute__((unused)) static int decode(void);"
        ));
        assert!(!proven_external_linkage("static inline int decode(void) {"));
        for signature in [
            "int // note static decode(void) {",
            "__attribute__((annotate(\"truncated",
            "int decode(",
            "int /* incomplete",
        ] {
            assert!(!proven_external_linkage(signature), "{signature}");
        }
    }

    #[test]
    fn cgo_linkage_is_inherited_within_a_file_without_hiding_other_files() {
        let symbols = [
            (1, "c", "function", "int decode(void) {", "private.c"),
            (
                2,
                "c",
                "function_declaration",
                "static int decode(void);",
                "private.c",
            ),
            (
                3,
                "c",
                "function",
                "int decode(int a[static 1]) {",
                "public.c",
            ),
        ];
        let tuples = || {
            symbols
                .iter()
                .map(|(_, lang, kind, sig, path)| (*lang, *kind, *sig, *path))
        };
        assert_eq!(
            NativeTargets::select(tuples().take(2)).unwrap().cgo,
            CallTargetMatch::Missing
        );
        assert_eq!(
            NativeTargets::select(tuples()).unwrap().cgo,
            CallTargetMatch::Unique(2)
        );
    }

    #[test]
    fn rust_ffi_excludes_ordinary_rust_names_and_shared_cpp_names_remain_ambiguous() {
        let symbols = [
            ("rust", "method", "fn decode() {}", "src/lib.rs"),
            ("cpp", "function", "int decode() {", "adapter.cpp"),
            ("c", "function", "int decode() {", "other.c"),
        ];
        assert!(NativeTargets::select(symbols.into_iter().take(1)).is_none());
        let only_cpp = NativeTargets::select(symbols.into_iter().take(2)).unwrap();
        assert_eq!(only_cpp.cgo, CallTargetMatch::Missing);
        assert_eq!(only_cpp.rust_ffi, CallTargetMatch::Unique(1));
        let both = NativeTargets::select(symbols.into_iter()).unwrap();
        assert_eq!(both.cgo, CallTargetMatch::Unique(2));
        assert_eq!(both.rust_ffi, CallTargetMatch::Ambiguous);
    }
}
