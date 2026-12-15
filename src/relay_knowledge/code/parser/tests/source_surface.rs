use crate::domain::{CodeIndexSnapshot, CodeRepositoryRegistration};

use super::*;

#[test]
fn small_code_files_keep_uncovered_import_surface_chunks() {
    let snapshot = parse_source_snapshot(
        "src/lib.rs",
        br#"
use crate::runtime::Runtime;

pub fn run(runtime: Runtime) {
    runtime.start();
}
"#,
    );

    let file_chunk = snapshot
        .chunks
        .iter()
        .find(|chunk| chunk.symbol_snapshot_id.is_none())
        .expect("small file should keep uncovered import surface");

    assert!(file_chunk.content.contains("use crate::runtime::Runtime"));
    assert!(file_chunk.content.contains("runtime.start()"));
}

#[test]
fn fully_covered_code_files_do_not_add_redundant_file_chunks() {
    let snapshot = parse_source_snapshot("src/lib.rs", b"pub fn run() {}\n");

    assert!(
        snapshot
            .chunks
            .iter()
            .all(|chunk| chunk.symbol_snapshot_id.is_some()),
        "file chunks should not duplicate fully covered symbol chunks: {:?}",
        snapshot.chunks
    );
}

#[test]
fn csharp_member_invocations_are_indexed_as_calls() {
    let snapshot = parse_source_snapshot(
        "src/RuntimeService.cs",
        br#"
using System;

class BufferSink {
    byte[] RentBuffer(int size) => new byte[size];
    void Write(byte[] buffer) {}
}

class RuntimeService {
    void Dispatch(BufferSink sink, int size) {
        Func<byte[], byte[]> returnBuffer = rented => rented;
        var buffer = sink.RentBuffer(size);
        sink.Write(returnBuffer(buffer));
    }
}
"#,
    );

    assert_call(&snapshot, "RentBuffer");
    assert_call(&snapshot, "Write");
    assert_call(&snapshot, "returnBuffer");
}

#[test]
fn swift_member_invocations_are_indexed_as_calls() {
    let snapshot = parse_source_snapshot(
        "Sources/App/RequestPipeline.swift",
        br#"
import Foundation

protocol SessionClient {
    func request(url: URL) async throws -> Data
}

final class RequestPipeline {
    let client: SessionClient

    init(client: SessionClient) {
        self.client = client
    }

    func dispatch(url: URL) async throws -> Data {
        try await client.request(url: url)
    }
}
"#,
    );

    assert!(
        snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.name == "request" && symbol.kind == "method"),
        "Swift protocol request definition should be indexed: {:?}",
        snapshot.symbols
    );
    assert_call(&snapshot, "request");
    assert_no_call(&snapshot, "url");
}

#[test]
fn same_line_calls_retain_each_utf8_selector_without_definitions_or_locals() {
    for (path, fixture) in [
        (
            "src/scale.php",
            "<?php\n// 数值\nfunction twice($x) { return step($x) + step(2); }\n",
        ),
        (
            "src/scale.rb",
            "# 数值\ndef twice(x)\n  step(x) + step(2)\nend\n",
        ),
        (
            "src/Scale.swift",
            "// 数值\nfunc twice(_ x: Int) -> Int { return step(x) + step(2) }\n",
        ),
    ] {
        for content in [fixture.to_owned(), fixture.replace('\n', "\r\n")] {
            let snapshot = parse_source_snapshot(path, content.as_bytes());
            let mut actual = snapshot
                .references
                .iter()
                .filter(|r| r.kind == "call")
                .map(|r| {
                    (
                        r.name.as_str(),
                        r.byte_range.start as usize,
                        r.byte_range.end as usize,
                        r.line_range.start,
                        r.line_range.end,
                    )
                })
                .collect::<Vec<_>>();
            actual.sort_unstable();
            let expected = content
                .match_indices("step(")
                .map(|(start, _)| {
                    let line = content[..start].bytes().filter(|b| *b == b'\n').count() as u32 + 1;
                    ("step", start, start + 4, line, line)
                })
                .collect::<Vec<_>>();
            assert_eq!(actual, expected, "{path}");
        }
    }
}

