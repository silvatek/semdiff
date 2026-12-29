//! An HTML view of a semdif file.
//!
//! The page is a single file so it can be opened on its own. It shows the
//! header, the summary when the semdif has one, the highlight colors, and
//! the added, removed, modified, and replaced text of each file. The files
//! are ordered by their full relative path. Under each file's heading, a
//! link jumps to the file before it and a link jumps to the file after it.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::apply::LinePlan;
use crate::change::{Change, ChangeLevel, ChangeList, ContentChangeContext};
use crate::dialect::dialect_for_path;
use crate::filesystem::{path_inside, FileSystem};
use crate::semdif::{self, Header, Preamble, Summary};

/// The markup around the header and summary.
///
/// Names sit beside their values. The page does not load anything else.
/// An added, removed, or modified line is purple when it is neither a
/// comment nor whitespace, so a line still recorded generically stands out.
/// A comment or a whitespace line stays light green when added, light red
/// when removed, and light blue when modified. A named block uses that same
/// light green or light red. Added whitespace is light green and removed
/// whitespace is light red. Any other replaced span is a light blue. The
/// span marks only the changed piece, so the surrounding line stays readable.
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
    .overview {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      column-gap: 2rem;
      align-items: start;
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
    dl.summary dd {
      text-align: right;
    }
    dl.summary .total {
      border-top: 1px solid #ccc;
      padding-top: 0.25rem;
    }
    dl.legend {
      grid-template-columns: max-content;
      width: max-content;
      gap: 0;
    }
    dl.legend dd {
      padding: 0.25rem 0.5rem;
      border: 1px solid #ccc;
    }
    dl.legend dd + dd {
      margin-top: -1px;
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
    .line-number {
      width: 1%;
      color: #666;
      white-space: nowrap;
    }
    .line-number pre {
      text-align: right;
    }
    pre {
      margin: 0;
      white-space: pre-wrap;
    }
    .line-added,
    .line-removed,
    .line-modified {
      background: #e4d0f8;
    }
    .line-added.comment,
    .line-added.whitespace {
      background: #d8f5d0;
    }
    .line-removed.comment,
    .line-removed.whitespace {
      background: #f8d0d0;
    }
    .line-modified.comment,
    .line-modified.whitespace {
      background: #d0e4f8;
    }
    .named-block-added,
    .whitespace-added {
      background: #d8f5d0;
    }
    .named-block-removed,
    .whitespace-removed {
      background: #f8d0d0;
    }
    .span-changed {
      background: #d0e4f8;
    }
    .line-skipped {
      color: #666;
      background: #f3f3f3;
      text-align: center;
    }
    .line-skipped pre {
      text-align: center;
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
/// Each file with an added, removed, or replaced line follows, original text on
/// the left and updated text on the right. `original` is the original source directory.
/// When it is set, a replaced span includes the rest of that original line, and
/// only the changed piece is marked. A problem is reported on stderr.
pub(crate) fn write_view(
    fs: &dyn FileSystem,
    original: Option<&str>,
    semdif: &str,
    output: &str,
) -> ExitCode {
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
    let page = match page(
        &preamble,
        &changes,
        original.map(|root| (fs, Path::new(root))),
    ) {
        Ok(page) => page,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(1);
        }
    };
    if let Err(message) = write_page(fs, output, &page) {
        eprintln!("{message}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

/// The HTML page for this preamble and these changes.
///
/// The header, the summary, and the legend share one row, each a third of
/// the page. Without a summary, the legend sits beside the header. `original` is
/// the filesystem and the original source directory. Lines of a replaced span are
/// read from it.
fn page(
    preamble: &Preamble,
    changes: &ChangeList,
    original: Option<(&dyn FileSystem, &Path)>,
) -> Result<String, String> {
    let mut page = String::from(PAGE_START);
    page.push_str("  <div class=\"overview\">\n");
    write_header(&mut page, &preamble.header);
    if let Some(summary) = &preamble.summary {
        write_summary(&mut page, summary, changes);
    }
    write_legend(&mut page);
    page.push_str("  </div>\n");
    let mut tree = original.map(|(fs, root)| OriginalTree {
        fs,
        root,
        changes,
        files: BTreeMap::new(),
    });
    write_files(&mut page, changes, tree.as_mut())?;
    page.push_str(PAGE_END);
    Ok(page)
}

/// The header section.
fn write_header(page: &mut String, header: &Header) {
    let timestamp = header_time(&header.timestamp);
    write_section(
        page,
        "Header",
        &[
            ("semdiff", header.semdiff.as_str()),
            ("timestamp", timestamp.as_str()),
            ("hash", header.hash.as_str()),
            ("text-encoding", header.text_encoding.as_str()),
            ("binary-encoding", header.binary_encoding.as_str()),
        ],
    );
}

/// The recorded header time, shown as a date and a UTC clock.
///
/// `2020-01-01T00:00:00Z` becomes `2020-01-01, 00:00:00 UTC`. A value that is
/// not that form is shown as recorded, so the page still names what the
/// semdif stored.
fn header_time(recorded: &str) -> String {
    let Some((date, rest)) = recorded.split_once('T') else {
        return recorded.to_string();
    };
    let Some(clock) = rest.strip_suffix('Z') else {
        return recorded.to_string();
    };
    if date.len() != 10 || clock.len() != 8 {
        return recorded.to_string();
    }
    format!("{date}, {clock} UTC")
}

/// The summary section.
///
/// Each change type the semdif holds is listed with how many records of
/// that type there are. A type with none is left out, and the names stay
/// alphabetical. The total number of change records is the last row.
fn write_summary(page: &mut String, summary: &Summary, changes: &ChangeList) {
    page.push_str("  <section>\n    <h2>Summary</h2>\n    <dl class=\"summary\">\n");
    for (kind, count) in change_counts(changes) {
        write_field(page, kind, &count.to_string());
    }
    write_total(page, summary.changes);
    page.push_str("    </dl>\n  </section>\n");
}

/// The last summary row, how many change records the semdif holds.
fn write_total(page: &mut String, changes: usize) {
    let changes = changes.to_string();
    page.push_str("      <dt class=\"total\">Total changes</dt>\n      <dd class=\"total\">");
    page.push_str(&escape(&changes));
    page.push_str("</dd>\n");
}

/// How many records of each type the semdif holds.
///
/// The names are the semdif type of each record. A type that does not appear
/// is absent, and the names are alphabetical.
fn change_counts(changes: &ChangeList) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for change in changes {
        *counts.entry(change.kind()).or_insert(0) += 1;
    }
    counts
}

/// The key to the colors on the page.
///
/// Each entry is the meaning, drawn the way that change is drawn. A whole
/// line paints the entry. A span paints only the words, so the entry stays
/// white. The entries share the table's border, sit against one another, and
/// are only as wide as the longest meaning.
fn write_legend(page: &mut String) {
    page.push_str("  <section>\n    <h2>Legend</h2>\n    <dl class=\"legend\">\n");
    write_legend_line(page, "line added, removed or modified", "line-added");
    write_legend_line(
        page,
        "comment or whitespace line added",
        "line-added comment",
    );
    write_legend_line(
        page,
        "comment or whitespace line removed",
        "line-removed comment",
    );
    write_legend_line(
        page,
        "comment or whitespace line modified",
        "line-modified comment",
    );
    write_legend_line(page, "named block added", "named-block-added");
    write_legend_line(page, "named block removed", "named-block-removed");
    write_legend_span(
        page,
        "identifier, import, constant, or expression changed",
        "span-changed",
    );
    write_legend_span(page, "whitespace added", "whitespace-added");
    write_legend_span(page, "whitespace removed", "whitespace-removed");
    write_legend_line(page, "skipped lines", "line-skipped");
    page.push_str("    </dl>\n  </section>\n");
}

/// One legend entry painted across the whole line.
fn write_legend_line(page: &mut String, meaning: &str, class: &str) {
    page.push_str("      <dd class=\"");
    page.push_str(class);
    page.push_str("\">");
    page.push_str(&escape(meaning));
    page.push_str("</dd>\n");
}

/// One legend entry whose highlight covers only the words.
///
/// The entry itself stays white, as a span does inside a source line.
/// `class` is the color of that span.
fn write_legend_span(page: &mut String, meaning: &str, class: &str) {
    page.push_str("      <dd><span class=\"");
    page.push_str(class);
    page.push_str("\">");
    page.push_str(&escape(meaning));
    page.push_str("</span></dd>\n");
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

/// The added, removed, and replaced text of each file.
///
/// Files are ordered by their full relative path. A line under each heading
/// jumps to the previous file and the next one. Rows within a file are
/// ordered by line, so the right column reads downward. When the original source
/// is set, unchanged lines fill the gaps. A run of fewer than five is shown
/// whole. A longer run shows its first two lines and its last two, with a
/// note of how many unchanged lines were skipped.
///
/// A file with none of these is left out. The original column holds a removal or
/// the original piece of a span. The updated column holds an addition or the updated piece.
/// A named block uses the same columns, and its recorded text stays in one
/// cell. A modified line puts the updated text on the right. When the original source
/// is set, the left cell is the original line; otherwise that cell stays blank.
/// A directory-scoped identifier rename is shown in each file under that
/// directory when the original source is set, and as the two names under the
/// directory when it is not. When `original` is set, a replaced span is drawn
/// inside the original line, and only the changed piece is marked. A narrow
/// column before each text column numbers the lines on that side.
fn write_files(
    page: &mut String,
    changes: &ChangeList,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<(), String> {
    let files = rows_by_file(changes, original)?;
    for (index, (file, rows)) in files.iter().enumerate() {
        write_file(page, file, rows, index, files.len());
    }
    Ok(())
}

/// One file's added and removed lines.
///
/// `index` is this file's place among the `count` files, in path order.
/// The section is the target of a neighbor link. The line under the
/// heading jumps to the file before this one and the file after it.
fn write_file(page: &mut String, file: &str, rows: &[Row<'_>], index: usize, count: usize) {
    page.push_str("  <section id=\"");
    page.push_str(&file_id(index));
    page.push_str("\">\n    <h2>");
    page.push_str(&escape(file));
    page.push_str("</h2>\n");
    write_file_links(page, index, count);
    page.push_str(
        "    <table>\n      <thead>\n        <tr>\n          <th class=\"line-number\">&nbsp;</th>\n          <th>original</th>\n          <th class=\"line-number\">&nbsp;</th>\n          <th>updated</th>\n        </tr>\n      </thead>\n      <tbody>\n",
    );
    write_rows(page, rows);
    page.push_str("      </tbody>\n    </table>\n  </section>\n");
}

/// The line under a file heading that jumps to the neighboring files.
///
/// The first file has no previous link, and the last file has no next link.
/// A single file has neither, so the line is left out.
fn write_file_links(page: &mut String, index: usize, count: usize) {
    let previous = index.checked_sub(1);
    let next = (index + 1 < count).then_some(index + 1);
    if previous.is_none() && next.is_none() {
        return;
    }
    page.push_str("    <p>");
    write_file_link(page, previous, "[previous]");
    if previous.is_some() && next.is_some() {
        page.push(' ');
    }
    write_file_link(page, next, "[next]");
    page.push_str("</p>\n");
}

/// One jump to a neighboring file, when that file exists.
fn write_file_link(page: &mut String, index: Option<usize>, label: &str) {
    let Some(index) = index else {
        return;
    };
    page.push_str("<a href=\"#");
    page.push_str(&file_id(index));
    page.push_str("\">");
    page.push_str(label);
    page.push_str("</a>");
}

/// The fragment name of the file at `index`.
///
/// Neighbor links use it, so each file can be reached from the one beside it.
fn file_id(index: usize) -> String {
    format!("file-{index}")
}

/// Every row of one file.
fn write_rows(page: &mut String, rows: &[Row<'_>]) {
    for row in rows {
        match row {
            Row::Line(row) => write_row(page, row),
            Row::Skipped(count) => write_skipped(page, *count),
        }
    }
}

/// The note between the ends of a long unchanged run.
fn write_skipped(page: &mut String, count: usize) {
    let note = if count == 1 {
        "1 unchanged line skipped".to_string()
    } else {
        format!("{count} unchanged lines skipped")
    };
    page.push_str("        <tr>\n          <td class=\"line-skipped\" colspan=\"4\"><pre>");
    page.push_str(&escape(&note));
    page.push_str("</pre></td>\n        </tr>\n");
}

/// One added, removed, or replaced run.
fn write_row(page: &mut String, row: &LineRow<'_>) {
    page.push_str("        <tr>\n          ");
    write_number(page, row.original.as_ref(), row.original_line);
    page.push_str("\n          ");
    write_side(page, row.original.as_ref(), row.class, &row.title);
    page.push_str("\n          ");
    write_number(page, row.updated.as_ref(), row.updated_line);
    page.push_str("\n          ");
    write_side(page, row.updated.as_ref(), row.class, &row.title);
    page.push_str("\n        </tr>\n");
}

/// The line numbers beside one side.
///
/// A run of lines numbers each line from `start`. A blank side, and a side
/// whose record has no line number, keeps an empty cell so the row holds
/// its height.
fn write_number(page: &mut String, side: Option<&Side<'_>>, start: Option<usize>) {
    let lines = side_lines(side);
    let Some(start) = start.filter(|line| *line > 0 && lines > 0) else {
        page.push_str("<td class=\"line-number\">&nbsp;</td>");
        return;
    };
    page.push_str("<td class=\"line-number\"><pre>");
    for offset in 0..lines {
        if offset > 0 {
            page.push('\n');
        }
        page.push_str(&start.saturating_add(offset).to_string());
    }
    page.push_str("</pre></td>");
}

/// How many lines this side shows.
fn side_lines(side: Option<&Side<'_>>) -> usize {
    match side {
        None => 0,
        Some(Side::Whole(text)) => text.split('\n').count(),
        Some(Side::Parts(parts)) => {
            1 + parts.iter().filter(|part| part.text.contains('\n')).count()
        }
    }
}

/// One column of a row.
///
/// An empty column is the side the record does not carry. A non-breaking
/// space keeps that cell from collapsing, so the row keeps its height. A
/// whole cell takes the record's color. A line read from the original source
/// marks only the changed piece. The blank cell stays plain.
fn write_side(page: &mut String, side: Option<&Side<'_>>, class: &str, title: &str) {
    match side {
        None => page.push_str("<td>&nbsp;</td>"),
        Some(Side::Whole(text)) => {
            page.push_str("<td class=\"");
            page.push_str(class);
            page.push('"');
            write_title(page, title);
            page.push_str("><pre>");
            page.push_str(&escape(text));
            page.push_str("</pre></td>");
        }
        Some(Side::Parts(parts)) => {
            page.push_str("<td><pre>");
            for part in parts {
                if part.marked {
                    page.push_str("<span class=\"");
                    page.push_str(class);
                    page.push('"');
                    write_title(page, title);
                    page.push('>');
                    page.push_str(&escape(&part.text));
                    page.push_str("</span>");
                } else if !part.text.is_empty() {
                    page.push_str(&escape(&part.text));
                }
            }
            page.push_str("</pre></td>");
        }
    }
}

/// The hover text on a highlighted piece.
///
/// A newline in `title` is written as a character reference, so the browser
/// shows each line of the summary on its own line.
fn write_title(page: &mut String, title: &str) {
    if title.is_empty() {
        return;
    }
    page.push_str(" title=\"");
    for (index, line) in title.split('\n').enumerate() {
        if index > 0 {
            page.push_str("&#10;");
        }
        page.push_str(&escape(line));
    }
    page.push('"');
}

/// A short account of one change record.
///
/// The type and the scope come first. A comment or a whitespace edit says so.
/// A named block then gives its type and its name. The changed text is left
/// out, because the pointer is already on it.
fn change_summary(change: &dyn Change) -> String {
    let mut summary = String::new();
    summary.push_str(change.kind());
    summary.push('\n');
    summary.push_str("scope: ");
    summary.push_str(change.scope().as_str());
    if let Some(edit) = change.line_edit() {
        if edit.is_comment() {
            summary.push_str("\nis comment");
        }
        if edit.is_whitespace() {
            summary.push_str("\nis whitespace");
        }
    }
    if let Some(block) = change.named_block() {
        summary.push_str("\ntype: ");
        summary.push_str(block.category);
        summary.push_str("\nname: ");
        summary.push_str(block.name);
    }
    if let Some(note) = change.summary_note() {
        summary.push('\n');
        summary.push_str(&note);
    }
    summary
}

/// The files that have an added or removed line, ordered by their full relative path.
fn rows_by_file<'a>(
    changes: &'a ChangeList,
    mut original: Option<&mut OriginalTree<'_>>,
) -> Result<Vec<(String, Vec<Row<'a>>)>, String> {
    let mut files: Vec<(String, Vec<LineRow<'a>>)> = Vec::new();
    for change in changes {
        for (file, row) in rows_of(change, original.as_deref_mut())? {
            if let Some((_, rows)) = files.iter_mut().find(|(path, _)| *path == file) {
                rows.push(row);
            } else {
                files.push((file, vec![row]));
            }
        }
    }
    for (_, rows) in &mut files {
        order_rows(rows);
    }
    let mut shown = Vec::new();
    for (file, rows) in files {
        let rows = match original.as_deref_mut() {
            Some(tree) => with_unchanged(&file, rows, tree, changes)?,
            None => rows.into_iter().map(Row::Line).collect(),
        };
        shown.push((file, rows));
    }
    shown.sort_by(|(left, _), (right, _)| left.cmp(right));
    Ok(shown)
}

/// The changed rows of one file, with unchanged lines from the original source.
///
/// A section that names no lines, such as a directory rename without the original
/// source, stays as it is. The line plan is the same one apply uses, so a
/// line that an edit rewrites is not shown again as unchanged.
fn with_unchanged<'a>(
    file: &str,
    rows: Vec<LineRow<'a>>,
    original: &mut OriginalTree<'_>,
    changes: &ChangeList,
) -> Result<Vec<Row<'a>>, String> {
    if rows
        .iter()
        .all(|row| row.original_line.is_none() && row.updated_line.is_none())
    {
        return Ok(rows.into_iter().map(Row::Line).collect());
    }
    let lines = original.text_lines(file)?;
    let plan = line_plan(changes, file, &lines)?;
    Ok(abbreviate(place_rows(rows, &lines, &plan)))
}

/// The edits of one file, gathered the way apply rebuilds that file.
fn line_plan(changes: &ChangeList, file: &str, lines: &[String]) -> Result<LinePlan, String> {
    let mut plan = LinePlan::new();
    let path = Path::new(file);
    for change in changes {
        if !change.edits_file(file) {
            continue;
        }
        change.apply_content(
            &mut plan,
            &ContentChangeContext {
                file: path,
                source_lines: lines,
            },
        )?;
    }
    Ok(plan)
}

/// Changed rows and the unchanged lines around them, in file order.
///
/// Additions are placed by the updated line they occupy. Every other row is
/// placed by its original line. A line the plan edits but the page does not show
/// is left out, so it is not drawn as unchanged.
fn place_rows<'a>(rows: Vec<LineRow<'a>>, lines: &[String], plan: &LinePlan) -> Vec<Row<'a>> {
    let mut by_original: BTreeMap<usize, Vec<LineRow<'a>>> = BTreeMap::new();
    let mut by_updated: BTreeMap<usize, Vec<LineRow<'a>>> = BTreeMap::new();
    let mut unplaced = Vec::new();
    for row in rows {
        if row.original_line.is_some() {
            by_original
                .entry(row.original_line.unwrap())
                .or_default()
                .push(row);
        } else if row.updated_line.is_some() {
            by_updated
                .entry(row.updated_line.unwrap())
                .or_default()
                .push(row);
        } else {
            unplaced.push(Row::Line(row));
        }
    }
    let mut out = unplaced;
    let mut original_no = 1;
    let mut updated_no = 1;
    loop {
        let mut remaining = plan.inserted_before(original_no);
        while remaining > 0 {
            if let Some(row) = take_line(&mut by_updated, updated_no) {
                let count = covered(row.updated.as_ref()).max(1);
                remaining = remaining.saturating_sub(count);
                updated_no += count;
                out.push(Row::Line(row));
            } else {
                remaining -= 1;
                updated_no += 1;
            }
        }
        if original_no > lines.len() {
            break;
        }
        if let Some(mut row) = take_line(&mut by_original, original_no) {
            let original_count = covered(row.original.as_ref()).max(1);
            let updated_count = covered(row.updated.as_ref());
            // A row that stored the original line on both sides has no separate
            // updated line. The lines rebuilt so far say where it actually sits.
            if updated_count > 0 && row.original_line == row.updated_line {
                row.updated_line = Some(updated_no);
            }
            original_no += original_count;
            updated_no += updated_count;
            out.push(Row::Line(row));
            continue;
        }
        if plan.changes_line(original_no) {
            if !plan.removes_line(original_no) {
                updated_no += 1;
            }
            original_no += 1;
            continue;
        }
        out.push(Row::Line(unchanged_row(
            &lines[original_no - 1],
            original_no,
            updated_no,
        )));
        original_no += 1;
        updated_no += 1;
    }
    for (_, batch) in by_original {
        out.extend(batch.into_iter().map(Row::Line));
    }
    for (_, batch) in by_updated {
        out.extend(batch.into_iter().map(Row::Line));
    }
    out
}

/// The row that starts at `line`, when one does.
fn take_line<'a>(rows: &mut BTreeMap<usize, Vec<LineRow<'a>>>, line: usize) -> Option<LineRow<'a>> {
    let batch = rows.get_mut(&line)?;
    let row = batch.remove(0);
    if batch.is_empty() {
        rows.remove(&line);
    }
    Some(row)
}

/// How many lines this side covers.
fn covered(side: Option<&Side<'_>>) -> usize {
    match side {
        None => 0,
        Some(_) => side_lines(side),
    }
}

/// One unchanged line, with the same text on both sides.
fn unchanged_row(text: &str, original: usize, updated: usize) -> LineRow<'static> {
    LineRow {
        original: Some(Side::Whole(Cow::Owned(text.to_string()))),
        updated: Some(Side::Whole(Cow::Owned(text.to_string()))),
        original_line: Some(original),
        updated_line: Some(updated),
        class: "line-unchanged",
        title: String::new(),
    }
}

/// Collapses a long run of unchanged lines.
///
/// Fewer than five lines stay as they are. Five or more keep the first two
/// and the last two. The note says how many unchanged lines between those
/// ends were skipped.
fn abbreviate(rows: Vec<Row<'_>>) -> Vec<Row<'_>> {
    let mut out = Vec::new();
    let mut run = Vec::new();
    for row in rows {
        match row {
            Row::Line(line) if line.class == "line-unchanged" && continues(&run, &line) => {
                run.push(line);
            }
            other => {
                flush_run(&mut run, &mut out);
                match other {
                    Row::Line(line) if line.class == "line-unchanged" => run.push(line),
                    row => out.push(row),
                }
            }
        }
    }
    flush_run(&mut run, &mut out);
    out
}

/// Whether `line` is the next line of `run` on both sides.
fn continues(run: &[LineRow<'_>], line: &LineRow<'_>) -> bool {
    let Some(previous) = run.last() else {
        return true;
    };
    match (
        previous.original_line,
        previous.updated_line,
        line.original_line,
        line.updated_line,
    ) {
        (Some(original), Some(updated), Some(next_original), Some(next_updated)) => {
            next_original == original + 1 && next_updated == updated + 1
        }
        _ => false,
    }
}

/// Writes one unchanged run, abbreviated when it is long enough.
fn flush_run<'a>(run: &mut Vec<LineRow<'a>>, out: &mut Vec<Row<'a>>) {
    if run.len() < 5 {
        out.extend(run.drain(..).map(Row::Line));
        return;
    }
    let skipped = run.len() - 4;
    out.push(Row::Line(run.remove(0)));
    out.push(Row::Line(run.remove(0)));
    out.push(Row::Skipped(skipped));
    let last = run.pop().expect("a long run has a last line");
    let before_last = run.pop().expect("a long run has a penultimate line");
    run.clear();
    out.push(Row::Line(before_last));
    out.push(Row::Line(last));
}

/// A changed line, or the note that some unchanged lines were left out.
enum Row<'a> {
    Line(LineRow<'a>),
    Skipped(usize),
}

/// Puts one file's rows in line order.
///
/// The updated line leads, so an addition keeps its place in the right column.
/// A removal has no updated line and stays at its original line. A directory rename
/// is one record and expands to every matching line before the other edits,
/// which would otherwise list a later line ahead of an earlier addition.
fn order_rows(rows: &mut [LineRow<'_>]) {
    rows.sort_by_key(|row| row.updated_line.or(row.original_line).unwrap_or(0));
}

/// The rows this change contributes.
///
/// A directory-scoped identifier rename covers every file under that
/// directory. Every other span or line contributes at most one row. A file
/// or a directory is not painted.
fn rows_of<'a>(
    change: &'a dyn Change,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Vec<(String, LineRow<'a>)>, String> {
    match change.level() {
        ChangeLevel::Span => span_rows(change, original),
        ChangeLevel::Line => line_rows(change, original),
        ChangeLevel::Directory | ChangeLevel::File => Ok(Vec::new()),
    }
}

/// The rows for a span.
///
/// A directory-scoped span expands to one row per file. Any other span is
/// one row, when it records a piece to mark.
fn span_rows<'a>(
    change: &'a dyn Change,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Vec<(String, LineRow<'a>)>, String> {
    if let Some(directory) = change.directory_scope() {
        if change.replaced_text().is_some() {
            return directory_rows(change, directory, original);
        }
    }
    Ok(replaced_row(change, original)?
        .into_iter()
        .map(|(file, row)| (file.to_string(), row))
        .collect())
}

/// The row for a whole line, when the record stores that line.
fn line_rows<'a>(
    change: &'a dyn Change,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Vec<(String, LineRow<'a>)>, String> {
    if let Some((file, row)) = modified_row(change, original)? {
        return Ok(vec![(file.to_string(), row)]);
    }
    Ok(added_or_removed(change)
        .into_iter()
        .map(|(file, row)| (file.to_string(), row))
        .collect())
}

