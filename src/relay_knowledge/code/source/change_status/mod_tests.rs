use super::*;

#[test]
fn name_status_parser_preserves_add_delete_rename_copy_and_type_changes() {
    let changes = parse_diff_z(
        b"M\0src/lib.rs\0D\0old.rs\0R100\0before.rs\0after.rs\0C100\0a.rs\0b.rs\0T\0link\0",
    )
    .expect("valid name-status records should parse");

    assert_eq!(
        changes,
        [
            GitChange::AddedOrModified {
                path: "src/lib.rs".to_owned(),
            },
            GitChange::Deleted {
                path: "old.rs".to_owned(),
            },
            GitChange::Renamed {
                old_path: "before.rs".to_owned(),
                new_path: "after.rs".to_owned(),
            },
            GitChange::Copied {
                old_path: "a.rs".to_owned(),
                new_path: "b.rs".to_owned(),
            },
            GitChange::TypeChanged {
                path: "link".to_owned(),
            },
        ]
    );
}

#[test]
fn worktree_change_flags_distinguish_index_worktree_and_untracked_states() {
    let staged = WorktreePathChange {
        status: "M ".to_owned(),
        path: "staged.rs".to_owned(),
        deleted_source: None,
    };
    let unstaged = WorktreePathChange {
        status: " M".to_owned(),
        path: "unstaged.rs".to_owned(),
        deleted_source: None,
    };
    let untracked = WorktreePathChange {
        status: "??".to_owned(),
        path: "new.rs".to_owned(),
        deleted_source: None,
    };

    assert!(staged.has_index_change());
    assert!(!staged.has_worktree_change());
    assert!(!unstaged.has_index_change());
    assert!(unstaged.has_worktree_change());
    assert!(untracked.is_untracked());
}

#[test]
fn raw_modified_blob_proof_requires_both_regular_modes_and_complete_ids() {
    for digits in [40, 64] {
        let old = "a".repeat(digits);
        let new = "b".repeat(digits);
        let header = format!(":100644 100755 {old} {new} M");
        let name = "src/two names\tand\nlines.rs";
        let diff = format!("{header}\0{name}\0");
        assert_eq!(
            parse_diff_z(diff.as_bytes()).unwrap(),
            [GitChange::ModifiedFile {
                path: name.to_owned()
            }]
        );
        for uncertain in [
            header.replace("100644", "160000"),
            header.replace("100755", "160000"),
            header.replace("100755", "120000"),
            header.replace(&old, &"0".repeat(digits)),
            header.replace(&new, &"x".repeat(digits)),
            header.replace(&old, "aaa"),
            header.replace(&new, "ccc"),
            header.replace(" M", " M50"),
        ] {
            let input = format!("{uncertain}\0lib.rs\0");
            assert!(
                matches!(
                    parse_diff_z(input.as_bytes()).unwrap().as_slice(),
                    [GitChange::AddedOrModified { .. }]
                ),
                "{uncertain}"
            );
        }
        let mut invalid = format!("{header}\0src/").into_bytes();
        invalid.extend_from_slice(b"\xFF.rs\0");
        assert!(matches!(
            parse_diff_z(&invalid).unwrap().as_slice(),
            [GitChange::AddedOrModified { .. }]
        ));
    }
}

#[test]
fn raw_pairs_and_type_changes_keep_their_own_gitlink_handling() {
    let stream = b":100644 100644 a b R099\0:old name\0new\0\
        :100644 100644 a b C100\0source\0copy\0\
        :100644 160000 a b T\0tree\0:100644 000000 a b D\0removed\0";
    let records = parse_diff_z(stream).unwrap();
    assert!(matches!(records.as_slice(),
        [GitChange::Renamed { old_path, new_path },
         GitChange::Copied { old_path: original, new_path: copy },
         GitChange::TypeChanged { path },
         GitChange::Deleted { path: removed }]
        if old_path == ":old name" && new_path == "new"
         && original == "source" && copy == "copy" && path == "tree" && removed == "removed"));
}