#[test]
fn ruby_calls_distinguish_explicit_sends_shadowed_names_and_declarations() {
    let snapshot = parse_source_snapshot(
        "src/jobs.rb",
        br#"
class Jobs
  def invoke(receiver, input, timeout: 1, **options, &callback)
    cached = input
    receiver.flush(cached, timeout, options)
    yield cached if callback
    completed
    input()
    [cached].each { |item| consume item }
  end

  def completed
    true
  end
end
"#,
    );
    for name in ["flush", "completed", "input", "each", "consume"] {
        assert_eq!(
            snapshot
                .references
                .iter()
                .filter(|r| r.kind == "call" && r.name == name)
                .count(),
            1,
            "{name}"
        );
    }
    for name in [
        "Jobs", "invoke", "receiver", "timeout", "options", "callback", "cached", "item",
    ] {
        assert_no_call(&snapshot, name);
    }
}

#[test]
fn php_callable_placeholders_are_not_invocations_and_spread_arguments_are_calls() {
    let snapshot = parse_source_snapshot(
        "src/handler.php",
        br#"<?php
$a = handler(...);
$b = $obj->save(...);
$c = Store::commit(...);
$d = \Vendor\dispatch(...);
process(...$values);
$obj?->notify();
"#,
    );
    for name in ["handler", "save", "commit", "dispatch", "values", "obj"] {
        assert_no_call(&snapshot, name);
    }
    assert_call(&snapshot, "process");
    assert_call(&snapshot, "notify");
}

#[test]
fn swift_chained_calls_use_the_terminal_member_and_exclude_argument_and_type_names() {
    let source =
        b"func render() { let f = Factory<Widget>(); f.render(page: input()); factory()(); }";
    let snapshot = parse_source_snapshot("src/Render.swift", source);
    for name in ["Factory", "render", "input", "factory"] {
        let calls: Vec<_> = snapshot
            .references
            .iter()
            .filter(|r| r.kind == "call" && r.name == name)
            .collect();
        assert_eq!(calls.len(), 1, "{name}");
        let range = &calls[0].byte_range;
        assert_eq!(
            &source[range.start as usize..range.end as usize],
            name.as_bytes()
        );
    }
    for name in ["page", "Widget", "f"] {
        assert_no_call(&snapshot, name);
    }
}

fn assert_call(snapshot: &CodeIndexSnapshot, name: &str) {
    assert!(
        snapshot
            .references
            .iter()
            .any(|reference| reference.name == name && reference.kind == "call"),
        "{name} call should be indexed: {:?}",
        snapshot.references
    );
}

fn assert_no_call(snapshot: &CodeIndexSnapshot, name: &str) {
    assert!(
        snapshot
            .references
            .iter()
            .all(|reference| reference.name != name || reference.kind != "call"),
        "{name} should not be indexed as a call: {:?}",
        snapshot.references
    );
}

fn parse_source_snapshot(path: &str, source: &[u8]) -> CodeIndexSnapshot {
    let registration =
        CodeRepositoryRegistration::new("repo", "alias", "/tmp/repo", Vec::new(), Vec::new())
            .expect("registration should validate");
    let mut build = SnapshotBuild::new(
        &registration,
        "commit".to_owned(),
        "tree".to_owned(),
        true,
        1,
        0,
    );

    parse_indexed_file(&mut build, path, source).expect("file should parse");

    build.finish()
}

#[test]
fn maven_xml_surface_windows_preserve_bytes_and_whitespace() {
    let content = format!(
        "  <project>\n<description>{}</description>\n</project>\n",
        "多字节 text ".repeat(1800)
    );
    let snapshot = parse_source_snapshot("pom.xml", content.as_bytes());
    let mut chunks = snapshot
        .chunks
        .iter()
        .filter(|chunk| chunk.symbol_snapshot_id.is_none())
        .collect::<Vec<_>>();
    chunks.sort_by_key(|chunk| chunk.byte_range.start);
    assert!(chunks.len() > 2);
    let mut assembled = String::new();
    for chunk in chunks {
        assert_eq!(chunk.byte_range.start as usize, assembled.len());
        assert_eq!(
            chunk.content.len(),
            (chunk.byte_range.end - chunk.byte_range.start) as usize
        );
        assert!(chunk.content.len() <= 8_000);
        assembled.push_str(&chunk.content);
    }
    assert_eq!(assembled, content);
}