/// Rows for a directory-scoped rename or import move.
///
/// With an original source, each line under the directory that holds the original
/// piece is one row in that file, and only the piece is marked. Without an
/// original source, the two pieces are one row under the directory. A file with
/// no dialect is left out. No occurrence of
/// the piece is an error.
fn directory_rows<'a>(
    change: &'a dyn Change,
    directory: &str,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Vec<(String, LineRow<'a>)>, String> {
    let Some((original_name, updated_name)) = change.replaced_text() else {
        return Ok(Vec::new());
    };
    let summary = change_summary(change);
    let class = span_class(change);
    let Some(original) = original else {
        return Ok(vec![name_row(
            directory,
            original_name,
            updated_name,
            &summary,
            class,
        )]);
    };
    let mut rows = Vec::new();
    for file in files_under(original, directory)? {
        rows.extend(rename_rows(
            change,
            &file,
            original,
            updated_name,
            &summary,
            class,
        )?);
    }
    if rows.is_empty() {
        return Err(format!(
            "cannot place {} under {directory}: {original_name} does not occur",
            change.kind()
        ));
    }
    Ok(rows)
}

/// The two pieces of a directory-scoped span, when the original source is absent.
fn name_row<'a>(
    directory: &str,
    original_name: &'a str,
    updated_name: &'a str,
    summary: &str,
    class: &'static str,
) -> (String, LineRow<'a>) {
    (
        directory.to_string(),
        LineRow {
            original: Some(Side::Whole(Cow::Borrowed(original_name))),
            updated: Some(Side::Whole(Cow::Borrowed(updated_name))),
            original_line: None,
            updated_line: None,
            class,
            title: summary.to_string(),
        },
    )
}

