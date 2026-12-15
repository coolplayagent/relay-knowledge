use crate::code::feature_flags::FeatureFlagFileInput;

#[test]
fn configuration_scan_work_suite_cached_lines_preserve_prefix_boundaries_and_reuse_storage() {
    for content in ["", "a", "\n", "\r", "\r\n", "α\r\nβ\rc\n\nd\r\r\n"] {
        let input = FeatureFlagFileInput {
            line_index: Default::default(),
            syntax_root: None,
            repository_id: "repo",
            source_scope: "scope",
            file_id: "file",
            path: "source.py",
            language_id: "python",
            content,
            config_facts: &[],
        };
        assert!(input.line_index.breaks.get().is_none());
        let mut expected = 1;
        for offset in 0..=content.len() {
            if offset > 0 {
                let bytes = content.as_bytes();
                if bytes[offset - 1] == b'\r'
                    || (bytes[offset - 1] == b'\n' && (offset == 1 || bytes[offset - 2] != b'\r'))
                {
                    expected += 1;
                }
            }
            let start = content.as_bytes()[..offset]
                .iter()
                .rposition(|b| matches!(*b, b'\r' | b'\n'))
                .map_or(0, |last| last + 1);
            assert_eq!(input.line_start(offset), start, "{content:?} at {offset}");
            assert_eq!(
                input.line_number(offset),
                expected,
                "{content:?} at {offset}"
            );
        }
        let allocated = input.line_index.breaks.get().unwrap().as_ptr();
        for offset in (0..=content.len()).rev() {
            input.line_number(offset);
        }
        assert_eq!(allocated, input.line_index.breaks.get().unwrap().as_ptr());
    }
}

fn java_input(content: &str) -> FeatureFlagFileInput<'_> {
    FeatureFlagFileInput {
        line_index: Default::default(),
        syntax_root: None,
        repository_id: "repo",
        source_scope: "scope",
        file_id: "file",
        path: "src/Options.java",
        language_id: "java",
        content,
        config_facts: &[],
    }
}

#[test]
fn configuration_scan_work_suite_adjacent_annotations_reuse_only_the_two_recent_lines() {
    use super::super::{metadata, read_adjacent_annotation};
    use crate::domain::CodeConfigMetadata;

    let text = format!(
        "// @config domain=Über hot-reload=false\r\n{}\r\nplain\nnext\nlast",
        "x".repeat(131_072)
    );
    let input = java_input(&text);
    let first = text.find('x').unwrap();
    let plain = text.find("plain").unwrap();
    let mut stored = metadata(&input, first + 1);
    assert_eq!(stored.domain.as_deref(), Some("über"));
    assert_eq!(stored.hot_reload, Some(false));
    stored.domain = Some("different".into());

    let mut reads = Vec::new();
    let mut request = |at| {
        let mut data = CodeConfigMetadata::default();
        input.annotate_line(at, &mut data, |start, result| {
            reads.push(start);
            read_adjacent_annotation(&input, start, result);
        });
        (data.domain, data.hot_reload)
    };
    // A declaration and a later declarator alternate. Positive and negative
    // evidence must both survive, independent of the caller's mutations.
    for i in (1..=8192).rev() {
        assert_eq!(request(plain + 1), (None, None));
        let result = request(first + i * 15);
        assert_eq!(result.0.as_deref(), Some("über"));
        assert_eq!(result.1, Some(false));
    }
    let next = text.find("next").unwrap();
    assert_eq!(request(next), (None, None));
    assert_eq!(request(first + 7).1, Some(false));
    assert_eq!(request(plain), (None, None));
    assert_eq!(reads, [plain, next, plain]);
    assert!(input.line_index.breaks.get().is_some());
}

#[test]
fn adjacent_block_annotation_handles_exact_byte_limits_and_a_split_unicode_prefix() {
    use super::super::metadata;

    for (size, evidence) in [
        (8190, Some("routing")),
        (8192, Some("routing")),
        (8193, None),
    ] {
        let header = "/* @config domain=Routing\n";
        let tail = "\n */\n";
        let padding = "x".repeat(size - header.len() - tail.len());
        let text = format!("前\n{header}{padding}{tail}call");
        let at = text.find("call").unwrap();
        let java = java_input(&text);
        assert_eq!(metadata(&java, at).domain.as_deref(), evidence);

        let other = FeatureFlagFileInput {
            path: "src/other.rs",
            language_id: "rust",
            ..java_input(&text)
        };
        let data = metadata(&other, at + 3);
        assert_eq!(data.source_format, "rust");
        assert_eq!(data.domain, None);
        assert!(other.line_index.breaks.get().is_none());
    }
}
