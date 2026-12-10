//! The help text and the usage line for bad arguments.
//!
//! The full help begins with [`USAGE`], so the two messages stay the same text.
//! The rest of the help is chosen from [`details_by_language`] by language code.
//! English (`en`) is the default. Another language is another entry in that map.

use std::collections::BTreeMap;

/// The short message printed when the arguments are wrong.
pub(crate) const USAGE: &str = "\
Compare two sources and write a semdif. apply replays a semdif onto a directory.
A semdif is a list of differences, with semantic context where available.

Usage: semdiff [diff] [--ignore=<file>] [--newclassifier] <left> <right> <output>
       semdiff apply [--ignore=<file>] [--ignore-hash] <semdif> <directory>
       semdiff html [<old>] <semdif> <output>
       semdiff help
       semdiff version

An output path of - writes the semdif to standard output, and the listing to standard error.
A semdif path of - reads the semdif from standard input.
With html, an output path of - writes the HTML file to standard output.
An optional <old> before the semdif is the old source directory.
help writes a full description to standard output.
version writes the tool version to standard output.
";

/// The language code used when none is selected.
///
/// English is the only language so far.
const DEFAULT_LANGUAGE: &str = "en";

/// The rest of the English help, after [`USAGE`].
///
/// It describes each argument, what a comparison records, what apply checks,
/// and the limitations that stay. It does not describe the HTML page. The
/// page carries that, including the highlight colors and what each row shows.
const DETAILS_EN: &str = "\
Arguments

  help
      Prints this message on standard output and exits. It is the first
      argument. The other arguments are left unused.

  version
      Prints the tool version on standard output and exits. It is the first
      argument. The other arguments are left unused.

  diff
      Compares two sources and writes a semdif. It is the first argument.
      Leaving it out selects the same command.

  <left>, <right>
      The two sources of a comparison. Both are files, or both are directories.
      A missing path is reported as \"not a file or directory\". A file paired
      with a directory is reported as \"sources must both be files or both be
      directories\".

  <output>
      Where the semdif is written. A path of - writes the semdif to standard
      output and writes the listing to standard error. Any other path is a
      file, and the listing goes to standard output. The listing is the tool
      version, the line \"Comparing <left> and <right>\", and each path present
      in both sources.

      With html, this is the HTML file. A path of - writes the page to
      standard output. Any other path is a file.

  apply
      Replays a semdif onto a directory. It is the first argument.

  <old>
      The old source directory for html. Paths in the semdif are read
      relative to it. A moved file is read at its previous path. It must
      be a directory. A file is reported as \"not a directory\".

  <semdif>
      The semdif to apply, or the semdif html shows. A path of - reads it
      from standard input, and that path need not exist. Any other path must
      name a file. A missing file is reported as \"not a file\".

  <directory>
      The directory apply edits. It must be a directory. A file is reported
      as \"not a directory\". A rename moves a file inside this directory.

  --ignore=<file>
      Paths the walk leaves out, one relative path per line. The flag uses an
      equals sign. It may appear anywhere after diff or apply, and anywhere
      among the arguments when diff is left out. One file is accepted.
      An empty name, a second file, or the form without an equals sign is a
      usage error. A missing file is reported as \"not a file\".

      Each line is trimmed. A blank line is skipped. A backslash is read as a
      slash. An entry covers that path and every path under it. An entry of
      target leaves src/target and targeting in the walk. There is no default
      list. The same file is used for a comparison and for apply. The walk
      is what a comparison collects, and what a directory-scoped apply
      collects. A change that names a path is still applied.

  --ignore-hash
      Applies a file-added, file-deleted, file-renamed, or file-moved change
      when its recorded SHA-256 does not match. The flag is valid only with
      apply, and it may appear anywhere after that command. A second copy is
      a usage error. A file-changed record still checks its old and new hashes.
      A missing hash is still rejected, as \"file-deleted is missing hash\"
      and the same form for the other kinds. A hash that is not 64 hexadecimal
      digits is rejected as \"file-deleted has invalid hash\".

  --newclassifier
      Classifies each paired line from its changed spans. Without the flag,
      a paired line keeps the existing classification. Added and removed
      lines are recorded the same way either way. The flag is valid only
      for a comparison. It may appear anywhere among those arguments. A
      second copy is a usage error.

  html
      Writes one self-contained HTML file that shows a semdif. It is the
      first argument. apply, --ignore, --ignore-hash, and --newclassifier
      are not used with html.
      A semdif that has no header is reported as \"semdif is missing a header\".

      Any other argument that starts with - is a usage error. A lone - is a
      path, the standard stream.

Exit status

  0  The command finished, or help or version was printed.
  1  A path is missing, the sources differ in kind, or a read, write, or apply
     check failed.
  2  The arguments are wrong. The short usage is written to standard error.

Summary

  A comparison that found changes writes a summary between the header and
  the changes. An unchanged comparison stays a header only. Apply ignores
  the summary.

  changes
      How many records the changes section holds.

  files
      How many distinct files those records name. A rename or a move is one
      file, the file at its new path. A directory is not a file.

  lines-added
      How many lines the records add, summed across every file. The count is
      the lines value already stored on a line addition or a named-block
      addition.

  lines-removed
      How many lines the records remove, summed across every file. The count
      is the lines value already stored on a line removal or a named-block
      removal.