/// Source files under `directory` that have a dialect, in path order.
fn files_under(original: &OriginalTree<'_>, directory: &str) -> Result<Vec<String>, String> {
    let mut files = original.fs.collect_files(original.root)?;
    files.retain(|file| file_under(directory, file) && dialect_for_path(file).is_some());
    files.sort();
    Ok(files)
}

/// Whether `file` is under `directory`.
///
/// `.` covers the whole tree. The directory path itself is not a file.
fn file_under(directory: &str, file: &str) -> bool {
    if directory == "." {
        return true;
    }
    file.strip_prefix(directory)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// One row for each line of `file` that holds this change's original piece.
fn rename_rows<'a>(
    change: &'a dyn Change,
    file: &str,
    original: &mut OriginalTree<'_>,
    updated_name: &'a str,
    summary: &str,
    class: &'static str,
) -> Result<Vec<(String, LineRow<'a>)>, String> {
    let lines = original.text_lines(file)?;
    let mut rows = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        rows.extend(rename_row(
            change,
            file,
            index + 1,
            line,
            updated_name,
            summary,
            class,
        )?);
    }
    Ok(rows)
}

/// The row for one line that holds the original piece, when it does.
///
/// The updated side is that same line with the piece replaced, so both columns
/// use `line_no`.
fn rename_row<'a>(
    change: &'a dyn Change,
    file: &str,
    line_no: usize,
    line: &str,
    updated_name: &'a str,
    summary: &str,
    class: &'static str,
) -> Result<Option<(String, LineRow<'a>)>, String> {
    let Some(ranges) = change.original_ranges(file, line_no, line)? else {
        return Ok(None);
    };
    if ranges.is_empty() {
        return Ok(None);
    }
    let (original_parts, updated_parts) = marked_line(line, &ranges, updated_name);
    Ok(Some((
        file.to_string(),
        LineRow {
            original: Some(Side::Parts(original_parts)),
            updated: Some(Side::Parts(updated_parts)),
            original_line: Some(line_no),
            updated_line: Some(line_no),
            class,
            title: summary.to_string(),
        },
    )))
}

