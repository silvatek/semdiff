//! ASCII spaces and tabs on a line.
//!
//! A space or a tab is blank. A leading or trailing run of them is read
//! separately from the text it surrounds.

/// Whether `character` is an ASCII space or tab.
pub(crate) fn is_ascii_blank(character: char) -> bool {
    character == ' ' || character == '\t'
}

/// `text` without leading ASCII spaces and tabs.
pub(crate) fn trim_ascii_blank_start(text: &str) -> &str {
    text.trim_start_matches(is_ascii_blank)
}

/// `text` without ASCII spaces and tabs at either end.
pub(crate) fn strip_ascii_blank(text: &str) -> &str {
    text.trim_matches(is_ascii_blank)
}

/// Whether `text` is empty or only ASCII spaces and tabs.
pub(crate) fn only_ascii_blank(text: &str) -> bool {
    text.chars().all(is_ascii_blank)
}

/// The leading ASCII spaces and tabs of `text`.
pub(crate) fn leading_ascii_blank(text: &str) -> &str {
    let rest = trim_ascii_blank_start(text);
    &text[..text.len() - rest.len()]
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::only_ascii_blank;

    #[test]
    fn a_blank_text_is_empty_or_spaces_and_tabs() {
        assert!(only_ascii_blank(""));
        assert!(only_ascii_blank(" "));
        assert!(only_ascii_blank("\t"));
        assert!(only_ascii_blank(" \t "));
        assert!(!only_ascii_blank(" a"));
        assert!(!only_ascii_blank("\n"));
        assert!(!only_ascii_blank("\u{00a0}"));
    }
}
