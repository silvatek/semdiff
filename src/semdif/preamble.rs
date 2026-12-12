//! Reading the header and summary that open a semdif file.

use std::collections::BTreeMap;

/// The counts written between the header and the changes.
///
/// `changes` is how many records the changes section holds. `files` is how
/// many distinct files those records name. `lines_added` and `lines_removed`
/// are the line counts those records already store.
pub(crate) struct Summary {
    pub(crate) changes: usize,
    pub(crate) files: usize,
    pub(crate) lines_added: usize,
    pub(crate) lines_removed: usize,
}

/// The values in a semdif header.
///
/// They name the tool version, when the file was written, and how hashes and
/// file bytes are encoded.
pub(crate) struct Header {
    pub(crate) semdiff: String,
    pub(crate) timestamp: String,
    pub(crate) hash: String,
    pub(crate) text_encoding: String,
    pub(crate) binary_encoding: String,
}

/// The header and summary that open a semdif file.
///
/// The header is always present. The summary is present when the comparison
/// recorded changes. The changes section is not part of this value.
pub(crate) struct Preamble {
    pub(crate) header: Header,
    pub(crate) summary: Option<Summary>,
}

/// The header and summary of a semdif.
///
/// The changes section is left unread. An unchanged comparison has no summary,
/// and that absence is `None`. A field the header or summary does not use is
/// ignored.
pub(crate) fn parse_preamble(document: &str) -> Result<Preamble, String> {
    let mut lines = document.lines().peekable();
    skip_blank(&mut lines);
    expect_header(&mut lines)?;
    let header = header_from(&read_fields(&mut lines, "header")?)?;
    let summary = read_summary(&mut lines)?;
    Ok(Preamble { header, summary })
}

/// The remaining lines of a semdif, with one line of lookahead.
type SemdifLines<'a> = std::iter::Peekable<std::str::Lines<'a>>;

/// Drops blank lines so the next line is a section or a field.
fn skip_blank(lines: &mut SemdifLines<'_>) {
    while lines.peek().is_some_and(|line| line.trim().is_empty()) {
        lines.next();
    }
}

/// Requires the next line to open the header.
fn expect_header(lines: &mut SemdifLines<'_>) -> Result<(), String> {
    let Some(line) = lines.next() else {
        return Err("semdif is missing a header".to_string());
    };
    if line.trim() == "header:" {
        return Ok(());
    }
    Err(unexpected_line(line))
}

/// The summary section, when the semdif has one.
///
/// A `changes:` section or the end of the file means there is no summary.
fn read_summary(lines: &mut SemdifLines<'_>) -> Result<Option<Summary>, String> {
    let Some(line) = lines.peek().copied() else {
        return Ok(None);
    };
    match line.trim() {
        "summary:" => {
            lines.next();
            let summary = summary_from(&read_fields(lines, "summary")?)?;
            expect_changes_or_end(lines)?;
            Ok(Some(summary))
        }
        "changes:" => Ok(None),
        _ => Err(unexpected_line(line)),
    }
}

/// After the summary, the file may start the changes or end.
fn expect_changes_or_end(lines: &mut SemdifLines<'_>) -> Result<(), String> {
    match lines.peek().copied() {
        None => Ok(()),
        Some(line) if line.trim() == "changes:" => Ok(()),
        Some(line) => Err(unexpected_line(line)),
    }
}

/// A line that is not the section this reader expected.
fn unexpected_line(line: &str) -> String {
    let trimmed = line.trim();
    if indented(line) {
        format!("unexpected field in semdif: {trimmed}")
    } else {
        format!("unexpected section in semdif: {trimmed}")
    }
}

/// Whether a line is a field rather than a section name.
fn indented(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
}

/// The fields of one section, up to the next section name.
fn read_fields(
    lines: &mut SemdifLines<'_>,
    section: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut fields = BTreeMap::new();
    loop {
        let Some(line) = lines.peek() else {
            break;
        };
        if line.trim().is_empty() {
            lines.next();
            continue;
        }
        if !indented(line) {
            break;
        }
        let line = lines.next().expect("the peeked line is still there");
        store_field(&mut fields, line.trim(), section)?;
    }
    Ok(fields)
}

/// Stores one field, rejecting a second copy of the same name.
fn store_field(
    fields: &mut BTreeMap<String, String>,
    text: &str,
    section: &str,
) -> Result<(), String> {
    let (key, value) = super::quote::field(text)?;
    if fields.contains_key(&key) {
        return Err(format!("{section} has duplicate {key}"));
    }
    fields.insert(key, value);
    Ok(())
}

/// The header recorded at the top of the semdif.
fn header_from(fields: &BTreeMap<String, String>) -> Result<Header, String> {
    Ok(Header {
        semdiff: super::changes::required(fields, "semdiff", "header")?,
        timestamp: super::changes::required(fields, "timestamp", "header")?,
        hash: super::changes::required(fields, "hash", "header")?,
        text_encoding: super::changes::required(fields, "text-encoding", "header")?,
        binary_encoding: super::changes::required(fields, "binary-encoding", "header")?,
    })
}

/// The summary counts.
///
/// Each count is a non-negative integer, as the writer records it.
fn summary_from(fields: &BTreeMap<String, String>) -> Result<Summary, String> {
    Ok(Summary {
        changes: required_count(fields, "changes")?,
        files: required_count(fields, "files")?,
        lines_added: required_count(fields, "lines-added")?,
        lines_removed: required_count(fields, "lines-removed")?,
    })
}

/// One summary count.
fn required_count(fields: &BTreeMap<String, String>, key: &str) -> Result<usize, String> {
    let text = super::changes::required(fields, key, "summary")?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("summary has invalid {key} {text}"));
    }
    text.parse::<usize>()
        .map_err(|_| format!("summary has invalid {key} {text}"))
}

#[cfg(test)]
mod tests {
    use super::parse_preamble;

    fn header_fields() -> &'static str {
        "\
header:
\tsemdiff: \"0.1.0\"

  timestamp: \"2020-01-01T00:00:00Z\"
  hash: \"sha256\"
  text-encoding: \"utf-8\"
  binary-encoding: \"base64\"
"
    }

    #[test]
    fn blanks_are_skipped_and_a_summary_may_end_the_file() {
        let document = format!(
            "\n\n{}summary:\n  changes: 0\n  files: 0\n  lines-added: 0\n  lines-removed: 0\n",
            header_fields()
        );
        let preamble = parse_preamble(&document).expect("preamble");
        let summary = preamble.summary.expect("summary");
        assert_eq!(summary.changes, 0);
        assert_eq!(summary.files, 0);
        assert_eq!(summary.lines_added, 0);
        assert_eq!(summary.lines_removed, 0);
    }

    #[test]
    fn a_section_after_the_header_must_be_the_summary_or_the_changes() {
        let document = format!("{}notes:\n", header_fields());
        assert_eq!(
            parse_preamble(&document).err().as_deref(),
            Some("unexpected section in semdif: notes:")
        );
    }

    #[test]
    fn an_empty_summary_count_is_rejected() {
        let document = format!(
            "{}summary:\n  changes: \"\"\n  files: 0\n  lines-added: 0\n  lines-removed: 0\n",
            header_fields()
        );
        assert_eq!(
            parse_preamble(&document).err().as_deref(),
            Some("summary has invalid changes ")
        );
    }
}
