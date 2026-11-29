//! An HTML view of a semdif file.
//!
//! The page is a single file so it can be opened on its own. It shows the
//! header and, when the semdif has one, the summary.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::filesystem::FileSystem;
use crate::semdif::{self, Header, Preamble, Summary};

/// The markup around the header and summary.
///
/// Names sit beside their values. The page does not load anything else.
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
/// A semdif path of `-` is read from standard input. An output path of `-`
/// writes the page to standard output. A problem is reported on stderr.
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
    if let Err(message) = write_page(fs, output, &page(&preamble)) {
        eprintln!("{message}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

/// The HTML page for this preamble.
fn page(preamble: &Preamble) -> String {
    let mut page = String::from(PAGE_START);
    write_header(&mut page, &preamble.header);
    if let Some(summary) = &preamble.summary {
        write_summary(&mut page, summary);
    }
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
    use crate::semdif::{Header, Preamble};

    #[test]
    fn a_value_that_would_change_the_markup_is_escaped() {
        let text = page(&Preamble {
            header: Header {
                semdiff: "a<b&c\">".to_string(),
                timestamp: "2020-01-01T00:00:00Z".to_string(),
                hash: "sha256".to_string(),
                text_encoding: "utf-8".to_string(),
                binary_encoding: "base64".to_string(),
            },
            summary: None,
        });
        assert!(text.contains("<dd>a&lt;b&amp;c&quot;&gt;</dd>"), "{text}");
        assert!(!text.contains("<dd>a<b"), "{text}");
    }
}