#[test]
fn foreign_selectors_do_not_bind_to_an_unqualified_local_function() {
    for (path, source, hints) in [
        (
            "src/demo.php",
            r"<?php
function record() {}
\Vendor\record();
namespace\Local\record();
Storage::record();
$box?->record();",
            vec![
                r"\Vendor\record",
                r"namespace\Local\record",
                "Storage::record",
                "$box.record",
            ],
        ),
        (
            "src/Demo.swift",
            "func record() -> Int { 1 }\nfunc run() -> Int { return box.record() + sink.record() }",
            vec!["box.record", "sink.record"],
        ),
        (
            "src/demo.rb",
            "def record\n  true\nend\ndef run(sink)\n  sink.record\nend\n",
            vec!["sink.record"],
        ),
    ] {
        let snapshot = parse_source_snapshot(path, source.as_bytes());
        let mut calls = snapshot
            .references
            .iter()
            .filter(|r| r.kind == "call")
            .collect::<Vec<_>>();
        calls.sort_by_key(|r| r.byte_range.start);
        assert_eq!(calls.len(), hints.len(), "{path}: {calls:?}");
        for (call, hint) in calls.into_iter().zip(hints) {
            assert_eq!(call.name, "record");
            assert_eq!(call.target_hint.as_deref(), Some(hint), "{path}");
            assert!(call.target_symbol_snapshot_id.is_none());
            assert_eq!(call.resolution_state, "unresolved");
            assert_eq!(call.confidence_tier, "extracted");
        }
    }
}

#[test]
fn ruby_blocks_inherit_locals_and_methods_do_not_leak_their_bindings() {
    let snapshot = parse_source_snapshot(
        "src/scope.rb",
        br#"
def collect(values)
  label = 1
  values.each { |item| memo = item; consume(label, item, memo) }
  memo
end
def show
  label
end
"#,
    );
    let mut calls = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .map(|r| r.name.as_str())
        .collect::<Vec<_>>();
    calls.sort_unstable();
    assert_eq!(calls, ["consume", "each", "label", "memo"]);
}

