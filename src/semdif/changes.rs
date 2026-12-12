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
        let scope = Scope::parse(&self.scope)?;
        match self.kind.as_str() {
            "file-renamed" => changes.add(FileRenamed::from(scope, self.fields)?),
            "file-moved" => changes.add(FileMoved::from(scope, self.fields)?),
            "file-deleted" => changes.add(FileDeleted::from(scope, self.fields)?),
            "file-added" => changes.add(FileAdded::from(scope, self.fields)?),
            "file-changed" => changes.add(FileChanged::from(scope, self.fields)?),
            "line-added" => changes.add(LineAdded::from(scope, self.fields)?),
            "named-block-added" => changes.add(NamedBlockAdded::from(scope, self.fields)?),
            "named-block-removed" => changes.add(NamedBlockRemoved::from(scope, self.fields)?),
            "line-removed" => changes.add(LineRemoved::from(scope, self.fields)?),
            "line-modified" => changes.add(LineModified::from(scope, self.fields)?),
            "identifier-renamed" => changes.add(IdentifierRenamed::from(scope, self.fields)?),
            "import-moved" => changes.add(ImportMoved::from(scope, self.fields)?),
            "constant-changed" => changes.add(ConstantChanged::from(scope, self.fields)?),
            "expression-changed" => changes.add(ExpressionChanged::from(scope, self.fields)?),
            "word-changed" => changes.add(WordChanged::from(scope, self.fields)?),
            "whitespace-added" => changes.add(WhitespaceAdded::from(scope, self.fields)?),
            "whitespace-removed" => changes.add(WhitespaceRemoved::from(scope, self.fields)?),
            "directory-added" => changes.add(DirectoryChange::from_added(scope, self.fields)?),
            "directory-deleted" => changes.add(DirectoryChange::from_deleted(scope, self.fields)?),
            _ => return Err(format!("unknown change type {}", self.kind)),
        }
        Ok(())
    }
}
