//! An HTML view of a semdif file.
//!
//! The page is a single file so it can be opened on its own. It shows the
//! header, the summary when the semdif has one, the highlight colors, and
//! the added and removed lines of each file.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::change::{Change, ChangeList};
use crate::filesystem::FileSystem;
use crate::semdif::{self, Header, Preamble, Summary};

/// The markup around the header and summary.
///
/// Names sit beside their values. The page does not load anything else.
/// An added line is a light green and a removed line is a light red. A
/// named block uses a stronger shade of the same color, so a block is
/// distinct from a single line.
const PAGE_START: &str = "\
<!DOCTYPE html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>semdif</title>
  <style>
    body {
      font-family: sans-serif;
      line-height: 1.4;
      margin: 2rem;
    }
    dl {
      display: grid;
      grid-template-columns: max-content auto;
      gap: 0.25rem 1rem;
    }
    dt {
      font-weight: bold;
    }
    dd {
      margin: 0;
    }
    table {
      border-collapse: collapse;
      width: 100%;
    }
    th, td {
      vertical-align: top;
      width: 50%;
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
    }
    .line-added {
      background: #d8f5d0;
    }
    .line-removed {
      background: #f8d0d0;
    }
    .named-block-added {
      background: #7dce78;
    }
    .named-block-removed {
      background: #e89090;
    }
  </style>
</head>
<body>
  <h1>semdif</h1>
";

/// The closing tags of the HTML document.
const PAGE_END: &str = "\
</body>
</html>
";