/// A line whose updated text replaced the original line.
///
/// The record stores the updated text only. With an original source, the left cell is
/// each original line the updated text replaces. Without that source, the left cell
/// stays blank. Both filled cells take the modified-line color.
fn modified_row<'a>(
    change: &'a dyn Change,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Option<(&'a str, LineRow<'a>)>, String> {
    let Some(edit) = change.line_edit() else {
        return Ok(None);
    };
    if change.direction() != 0 {
        return Ok(None);
    }
    let Some(text) = edit.text() else {
        return Ok(None);
    };
    let Some(file) = change.changed_file() else {
        return Err(format!("{} names no file", change.kind()));
    };
    let (original_line, updated_line) = recorded_lines(change);
    let class = whole_line_class(
        change,
        "line-modified",
        edit.is_comment(),
        edit.is_whitespace(),
    );
    let Some(start) = original_line else {
        return Err(format!("line 0 is outside {file}"));
    };
    let Some(original) = original else {
        return Ok(Some((
            file,
            LineRow {
                original: None,
                updated: Some(Side::Whole(Cow::Borrowed(text))),
                original_line,
                updated_line,
                class,
                title: change_summary(change),
            },
        )));
    };
    let original_text = joined_original_lines(original, file, start, text)?;
    Ok(Some((
        file,
        LineRow {
            original: Some(Side::Whole(Cow::Owned(original_text))),
            updated: Some(Side::Whole(Cow::Borrowed(text))),
            original_line,
            updated_line,
            class,
            title: change_summary(change),
        },
    )))
}