#[test]
fn code_index_persistence_performance_suite_rust_member_spans_are_unique_even_in_chains() {
    let mut source = String::from("// 数值\r\nfn read(input: Value) {\r\n");
    for _ in 0..32 {
        source.push_str("    input.step().step(); input\r\n        .step::<u8>();\r\n");
    }
    source.push_str("}\r\n");
    let snapshot = parse_source_snapshot("src/lib.rs", source.as_bytes());
    let mut sites = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .map(|r| {
            assert_eq!(r.name, "step");
            assert!(
                r.target_hint
                    .as_deref()
                    .is_some_and(|h| h.ends_with(".step"))
            );
            assert_eq!(r.confidence_tier, "extracted");
            (
                r.byte_range.start as usize,
                r.byte_range.end as usize,
                r.line_range.start,
            )
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    let expected = source
        .match_indices("step")
        .map(|(start, name)| {
            let line = 1 + source.as_bytes()[..start]
                .iter()
                .filter(|b| **b == b'\n')
                .count() as u32;
            (start, start + name.len(), line)
        })
        .collect::<Vec<_>>();
    assert_eq!(sites.len(), 96);
    assert_eq!(sites, expected);
}

#[test]
fn code_index_persistence_performance_suite_rust_computed_callees_keep_only_named_sites() {
    let source = r#"
fn run(handlers: Handlers, hooks: Hooks, mut task: Task, pointer: Ptr) {
    (|| { stage(); render!(value) })();
    (move |item| { emit(item) })(acquire());
    factory()();
    (handlers[pick()])();
    (if ready() { left } else { right })();
    ({ prepare(); callback })();
    (/* comment */ ArcBox::build::<Data>)();
    (&mut task)();
    (*pointer)();
    ((hooks.finish))();
}
"#;
    let snapshot = parse_source_snapshot("src/lib.rs", source.as_bytes());
    let mut calls = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .map(|r| {
            let site = &source[r.byte_range.start as usize..r.byte_range.end as usize];
            (r.byte_range.start, r.name.as_str(), site)
        })
        .collect::<Vec<_>>();
    calls.sort_unstable();
    assert_eq!(
        calls
            .into_iter()
            .map(|(_, name, site)| (name, site))
            .collect::<Vec<_>>(),
        [
            ("stage", "stage"),
            ("render", "render"),
            ("emit", "emit"),
            ("acquire", "acquire"),
            ("factory", "factory"),
            ("pick", "pick"),
            ("ready", "ready"),
            ("prepare", "prepare"),
            ("build", "ArcBox::build"),
            ("task", "task"),
            ("pointer", "pointer"),
            ("finish", "finish"),
        ]
    );
    assert_eq!(snapshot.calls.len(), 12);
}

#[test]
fn rust_callable_wrappers_stop_at_the_syntax_budget() {
    let source = format!(
        "fn flow() {{ {}named{}(); {}indirect{}(); ({}hidden)(); visible(); }}",
        "(".repeat(16),
        ")".repeat(16),
        "(".repeat(17),
        ")".repeat(17),
        "/* tag */".repeat(20),
    );
    let snapshot = parse_source_snapshot("src/lib.rs", source.as_bytes());
    assert_call(&snapshot, "named");
    assert_no_call(&snapshot, "indirect");
    assert_no_call(&snapshot, "hidden");
    assert_call(&snapshot, "visible");
}

#[test]
fn rust_bang_calls_preserve_lexical_scope_namespaces_and_terminal_bytes() {
    let source = r#"
fn emit() {}
fn before() { emit!(); }
macro_rules! emit { () => { 1 } }
fn after() {
    emit();
    emit /* site */ !();
    {
        macro_rules! emit { () => { 2 } }
        emit![];
    }
    emit!{};
    crate::emit!();
    ::remote::emit!();
}
mod child {
    fn entry() { emit!(); }
    macro_rules! nested { () => { 3 } }
}
fn outside() { nested!(); }
#[cfg(feature="other")]
// Conditional shadow
macro_rules! emit { () => { 4 } }
fn conditional() { emit!(); }
"#;
    let snapshot = parse_source_snapshot("src/lib.rs", source.as_bytes());
    let mut refs = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .collect::<Vec<_>>();
    refs.sort_by_key(|r| r.byte_range.start);
    let expected = [
        ("emit!", None),
        ("emit", Some(2)),
        ("emit!", Some(4)),
        ("emit!", Some(9)),
        ("emit!", Some(4)),
        ("crate::emit!", None),
        ("::remote::emit!", None),
        ("emit!", Some(4)),
        ("nested!", None),
        ("emit!", None),
    ];
    assert_eq!(refs.len(), expected.len());
    for (call, (hint, target)) in refs.iter().zip(expected) {
        assert_eq!(call.target_hint.as_deref(), Some(hint));
        assert_eq!(
            &source[call.byte_range.start as usize..call.byte_range.end as usize],
            call.name
        );
        let symbol = snapshot
            .symbols
            .iter()
            .find(|s| Some(&s.symbol_snapshot_id) == call.target_symbol_snapshot_id.as_ref());
        assert_eq!(
            symbol.map(|s| s.line_range.start),
            target,
            "{hint} line {}",
            call.line_range.start
        );
        if let Some(symbol) = symbol {
            assert_eq!(symbol.kind == "macro", hint.ends_with('!'));
            assert_eq!(call.resolution_state, "resolved");
        } else {
            assert!(call.target_symbol_snapshot_id.is_none());
            assert_eq!(call.resolution_state, "unresolved");
            assert_eq!(call.confidence_tier, "extracted");
        }
    }
}

#[test]
fn rust_macro_visibility_and_hints_stop_at_bounded_syntax_limits() {
    let source = format!(
        "macro_rules! hook {{ () => {{ 1 }} }}\nfn run() {{ {}hook!();{} {}::hook!(); }}\n{}macro_rules! hook {{ () => {{ 2 }} }}\nfn last() {{ hook!(); }}",
        "{".repeat(130),
        "}".repeat(130),
        "library".repeat(40),
        "// note\n".repeat(34)
    );
    let snapshot = parse_source_snapshot("lib.rs", source.as_bytes());
    let calls = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .collect::<Vec<_>>();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|r| r.target_symbol_snapshot_id.is_none()
        && r.name == "hook"
        && r.confidence_tier == "extracted"
        && r.resolution_state == "unresolved"));
    assert!(
        calls
            .iter()
            .any(|r| r.target_hint.as_deref() == Some("<macro>!"))
    );
}

