//! The key and the text of one semdif line.

/// One key and its value from a semdif line.
#[cfg(test)]
pub(super) fn field(text: &str) -> Result<(String, String), String> {
    let (key, raw) = written_field(text)?;
    Ok((key, unquote(&raw)?))
}

/// One key and the text written for that detail.
///
/// The text is the value as it appears after the colon. The detail's type is
/// not known here, so the quotes stay in the text.
pub(super) fn written_field(text: &str) -> Result<(String, String), String> {
    let (key, value) = text
        .split_once(':')
        .ok_or_else(|| format!("invalid semdif line: {text}"))?;
    Ok((key.trim().to_string(), value.trim().to_string()))
}

/// A YAML-safe form of a text value.
///
/// Paths and file contents must stay literal when they are written into the semdif
/// file, including when the text contains quotes or line breaks.
pub(super) fn yaml_string(value: &str) -> String {
    let mut escaped = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if (c as u32) < 0x20 || matches!(c, '\u{0085}' | '\u{2028}' | '\u{2029}') => {
                escaped.push_str(&format!("\\u{code:04x}", code = c as u32));
            }
            c => escaped.push(c),
        }
    }
    escaped.push('"');
    escaped
}

/// The text stored in a semdif value.
///
/// A quoted value can contain characters that would otherwise change the record.
pub(super) fn unquote(value: &str) -> Result<String, String> {
    let Some(inner) = value.strip_prefix('"') else {
        return Ok(value.to_string());
    };
    let Some(inner) = inner.strip_suffix('"') else {
        return Err(format!("invalid quoted value: {value}"));
    };
    let mut decoded = String::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('\\') => decoded.push('\\'),
                Some('"') => decoded.push('"'),
                Some('n') => decoded.push('\n'),
                Some('r') => decoded.push('\r'),
                Some('t') => decoded.push('\t'),
                Some('u') => decoded.push(decode_hex_char(&mut chars, value)?),
                _ => return Err(format!("invalid quoted value: {value}")),
            }
        } else {
            decoded.push(character);
        }
    }
    Ok(decoded)
}

/// The character named by four hex digits after `\u`.
fn decode_hex_char(chars: &mut std::str::Chars<'_>, value: &str) -> Result<char, String> {
    let mut hex = String::new();
    for _ in 0..4 {
        let Some(digit) = chars.next() else {
            return Err(format!("invalid quoted value: {value}"));
        };
        hex.push(digit);
    }
    let code =
        u32::from_str_radix(&hex, 16).map_err(|_| format!("invalid quoted value: {value}"))?;
    char::from_u32(code).ok_or_else(|| format!("invalid quoted value: {value}"))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::{field, unquote, written_field};

    fn rejects(value: &str) {
        assert_eq!(
            unquote(value).unwrap_err(),
            format!("invalid quoted value: {value}")
        );
    }

    #[test]
    fn a_quoted_value_must_close_and_use_a_known_escape() {
        rejects("\"abc");
        rejects("\"\\q\"");
        rejects("\"\\\"");
    }

    #[test]
    fn a_unicode_escape_needs_four_hex_digits_of_a_character() {
        rejects("\"\\u12\"");
        rejects("\"\\uzzzz\"");
        rejects("\"\\uD800\"");
    }

    #[test]
    fn a_line_returns_the_written_text_when_the_quote_is_broken() {
        let (key, raw) = written_field("note: \"abc").expect("written text");
        assert_eq!(key, "note");
        assert_eq!(raw, "\"abc");
    }

    #[test]
    fn a_line_keeps_the_quote_error_and_rejects_a_missing_colon() {
        let value = "\"abc";
        assert_eq!(
            field(&format!("text: {value}")).unwrap_err(),
            format!("invalid quoted value: {value}")
        );
        assert_eq!(
            field("nocolon").unwrap_err(),
            "invalid semdif line: nocolon"
        );
    }
}