/// The original lines a modification replaces, joined the way the updated text is stored.
fn joined_original_lines(
    original: &mut OriginalTree<'_>,
    file: &str,
    start: usize,
    updated_text: &str,
) -> Result<String, String> {
    let count = updated_text.split('\n').count();
    if start == 0 {
        return Err(format!("line {start} is outside {file}"));
    }
    let mut lines = Vec::with_capacity(count);
    for offset in 0..count {
        let line_no = start
            .checked_add(offset)
            .ok_or_else(|| format!("line {start} is outside {file}"))?;
        lines.push(original.line(file, line_no)?);
    }
    Ok(lines.join("\n"))
}

/// The original piece a span stores, and the text that replaces it.
///
/// A rename, a constant, and an expression store both pieces. A whitespace
/// span stores the inserted text, or an empty string when characters were
/// removed, and the original piece is read from the line.
fn span_pieces(change: &dyn Change) -> Option<(Option<&str>, &str)> {
    if let Some((original_text, updated_text)) = change.replaced_text() {
        return Some((Some(original_text), updated_text));
    }
    change.span_replacement().map(|text| (None, text))
}

/// One span that replaces an original piece with an updated piece.
///
/// The file is the path the record names. A directory-scoped rename names no
/// file, so it has no row. With an original source, the row is the original line and
/// that line with the piece replaced. Only the piece is marked.
fn replaced_row<'a>(
    change: &'a dyn Change,
    original: Option<&mut OriginalTree<'_>>,
) -> Result<Option<(&'a str, LineRow<'a>)>, String> {
    let Some((original_text, updated_text)) = span_pieces(change) else {
        return Ok(None);
    };
    let Some(file) = change.changed_file() else {
        return Ok(None);
    };
    let (original_line, updated_line) = recorded_lines(change);
    let class = span_class(change);
    let Some(original) = original else {
        return Ok(Some((
            file,
            LineRow {
                original: Some(Side::Whole(match original_text {
                    Some(text) => Cow::Borrowed(text),
                    None => Cow::Borrowed(""),
                })),
                updated: Some(Side::Whole(Cow::Borrowed(updated_text))),
                original_line,
                updated_line,
                class,
                title: change_summary(change),
            },
        )));
    };
    let (original_parts, updated_parts) = line_sides(change, original, file, updated_text)?;
    Ok(Some((
        file,
        LineRow {
            original: Some(Side::Parts(original_parts)),
            updated: Some(Side::Parts(updated_parts)),
            original_line,
            updated_line,
            class,
            title: change_summary(change),
        },
    )))
}