#[test]
fn python_bound_calls_retain_names_without_promoting_computed_callees() {
    let source = r#"
def inspect(client, names, i):
    client.decode().decode()
    ( # inline
        client.decode
    )(load())
    (named)()
    names[choose(i)]()
    (left if decide() else right)()
    (lambda x: receive(x))(build())
    make()()
    dict[str, Token]()
    (first + second)()
    client.读取()
"#;
    let snapshot = parse_source_snapshot("src/task.py", source.as_bytes());
    let mut calls = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call")
        .collect::<Vec<_>>();
    calls.sort_unstable_by_key(|r| r.byte_range.start);
    assert_eq!(
        calls.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        [
            "decode", "decode", "decode", "load", "named", "choose", "decide", "receive", "build",
            "make", "读取"
        ]
    );
    for r in calls {
        let begin = r.byte_range.start as usize;
        assert_eq!(&source[begin..r.byte_range.end as usize], r.name);
        let line = source[..begin].bytes().filter(|c| *c == b'\n').count() as u32 + 1;
        assert_eq!((r.line_range.start, r.line_range.end), (line, line));
        if r.name == "decode" || r.name == "读取" {
            assert!(r.target_hint.as_deref().unwrap().starts_with("client."));
            assert_eq!(r.confidence_tier, "extracted");
        }
    }
}

#[test]
fn python_soft_keyword_assignment_requires_an_access_after_arguments() {
    let source = r#"
type Result[T] = list[T]
type Alias = Other
type Next = factory()
type(self).reported = True
type (value).member.inner = report()
type(obj)[idx] = value
type(obj).data[idx] = value
type(self).claimed: bool = True
type(build()).seen = True
type("Demo", (), {}).allowed = False
"#;
    let snapshot = parse_source_snapshot("src/state.py", source.as_bytes());
    let mut lines = snapshot
        .references
        .iter()
        .filter(|r| r.kind == "call" && r.name == "type")
        .map(|r| {
            assert_eq!(
                &source[r.byte_range.start as usize..r.byte_range.end as usize],
                "type"
            );
            r.line_range.start
        })
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [5, 6, 7, 8, 9, 10, 11]);
    for name in ["factory", "report", "build"] {
        assert_call(&snapshot, name);
    }
    for name in ["Result", "Alias", "Other", "idx", "member"] {
        assert_no_call(&snapshot, name);
    }
}

#[test]
fn python_call_recovery_stays_inside_selector_and_assignment_depth_budgets() {
    let source = format!(
        "type(obj){} = value\n{}ignored{}()\n(  # note\n{}obj.hidden\n)()\n(visible)()\n",
        ".field".repeat(18),
        "(".repeat(18),
        ")".repeat(18),
        "# another\n".repeat(17),
    );
    let snapshot = parse_source_snapshot("src/limits.py", source.as_bytes());
    assert_call(&snapshot, "visible");
    for name in ["ignored", "hidden", "type", "field"] {
        assert_no_call(&snapshot, name);
    }
}
