//! The change records read from a semdif file.

use super::fields::SemdifFields;

use crate::change::{
    ChangeList, ConstantChanged, DirectoryChange, ExpressionChanged, FileAdded, FileChanged,
    FileDeleted, FileMoved, FileRenamed, IdentifierRenamed, ImportMoved, LineAdded, LineModified,
    LineRemoved, NamedBlockAdded, NamedBlockRemoved, Scope, WhitespaceAdded, WhitespaceRemoved,
    WordChanged,
};
/// The changes recorded in a semdif file.
///
/// The header and the summary are not needed to replay the edits. A change
/// whose kind is not known is rejected so an unsupported edit is not skipped.
pub(crate) fn parse_changes(document: &str) -> Result<ChangeList, String> {
    let mut lines = document.lines();
    if !lines.any(|line| line.trim() == "changes:") {
        return Ok(ChangeList::new());
    }
    let mut found = ChangeList::new();
    let mut record: Option<PartialChange> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if let Some(done) = record.take() {
                done.finish(&mut found)?;
            }
            record = Some(PartialChange::start(rest)?);
            continue;
        }
        let record = record
            .as_mut()
            .ok_or_else(|| format!("unexpected field in semdif: {trimmed}"))?;
        record.read(trimmed)?;
    }
    if let Some(done) = record {
        done.finish(&mut found)?;
    }
    Ok(found)
}

/// Fields of one change record, gathered before its kind is known.
struct PartialChange {
    scope: String,
    kind: String,
    fields: SemdifFields,
}

impl PartialChange {
    fn start(text: &str) -> Result<Self, String> {
        let mut record = Self {
            scope: String::new(),
            kind: String::new(),
            fields: SemdifFields::new(),
        };
        record.read(text)?;
        Ok(record)
    }

    fn read(&mut self, text: &str) -> Result<(), String> {
        let (key, raw) = super::quote::written_field(text)?;
        let value = super::quote::unquote(&raw)?;
        match key.as_str() {
            "scope" => self.scope = value,
            "type" => self.kind = value,
            "details" => {}
            other => self.fields.set(other.to_string(), raw),
        }
        Ok(())
    }

    fn finish(self, changes: &mut ChangeList) -> Result<(), String> {
        if self.scope.is_empty() {
            return Err("change is missing a scope".to_string());
        }
        if self.kind.is_empty() {
            return Err("change is missing a type".to_string());
        }
        let parsers: &[(&str, Parser)] = &[
            ("file-renamed", parse_file_renamed),
            ("file-moved", parse_file_moved),
            ("file-deleted", parse_file_deleted),
            ("file-added", parse_file_added),
            ("file-changed", file_changed),
            ("line-added", parse_line_added),
            ("named-block-added", parse_named_block_added),
            ("named-block-removed", parse_named_block_removed),
            ("line-removed", parse_line_removed),
            ("line-modified", parse_line_modified),
            ("identifier-renamed", parse_identifier_renamed),
            ("import-moved", parse_import_moved),
            ("constant-changed", parse_constant_changed),
            ("expression-changed", parse_expression_changed),
            ("word-changed", parse_word_changed),
            ("whitespace-added", parse_whitespace_added),
            ("whitespace-removed", parse_whitespace_removed),
            ("directory-added", parse_directory_added),
            ("directory-deleted", parse_directory_deleted),
        ];
        let scope = Scope::parse(&self.scope)?;
        match parsers.iter().find(|(kind, _)| *kind == self.kind) {
            Some((_, parse)) => parse(changes, scope, self.fields),
            None => Err(format!("unknown change type {}", self.kind)),
        }
    }
}

type Parser = fn(&mut ChangeList, Scope, SemdifFields) -> Result<(), String>;

fn parse_file_renamed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(FileRenamed::from(scope, fields)?);
    Ok(())
}

fn parse_file_moved(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(FileMoved::from(scope, fields)?);
    Ok(())
}

fn parse_file_deleted(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(FileDeleted::from(scope, fields)?);
    Ok(())
}

fn parse_file_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(FileAdded::from(scope, fields)?);
    Ok(())
}

fn parse_line_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(LineAdded::from(scope, fields)?);
    Ok(())
}

fn parse_named_block_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(NamedBlockAdded::from(scope, fields)?);
    Ok(())
}

fn parse_named_block_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(NamedBlockRemoved::from(scope, fields)?);
    Ok(())
}

fn parse_line_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(LineRemoved::from(scope, fields)?);
    Ok(())
}

fn parse_line_modified(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(LineModified::from(scope, fields)?);
    Ok(())
}

fn parse_identifier_renamed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(IdentifierRenamed::from(scope, fields)?);
    Ok(())
}

fn parse_import_moved(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(ImportMoved::from(scope, fields)?);
    Ok(())
}

fn parse_constant_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(ConstantChanged::from(scope, fields)?);
    Ok(())
}

fn parse_expression_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(ExpressionChanged::from(scope, fields)?);
    Ok(())
}

fn parse_word_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(WordChanged::from(scope, fields)?);
    Ok(())
}

fn parse_whitespace_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(WhitespaceAdded::from(scope, fields)?);
    Ok(())
}

fn parse_whitespace_removed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(WhitespaceRemoved::from(scope, fields)?);
    Ok(())
}

fn parse_directory_added(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(DirectoryChange::from_added(scope, fields)?);
    Ok(())
}

fn parse_directory_deleted(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(DirectoryChange::from_deleted(scope, fields)?);
    Ok(())
}

fn file_changed(
    changes: &mut ChangeList,
    scope: Scope,
    fields: SemdifFields,
) -> Result<(), String> {
    changes.add(FileChanged::from(scope, fields)?);
    Ok(())
}