/// The highlight class for a replaced span.
///
/// An addition is green and a removal is red. A modification is blue.
/// Direction `1` adds and direction `-1` removes.
fn span_class(change: &dyn Change) -> &'static str {
    if change.direction() > 0 {
        "whitespace-added"
    } else if change.direction() < 0 {
        "whitespace-removed"
    } else {
        "span-changed"
    }
}

/// The original line and the line with the piece replaced.
///
/// A span of several lines is every line in that range. A line that does not
/// hold the piece stays plain. A span that holds the piece nowhere is an error.
fn line_sides(
    change: &dyn Change,
    original: &mut OriginalTree<'_>,
    file: &str,
    updated_text: &str,
) -> Result<(Vec<Part>, Vec<Part>), String> {
    let start = change.scope().start();
    let end = change.scope().end();
    if start == 0 || end < start {
        return Err(format!("line {start} is outside {file}"));
    }
    let mut original_parts = Vec::new();
    let mut updated_parts = Vec::new();
    let mut marked = false;
    for line_no in start..=end {
        let line = original.line(file, line_no)?;
        let ranges = change
            .original_ranges(file, line_no, &line)?
            .ok_or_else(|| format!("line {line_no} is outside {file}"))?;
        if !ranges.is_empty() {
            marked = true;
        }
        let (original_line, updated_line) = marked_line(&line, &ranges, updated_text);
        append_line(&mut original_parts, original_line, line_no == start);
        append_line(&mut updated_parts, updated_line, line_no == start);
    }
    if !marked {
        return Err(format!(
            "cannot place {} on lines {start}-{end} in {file}",
            change.kind()
        ));
    }
    Ok((original_parts, updated_parts))
}

