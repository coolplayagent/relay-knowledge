//! NUL-framed Git raw diff, name-status and worktree-status records.

use super::CodeIndexError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::code) enum GitChange {
    /// Both trees identify this exact path as an ordinary file.
    ModifiedFile {
        path: String,
    },
    AddedOrModified {
        path: String,
    },
    Deleted {
        path: String,
    },
    Renamed {
        old_path: String,
        new_path: String,
    },
    Copied {
        old_path: String,
        new_path: String,
    },
    TypeChanged {
        path: String,
    },
}

/// The stream limiter and the decoder must agree about the two-path records.
/// Raw records put modes and object ids before the status and optional score.
pub(super) fn diff_status_code(token: &[u8]) -> Option<u8> {
    let status = if token.starts_with(b":") {
        token.rsplit(|byte| *byte == b' ').next()?
    } else {
        token
    };
    status.first().copied()
}

fn modified_regular_file(header: &str, path: &str) -> bool {
    // An invalid UTF-8 name may have collapsed onto another path in split_nul.
    // Keep the ordinary tree probes for any uncertain identity or change kind.
    if path.contains(char::REPLACEMENT_CHARACTER) {
        return false;
    }
    let mut fields = header.split(' ');
    let (Some(":100644" | ":100755"), Some("100644" | "100755"), Some(old), Some(new)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    fields.next() == Some("M")
        && fields.next().is_none()
        && matches!(old.len(), 40 | 64)
        && old.len() == new.len()
        && [old, new].iter().all(|id| {
            id.as_bytes().iter().all(u8::is_ascii_hexdigit)
                && id.as_bytes().iter().any(|c| *c != b'0')
        })
}

pub(in crate::code) fn parse_diff_z(bytes: &[u8]) -> Result<Vec<GitChange>, CodeIndexError> {
    let tokens = split_nul(bytes);
    let mut changes = Vec::new();
    let mut index = 0;

    while index < tokens.len() {
        let header = &tokens[index];
        let status = diff_status_code(header.as_bytes());
        index += 1;
        if matches!(status, Some(b'R' | b'C')) {
            let old_path = tokens.get(index).cloned().ok_or_else(|| {
                CodeIndexError::InvalidInput("rename old path is missing".to_owned())
            })?;
            let new_path = tokens.get(index + 1).cloned().ok_or_else(|| {
                CodeIndexError::InvalidInput("rename new path is missing".to_owned())
            })?;
            index += 2;
            if status == Some(b'R') {
                changes.push(GitChange::Renamed { old_path, new_path });
            } else {
                changes.push(GitChange::Copied { old_path, new_path });
            }
            continue;
        }

        let path = tokens
            .get(index)
            .cloned()
            .ok_or_else(|| CodeIndexError::InvalidInput("changed path is missing".to_owned()))?;
        index += 1;
        match status {
            Some(b'D') => changes.push(GitChange::Deleted { path }),
            Some(b'T') => changes.push(GitChange::TypeChanged { path }),
            Some(b'M') if modified_regular_file(header, &path) => {
                changes.push(GitChange::ModifiedFile { path });
            }
            _ => changes.push(GitChange::AddedOrModified { path }),
        }
    }

    Ok(changes)
}

pub(in crate::code) fn split_nul(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).to_string())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::code) struct WorktreePathChange {
    pub(in crate::code) status: String,
    pub(in crate::code) path: String,
    pub(in crate::code) deleted_source: Option<String>,
}

impl WorktreePathChange {
    pub(in crate::code) fn is_untracked(&self) -> bool {
        self.status == "??"
    }

    pub(in crate::code) fn has_index_change(&self) -> bool {
        self.status
            .as_bytes()
            .first()
            .is_some_and(|status| *status != b' ' && *status != b'?')
    }

    pub(in crate::code) fn has_worktree_change(&self) -> bool {
        self.status
            .as_bytes()
            .get(1)
            .is_some_and(|status| *status != b' ' && *status != b'?')
    }
}

pub(in crate::code) fn worktree_changed_paths(status: &[u8]) -> Vec<WorktreePathChange> {
    let tokens = split_nul(status);
    let mut changes = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.len() < 4 {
            index += 1;
            continue;
        }
        let status = &token[..2];
        let path = token[3..].to_owned();
        if (status.contains('R') || status.contains('C')) && tokens.get(index + 1).is_some() {
            let source = tokens[index + 1].clone();
            changes.push(WorktreePathChange {
                status: status.to_owned(),
                path,
                deleted_source: status.contains('R').then_some(source),
            });
            index += 2;
            continue;
        }
        changes.push(WorktreePathChange {
            status: status.to_owned(),
            path,
            deleted_source: None,
        });
        index += 1;
    }

    changes
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