/// Writes an HTML view of the semdif at `semdif`.
///
/// The page contains the header and, when the file has one, the summary.
/// Each file with an added or removed line follows, old text on the left and
/// new text on the right. A semdif path of `-` is read from standard input.
/// An output path of `-` writes the page to standard output. A problem is
/// reported on stderr.
pub(crate) fn write_view(fs: &dyn FileSystem, semdif: &str, output: &str) -> ExitCode {
    let document = match semdif::read_document(fs, semdif) {
        Ok(document) => document,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    let preamble = match semdif::parse_preamble(&document) {
        Ok(preamble) => preamble,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    let changes = match semdif::parse_changes(&document) {
        Ok(changes) => changes,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    if let Err(message) = write_page(fs, output, &page(&preamble, &changes)) {
        eprintln!("{message}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

/// The HTML page for this preamble and these changes.
fn page(preamble: &Preamble, changes: &ChangeList) -> String {
    let mut page = String::from(PAGE_START);
    write_header(&mut page, &preamble.header);
    if let Some(summary) = &preamble.summary {
        write_summary(&mut page, summary);
    }
    write_highlights(&mut page);
    write_files(&mut page, changes);
    page.push_str(PAGE_END);
    page
}

/// The header section.
fn write_header(page: &mut String, header: &Header) {
    write_section(
        page,
        "Header",
        &[
            ("semdiff", header.semdiff.as_str()),
            ("timestamp", header.timestamp.as_str()),
            ("hash", header.hash.as_str()),
            ("text-encoding", header.text_encoding.as_str()),
            ("binary-encoding", header.binary_encoding.as_str()),
        ],
    );
}

/// The summary section.
fn write_summary(page: &mut String, summary: &Summary) {
    let changes = summary.changes.to_string();
    let files = summary.files.to_string();
    let lines_added = summary.lines_added.to_string();
    let lines_removed = summary.lines_removed.to_string();
    write_section(
        page,
        "Summary",
        &[
            ("changes", changes.as_str()),
            ("files", files.as_str()),
            ("lines-added", lines_added.as_str()),
            ("lines-removed", lines_removed.as_str()),
        ],
    );
}

/// The key to the highlight colors.
///
/// The page states what each shade means. That key stays with the view.
fn write_highlights(page: &mut String) {
    page.push_str("  <section>\n    <h2>Highlights</h2>\n    <dl>\n");
    write_highlight(page, "line added", Some("line-added"), "light green");
    write_highlight(page, "line removed", Some("line-removed"), "light red");
    write_highlight(
        page,
        "named block added",
        Some("named-block-added"),
        "stronger green",
    );
    write_highlight(
        page,
        "named block removed",
        Some("named-block-removed"),
        "stronger red",
    );
    write_highlight(page, "blank cell", None, "plain");
    page.push_str("    </dl>\n  </section>\n");
}

/// One highlight and the shade that marks it.
///
/// A blank cell has no class, so its row in the key stays plain.
fn write_highlight(page: &mut String, name: &str, class: Option<&str>, shade: &str) {
    page.push_str("      <dt>");
    page.push_str(&escape(name));
    page.push_str("</dt>\n      <dd");
    if let Some(class) = class {
        page.push_str(" class=\"");
        page.push_str(class);
        page.push('"');
    }
    page.push('>');
    page.push_str(&escape(shade));
    page.push_str("</dd>\n");
}

/// One titled group of names and values.
fn write_section(page: &mut String, title: &str, fields: &[(&str, &str)]) {
    page.push_str("  <section>\n    <h2>");
    page.push_str(&escape(title));
    page.push_str("</h2>\n    <dl>\n");
    write_fields(page, fields);
    page.push_str("    </dl>\n  </section>\n");
}

/// Every field in a section.
fn write_fields(page: &mut String, fields: &[(&str, &str)]) {
    for (name, value) in fields {
        write_field(page, name, value);
    }
}

/// The added and removed lines of each file, in the order the semdif records them.
///
/// A file with no such line is left out. The old column holds a removal. The
/// new column holds an addition. A named block uses the same columns, and its
/// recorded text stays in one cell.
fn write_files(page: &mut String, changes: &ChangeList) {
    for (file, rows) in rows_by_file(changes) {
        write_file(page, file, &rows);
    }
}

/// One file's added and removed lines.
fn write_file(page: &mut String, file: &str, rows: &[LineRow<'_>]) {
    page.push_str("  <section>\n    <h2>");
    page.push_str(&escape(file));
    page.push_str(
        "</h2>\n    <table>\n      <thead>\n        <tr>\n          <th>old</th>\n          <th>new</th>\n        </tr>\n      </thead>\n      <tbody>\n",
    );
    write_rows(page, rows);
    page.push_str("      </tbody>\n    </table>\n  </section>\n");
}

/// Every row of one file.
fn write_rows(page: &mut String, rows: &[LineRow<'_>]) {
    for row in rows {
        write_row(page, row);
    }
}

/// One added or removed run.
fn write_row(page: &mut String, row: &LineRow<'_>) {
    let filled = Some(FilledCell {
        class: row.class,
        text: row.text,
    });
    let (old, new) = match row.column {
        Column::Old => (filled, None),
        Column::New => (None, filled),
    };
    page.push_str("        <tr>\n          ");
    write_cell(page, old);
    page.push_str("\n          ");
    write_cell(page, new);
    page.push_str("\n        </tr>\n");
}

/// One column of a row.
///
/// An empty column is the side the record does not carry. A non-breaking
/// space keeps that cell from collapsing, so the row keeps its height. The
/// cell that holds the text takes the record's color. The blank cell stays
/// plain.
fn write_cell(page: &mut String, cell: Option<FilledCell<'_>>) {
    match cell {
        None => page.push_str("<td>&nbsp;</td>"),
        Some(cell) => {
            page.push_str("<td class=\"");
            page.push_str(cell.class);
            page.push_str("\"><pre>");
            page.push_str(&escape(cell.text));
            page.push_str("</pre></td>");
        }
    }
}

/// The recorded text and the color class of one filled cell.
struct FilledCell<'a> {
    class: &'a str,
    text: &'a str,
}

/// The files that have an added or removed line, in the order they first appear.
fn rows_by_file<'a>(changes: &'a ChangeList) -> Vec<(&'a str, Vec<LineRow<'a>>)> {
    let mut files: Vec<(&str, Vec<LineRow<'_>>)> = Vec::new();
    for change in changes {
        let Some((file, row)) = added_or_removed(change) else {
            continue;
        };
        if let Some((_, rows)) = files.iter_mut().find(|(path, _)| *path == file) {
            rows.push(row);
        } else {
            files.push((file, vec![row]));
        }
    }
    files
}

/// An added or removed line, including a named block.
///
/// The file is the path the record names. A method's scope still names that
/// file, so the method stays in the file's section.
fn added_or_removed(change: &dyn Change) -> Option<(&str, LineRow<'_>)> {
    let (column, class) = match change.kind() {
        "line-added" => (Column::New, "line-added"),
        "named-block-added" => (Column::New, "named-block-added"),
        "line-removed" => (Column::Old, "line-removed"),
        "named-block-removed" => (Column::Old, "named-block-removed"),
        _ => return None,
    };
    let text = change.line_edit()?.text()?;
    let file = change.changed_file()?;
    Some((
        file,
        LineRow {
            column,
            class,
            text,
        },
    ))
}

/// Which column holds the recorded text.
enum Column {
    Old,
    New,
}

/// The text of one added or removed run, the column it belongs in, and the
/// color of that cell.
struct LineRow<'a> {
    column: Column,
    class: &'static str,
    text: &'a str,
}

/// One name and its value.
fn write_field(page: &mut String, name: &str, value: &str) {
    page.push_str("      <dt>");
    page.push_str(&escape(name));
    page.push_str("</dt>\n      <dd>");
    page.push_str(&escape(value));
    page.push_str("</dd>\n");
}

/// Text safe to place in an HTML document.
///
/// A semdif value is file data, so a character that would change the markup
/// is written as a character reference.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Writes the page to a file, or to standard output when `output` is `-`.
fn write_page(fs: &dyn FileSystem, output: &str, page: &str) -> Result<(), String> {
    if output == crate::args::STANDARD_STREAM {
        let mut stdout = std::io::stdout();
        stdout
            .write_all(page.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(|error| format!("cannot write {output}: {error}"))?;
        return Ok(());
    }
    fs.write(Path::new(output), page.as_bytes())
        .map_err(|error| format!("cannot write {output}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::page;
    use crate::change::ChangeList;
    use crate::semdif::{Header, Preamble};

    #[test]
    fn a_value_that_would_change_the_markup_is_escaped() {
        let text = page(
            &Preamble {
                header: Header {
                    semdiff: "a<b&c\">".to_string(),
                    timestamp: "2020-01-01T00:00:00Z".to_string(),
                    hash: "sha256".to_string(),
                    text_encoding: "utf-8".to_string(),
                    binary_encoding: "base64".to_string(),
                },
                summary: None,
            },
            &ChangeList::new(),
        );
        assert!(text.contains("<dd>a&lt;b&amp;c&quot;&gt;</dd>"), "{text}");
        assert!(!text.contains("<dd>a<b"), "{text}");
    }
}