/// One original line split around each range, and the same line with those ranges replaced.
fn marked_line(
    line: &str,
    ranges: &[(usize, usize)],
    updated_text: &str,
) -> (Vec<Part>, Vec<Part>) {
    let mut original_parts = Vec::new();
    let mut updated_parts = Vec::new();
    let mut cursor = 0;
    for &(start, end) in ranges {
        if start < cursor || end > line.len() || start > end {
            continue;
        }
        if start > cursor {
            push_plain(
                &mut original_parts,
                &mut updated_parts,
                &line[cursor..start],
            );
        }
        let original_piece = &line[start..end];
        let skip = leading_context(original_piece, updated_text);
        if skip > 0 {
            push_plain(
                &mut original_parts,
                &mut updated_parts,
                &original_piece[..skip],
            );
        }
        push_marked(&mut original_parts, &original_piece[skip..]);
        push_marked(&mut updated_parts, &updated_text[skip..]);
        cursor = end;
    }
    if cursor < line.len() {
        let plain = line[cursor..].to_string();
        original_parts.push(Part {
            text: plain.clone(),
            marked: false,
        });
        updated_parts.push(Part {
            text: plain,
            marked: false,
        });
    }
    (original_parts, updated_parts)
}

/// The same unmarked text on both sides of a row.
fn push_plain(original_parts: &mut Vec<Part>, updated_parts: &mut Vec<Part>, text: &str) {
    if text.is_empty() {
        return;
    }
    let plain = text.to_string();
    original_parts.push(Part {
        text: plain.clone(),
        marked: false,
    });
    updated_parts.push(Part {
        text: plain,
        marked: false,
    });
}

/// A marked piece, left out when the piece is empty.
fn push_marked(parts: &mut Vec<Part>, text: &str) {
    if text.is_empty() {
        return;
    }
    parts.push(Part {
        text: text.to_string(),
        marked: true,
    });
}

/// Bytes of unchanged punctuation and whitespace at the start of both pieces.
///
/// An expression can begin with the ` = ` that sits in front of the text that
/// changed. That prefix stays plain, so the highlight begins at the change.
/// A quote or a bracket is part of the piece. An identifier or a constant
/// shares no such prefix.
fn leading_context(original_piece: &str, updated_piece: &str) -> usize {
    let mut bytes = 0;
    for (left, right) in original_piece.chars().zip(updated_piece.chars()) {
        if left != right || !is_plain_separator(left) {
            break;
        }
        bytes += left.len_utf8();
    }
    bytes
}

/// Whether a character can sit in front of a changed expression without being part of it.
///
/// Whitespace and punctuation qualify. A quote or a bracket stays in the
/// highlight, so a string or a call is not split.
fn is_plain_separator(character: char) -> bool {
    character.is_whitespace()
        || (character.is_ascii_punctuation()
            && !matches!(
                character,
                '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '{' | '}'
            ))
}

/// Adds one line's pieces, after a newline when it is not the first line.
fn append_line(parts: &mut Vec<Part>, line: Vec<Part>, first: bool) {
    if !first {
        parts.push(Part {
            text: "\n".to_string(),
            marked: false,
        });
    }
    parts.extend(line);
}

/// The highlight class for one whole line.
///
/// A named block uses its own class. A comment or a whitespace line uses
/// the line class for that flag. Any other line uses the plain line class.
fn whole_line_class(
    change: &dyn Change,
    kind: &'static str,
    comment: bool,
    whitespace: bool,
) -> &'static str {
    if change.named_block().is_some() {
        return if change.direction() > 0 {
            "named-block-added"
        } else {
            "named-block-removed"
        };
    }
    if change.is_semantic() {
        return line_class(kind, comment, whitespace);
    }
    kind
}

