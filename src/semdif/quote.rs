//! The key and the text of one semdif line.

/// One key and its value from a semdif line.
pub(super) fn field(text: &str) -> Result<(String, String), String> {
    let (key, value) = text
        .split_once(':')
        .ok_or_else(|| format!("invalid semdif line: {text}"))?;
    Ok((key.trim().to_string(), unquote(value.trim())?))
}

/// The text stored in a semdif value.
///
/// A quoted value can contain characters that would otherwise change the record.
fn unquote(value: &str) -> Result<String, String> {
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
mod tests {
    use super::{field, unquote};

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
