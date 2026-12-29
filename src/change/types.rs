//! The kinds of change a semdif can record.

use super::{
    Change, ConstantChanged, DirectoryChange, ExpressionChanged, FileAdded, FileChanged,
    FileDeleted, FileMoved, FileRenamed, HashCheck, IdentifierRenamed, ImportMoved, LineAdded,
    LineModified, LineRemoved, NamedBlockAdded, NamedBlockRemoved, Scope, WhitespaceAdded,
    WhitespaceRemoved, WordChanged,
};
use crate::semdif::SemdifFields;

/// One kind of change a semdif can record.
///
/// `kind` is the semdif type name. `from` builds that change from the scope
/// and details of one record.
pub(crate) struct ChangeType {
    pub(crate) kind: &'static str,
    pub(crate) from: fn(Scope, SemdifFields) -> Result<Box<dyn Change>, String>,
}

/// Each kind of change a semdif can record.
pub(crate) const CHANGE_TYPES: &[ChangeType] = &[
    ChangeType {
        kind: FileRenamed::KIND,
        from: FileRenamed::from,
    },
    ChangeType {
        kind: FileMoved::KIND,
        from: FileMoved::from,
    },
    ChangeType {
        kind: FileDeleted::KIND,
        from: FileDeleted::from,
    },
    ChangeType {
        kind: FileAdded::KIND,
        from: FileAdded::from,
    },
    ChangeType {
        kind: HashCheck::KIND,
        from: HashCheck::from,
    },
    ChangeType {
        kind: FileChanged::KIND,
        from: FileChanged::from,
    },
    ChangeType {
        kind: LineAdded::KIND,
        from: LineAdded::from,
    },
    ChangeType {
        kind: NamedBlockAdded::KIND,
        from: NamedBlockAdded::from,
    },
    ChangeType {
        kind: NamedBlockRemoved::KIND,
        from: NamedBlockRemoved::from,
    },
    ChangeType {
        kind: LineRemoved::KIND,
        from: LineRemoved::from,
    },
    ChangeType {
        kind: LineModified::KIND,
        from: LineModified::from,
    },
    ChangeType {
        kind: IdentifierRenamed::KIND,
        from: IdentifierRenamed::from,
    },
    ChangeType {
        kind: ImportMoved::KIND,
        from: ImportMoved::from,
    },
    ChangeType {
        kind: ConstantChanged::KIND,
        from: ConstantChanged::from,
    },
    ChangeType {
        kind: ExpressionChanged::KIND,
        from: ExpressionChanged::from,
    },
    ChangeType {
        kind: WordChanged::KIND,
        from: WordChanged::from,
    },
    ChangeType {
        kind: WhitespaceAdded::KIND,
        from: WhitespaceAdded::from,
    },
    ChangeType {
        kind: WhitespaceRemoved::KIND,
        from: WhitespaceRemoved::from,
    },
    ChangeType {
        kind: DirectoryChange::ADDED_KIND,
        from: directory_added,
    },
    ChangeType {
        kind: DirectoryChange::DELETED_KIND,
        from: directory_deleted,
    },
];

/// The change type with this semdif name.
pub(crate) fn change_type(kind: &str) -> Option<&'static ChangeType> {
    for change_type in CHANGE_TYPES {
        if change_type.kind == kind {
            return Some(change_type);
        }
    }
    None
}

/// An added directory recorded in a semdif.
fn directory_added(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
    DirectoryChange::from(scope, fields, DirectoryChange::ADDED_KIND)
}

/// A deleted directory recorded in a semdif.
fn directory_deleted(scope: Scope, fields: SemdifFields) -> Result<Box<dyn Change>, String> {
    DirectoryChange::from(scope, fields, DirectoryChange::DELETED_KIND)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::change_type;

    #[test]
    fn an_unknown_kind_has_no_change_type() {
        assert!(change_type("line-comment-added").is_none());
        assert!(change_type("directory-added").is_some());
        assert!(change_type("directory-deleted").is_some());
    }
}