Supported change types

  - Directory added
    A new directory (folder) was added to the source tree

  - Directory deleted
    A directory (folder) was removed from the source tree

  - File added
    A new file was added to the source tree

  - File deleted
    A file was removed from the source tree

  - File renamed
    A file was renamed, but the content did not change

  - File moved
    A file was moved, with changes made during the move

  - File changed
    A file was changed; used if a the details of the change could not be identified

  - Line added
    A new line was added to an existing file

  - LineRemoved
    A line was removed from an existing file

  - LineModified
    An existing line was modified; used if a semantic change could not be identified

  - NamedBlockAdded
    A named block of code (function, procedure, etc) was added

  - NamedBlockRemoved
    A named block of code was removed

  - IdentifierRenamed
    An identifier was renamed; the scope of this change can be multiple files

  - ConstantChanged
    The value of a constant was changed

  - ExpressionChanged
    An expression on one line changed

  - WordChanged
    A word on one line changed, where that word cannot be an identifier.
    A word with the same old text and new text is included when identifier
    renames of that name are merged.

  - ImportMoved
    An import of code from somewhere else changed

  - WhitespaceAdded
    Spaces or tabs were inserted on a line, and that was the only change

  - WhitespaceRemoved
    Spaces or tabs were deleted on a line, and that was the only change

Hash checks

  Where applicable, change records include sha-256 hashes of the old and new
  versions of the file. When applying a semdif against a source tree, the old
  hashes are checked before the change, and the new hashes checked after.

  This helps to avoid scenarios where a semdif is applied to the wrong base,
  or where the semdidf apply does not correctly reproduce the target state.

Dialects

  Dialects are used to configure the specifics of semantic change detection
  based on a files extension. 

  The following dialects are currently supported:-

  - Rust (.rs)
  - Python (.py)
  - JavaScript (.js)
  - ANSI C (.c, .h)
  - Java (.java)
  - Go (.go)

  The language documentation describes how a dialect reads comments, blocks,
  and names. A file with another extension has no dialect. These files are
  treated as plain text, not ignored.

Limitations

  Comparison follows symlinks and reads file bytes. Mode bits, a symlink as a
  link, a dangling symlink, and a special file such as a fifo stay
  unrecorded. Apply writes a regular file.

  A renamed file whose name changed and whose bytes also changed is
  file-deleted plus file-added. The addition carries the new bytes.

  A rename is recorded when exactly one unpaired file on each side shares a
  hash. When two or more unpaired files share a hash, the left-hand paths are
  file-deleted and the right-hand paths are file-added.

  A directory of unchanged files that moves is one file-renamed per file.
  Apply creates the new directory while moving those files, then deletes the
  old directory once it is empty. An empty directory that moves is
  directory-deleted plus directory-added.

  A directory replaced by a file whose bytes match one file inside it is
  recorded as a rename onto the directory path, then a removal of the
  directory. Apply stops with \"Directory not empty (os error 39)\" and leaves
  the tree unchanged.

  The ignore file is one list of paths. It has no globs and no comment syntax.

  A brace written inside a string counts as a block boundary. An identifier
  rename reads comments and strings as ordinary text, so a one-name edit
  there is still a rename.

  A Rust attribute on the lines directly above a named block is part of that
  block when the block is added or removed. The attribute opens with #[ and
  closes with ] on the same line. #![ is an inner attribute and stays a line
  edit. A Python or JavaScript decorator, and a Java annotation, is the same
  kind of line: it opens with @ and runs to the end of the line. A blank line, a comment, or a
  continued attribute or decorator between that line and the block leaves
  the annotation a line edit. An attribute or decorator on the header line,
  pub(in path), or impl<T> leaves the run a line edit. A JavaScript generator
  written function* leaves the run a line edit. Go and ANSI C list no annotation
  form.

  Bytes that are not UTF-8 stay one whole-file replacement. The record stores
  them as base64 and names that encoding.

";

/// The detailed help for each language code.
///
/// English is the only entry. Another language is another code and another text.
fn details_by_language() -> BTreeMap<&'static str, &'static str> {
    let mut texts = BTreeMap::new();
    texts.insert("en", DETAILS_EN);
    texts
}

/// The detailed help for `language`.
///
/// An unknown code uses [`DEFAULT_LANGUAGE`].
fn details_for(language: &str) -> &'static str {
    let texts = details_by_language();
    texts
        .get(language)
        .or_else(|| texts.get(DEFAULT_LANGUAGE))
        .copied()
        .expect("English help is present")
}

/// The full help, beginning with [`USAGE`].
///
/// The description after the usage is the [`DEFAULT_LANGUAGE`] entry.
pub(crate) fn help_text() -> String {
    let details = details_for(DEFAULT_LANGUAGE);
    let mut text = String::with_capacity(USAGE.len() + details.len());
    text.push_str(USAGE);
    text.push_str(details);
    text
}

/// Writes [`help_text`] to standard output.
pub(crate) fn print_help() {
    print!("{}", help_text());
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

#[cfg(test)]
mod tests {
    use super::{details_by_language, details_for, help_text, DEFAULT_LANGUAGE, DETAILS_EN, USAGE};

    #[test]
    fn help_starts_with_the_usage_text() {
        let help = help_text();
        assert!(help.starts_with(USAGE));
        assert!(help.contains(DETAILS_EN));
        assert!(help.ends_with('\n'));
    }

    #[test]
    fn english_is_the_default_language() {
        let texts = details_by_language();
        assert_eq!(texts.get(DEFAULT_LANGUAGE), Some(&DETAILS_EN));
        assert_eq!(details_for("en"), DETAILS_EN);
        assert_eq!(details_for("missing"), DETAILS_EN);
    }
}