/// The highlight class for an added, removed, or modified line.
///
/// A comment or a whitespace line keeps the green, red, or blue of that
/// kind. A line with neither flag is purple.
fn line_class(kind: &'static str, comment: bool, whitespace: bool) -> &'static str {
    if !comment && !whitespace {
        return kind;
    }
    match (kind, comment, whitespace) {
        ("line-added", true, false) => "line-added comment",
        ("line-added", false, true) => "line-added whitespace",
        ("line-added", true, true) => "line-added comment whitespace",
        ("line-removed", true, false) => "line-removed comment",
        ("line-removed", false, true) => "line-removed whitespace",
        ("line-removed", true, true) => "line-removed comment whitespace",
        ("line-modified", true, false) => "line-modified comment",
        ("line-modified", false, true) => "line-modified whitespace",
        ("line-modified", true, true) => "line-modified comment whitespace",
        _ => kind,
    }
}

/// An added or removed line, including a named block.
///
/// The file is the path the record names. A method's scope still names that
/// file, so the method stays in the file's section.
fn added_or_removed(change: &dyn Change) -> Option<(&str, LineRow<'_>)> {
    let edit = change.line_edit()?;
    let text = edit.text()?;
    let (original, updated, class) = if change.direction() > 0 {
        let class = whole_line_class(
            change,
            "line-added",
            edit.is_comment(),
            edit.is_whitespace(),
        );
        (None, Some(text), class)
    } else if change.direction() < 0 {
        let class = whole_line_class(
            change,
            "line-removed",
            edit.is_comment(),
            edit.is_whitespace(),
        );
        (Some(text), None, class)
    } else {
        return None;
    };
    let file = change.changed_file()?;
    let (original_line, updated_line) = recorded_lines(change);
    Some((
        file,
        LineRow {
            original: original.map(|text| Side::Whole(Cow::Borrowed(text))),
            updated: updated.map(|text| Side::Whole(Cow::Borrowed(text))),
            original_line,
            updated_line,
            class,
            title: change_summary(change),
        },
    ))
}

/// The first original line and the first updated line a row can number.
///
/// An added line has an updated number only. A removed line has an original number
/// only. A modification has both. A span has both. When the record names no
/// separate updated line, that number is the original line, and both sides show it.
/// An updated line that differs keeps its own number. Zero means the record has
/// no such number.
fn recorded_lines(change: &dyn Change) -> (Option<usize>, Option<usize>) {
    let Some(edit) = change.line_edit() else {
        return (None, None);
    };
    let (original, updated) = edit.position();
    let original = nonzero(original);
    let updated = nonzero(updated);
    if change.level() == ChangeLevel::Line && change.direction() > 0 {
        (None, updated)
    } else if change.level() == ChangeLevel::Line && change.direction() < 0 {
        (original, None)
    } else {
        (original, updated)
    }
}

/// A line number the record actually stored.
fn nonzero(line: usize) -> Option<usize> {
    (line > 0).then_some(line)
}

/// The text of one run, the side or sides that carry it, and the color of
/// those cells.
///
/// `original_line` and `updated_line` are the first line on that side. A run numbers
/// each following line from there. `None` means that side has no number.
/// `title` is the hover text on each highlighted piece.
struct LineRow<'a> {
    original: Option<Side<'a>>,
    updated: Option<Side<'a>>,
    original_line: Option<usize>,
    updated_line: Option<usize>,
    class: &'static str,
    /// Hover text for the highlighted pieces. Empty when the row is not a change.
    title: String,
}

/// One side of a row.
///
/// `Whole` is a cell of one color. The text is borrowed from the semdif, or
/// owned when it was read from the original source. `Parts` is a line whose
/// changed piece is marked and whose surrounding text is plain.
enum Side<'a> {
    Whole(Cow<'a, str>),
    Parts(Vec<Part>),
}

/// A stretch of one cell.
struct Part {
    text: String,
    marked: bool,
}

/// Lines of one source file, numbered the way a comparison numbers them.
///
/// A trailing newline does not add an empty last line, so line 1 is the
/// first line of the file.
fn source_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if text.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// Lines read from the original source, kept so each file is read once.
///
/// A moved file's records name its updated path. The original tree still holds that
/// file at the path it had, so a read of the updated path uses the original one.
struct OriginalTree<'a> {
    fs: &'a dyn FileSystem,
    root: &'a Path,
    changes: &'a ChangeList,
    files: BTreeMap<String, Vec<String>>,
}

impl OriginalTree<'_> {
    /// Line `number` of `file`, counted from 1.
    fn line(&mut self, file: &str, number: usize) -> Result<String, String> {
        let lines = self.text_lines(file)?;
        let count = lines.len();
        lines
            .get(number - 1)
            .cloned()
            .ok_or_else(|| format!("line {number} is outside {file} which has {count} lines"))
    }

    /// The lines of `file`.
    ///
    /// The lines are kept so a later row reads the file once.
    fn text_lines(&mut self, file: &str) -> Result<Vec<String>, String> {
        if let Some(lines) = self.files.get(file) {
            return Ok(lines.clone());
        }
        let path = path_inside(self.root, self.previous_path(file))?;
        let lines = source_lines(&self.fs.read_text(&path)?);
        self.files.insert(file.to_string(), lines.clone());
        Ok(lines)
    }

    /// Where `file` is stored in the original tree.
    ///
    /// Content records name a moved file by the path it has afterwards. The
    /// bytes the page shows on the left are still at the earlier path.
    fn previous_path<'p>(&'p self, file: &'p str) -> &'p str {
        match self.changes.file_move_for(file) {
            Some(moved) => moved.from.as_str(),
            None => file,
        }
    }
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
#[cfg_attr(coverage_nightly, coverage(off))]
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
            None,
        )
        .expect("page");
        assert!(text.contains("<dd>a&lt;b&amp;c&quot;&gt;</dd>"), "{text}");
        assert!(!text.contains("<dd>a<b"), "{text}");
    }

    #[test]
    fn a_header_timestamp_is_shown_as_a_utc_clock() {
        let text = header_page("2020-01-01T00:00:00Z");
        assert!(text.contains("<dd>2020-01-01, 00:00:00 UTC</dd>"), "{text}");
    }

    #[test]
    fn a_timestamp_in_another_form_is_shown_as_recorded() {
        let text = header_page("yesterday");
        assert!(text.contains("<dd>yesterday</dd>"), "{text}");
    }

    fn header_page(timestamp: &str) -> String {
        page(
            &Preamble {
                header: Header {
                    semdiff: "0.1.0".to_string(),
                    timestamp: timestamp.to_string(),
                    hash: "sha256".to_string(),
                    text_encoding: "utf-8".to_string(),
                    binary_encoding: "base64".to_string(),
                },
                summary: None,
            },
            &ChangeList::new(),
            None,
        )
        .expect("page")
    }
}
