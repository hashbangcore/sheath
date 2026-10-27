use std::fmt;

use thiserror::Error;
use zeroize::Zeroizing;

/// Maximum accepted profile size.
pub const MAX_PROFILE_SIZE: usize = 1024 * 1024;

/// One parsed environment entry.
pub struct Entry {
    pub key: String,
    pub value: Zeroizing<String>,
}

impl fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Entry")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// Error produced by the strict dotenv parser.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("profile is larger than 1 MiB")]
    TooLarge,

    #[error("line {line}: missing '='")]
    MissingEquals { line: usize },

    #[error("line {line}: invalid key")]
    InvalidKey { line: usize },

    #[error("line {line}: unterminated single-quoted value for {key}")]
    UnterminatedSingleQuote { line: usize, key: String },

    #[error("line {line}: unterminated double-quoted value for {key}")]
    UnterminatedDoubleQuote { line: usize, key: String },

    #[error("line {line}: unsupported escape in value for {key}")]
    UnsupportedEscape { line: usize, key: String },

    #[error("line {line}: unexpected characters after quoted value for {key}")]
    TrailingCharacters { line: usize, key: String },

    #[error("line {line}: NUL is not allowed in a value for {key}")]
    NulValue { line: usize, key: String },
}

/// Parses a profile using the strict format described in the documentation.
///
/// Duplicate keys keep the last value. Values are never included in errors.
pub fn parse(input: &str) -> Result<Vec<Entry>, ParseError> {
    if input.len() > MAX_PROFILE_SIZE {
        return Err(ParseError::TooLarge);
    }

    let mut entries: Vec<Entry> = Vec::new();

    for (index, raw_line) in input.split('\n').enumerate() {
        let line_number = index + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line = line.trim_start();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let line = if let Some(rest) = line.strip_prefix("export") {
            if rest.starts_with(char::is_whitespace) {
                rest.trim_start()
            } else {
                line
            }
        } else {
            line
        };

        let Some(equals) = line.find('=') else {
            return Err(ParseError::MissingEquals { line: line_number });
        };

        let key = line[..equals].trim();

        if !valid_key(key) {
            return Err(ParseError::InvalidKey { line: line_number });
        }

        let value = parse_value(line[equals + 1..].trim(), key, line_number)?;
        let key = key.to_owned();

        if let Some(existing) = entries.iter_mut().find(|entry| entry.key == key) {
            existing.value = value;
        } else {
            entries.push(Entry { key, value });
        }
    }

    Ok(entries)
}

fn parse_value(raw: &str, key: &str, line: usize) -> Result<Zeroizing<String>, ParseError> {
    if raw.is_empty() {
        return Ok(Zeroizing::new(String::new()));
    }

    if let Some(rest) = raw.strip_prefix('\'') {
        let Some(end) = rest.find('\'') else {
            return Err(ParseError::UnterminatedSingleQuote {
                line,
                key: key.to_owned(),
            });
        };

        let value = &rest[..end];
        let trailing = &rest[end + 1..];

        if !trailing.trim().is_empty() {
            return Err(ParseError::TrailingCharacters {
                line,
                key: key.to_owned(),
            });
        }

        if value.contains('\0') {
            return Err(ParseError::NulValue {
                line,
                key: key.to_owned(),
            });
        }

        return Ok(Zeroizing::new(value.to_owned()));
    }

    if let Some(rest) = raw.strip_prefix('"') {
        return parse_double_quoted(rest, key, line);
    }

    if raw.contains('\0') {
        return Err(ParseError::NulValue {
            line,
            key: key.to_owned(),
        });
    }

    Ok(Zeroizing::new(raw.to_owned()))
}

fn parse_double_quoted(
    rest: &str,
    key: &str,
    line: usize,
) -> Result<Zeroizing<String>, ParseError> {
    let mut value = String::new();
    let mut chars = rest.char_indices();

    while let Some((index, character)) = chars.next() {
        match character {
            '"' => {
                let trailing = &rest[index + 1..];

                if !trailing.trim().is_empty() {
                    return Err(ParseError::TrailingCharacters {
                        line,
                        key: key.to_owned(),
                    });
                }

                return Ok(Zeroizing::new(value));
            }
            '\\' => {
                let Some((_, escaped)) = chars.next() else {
                    return Err(ParseError::UnterminatedDoubleQuote {
                        line,
                        key: key.to_owned(),
                    });
                };

                match escaped {
                    '\\' => value.push('\\'),
                    '"' => value.push('"'),
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    _ => {
                        return Err(ParseError::UnsupportedEscape {
                            line,
                            key: key.to_owned(),
                        });
                    }
                }
            }
            '\0' => {
                return Err(ParseError::NulValue {
                    line,
                    key: key.to_owned(),
                });
            }
            _ => value.push(character),
        }
    }

    Err(ParseError::UnterminatedDoubleQuote {
        line,
        key: key.to_owned(),
    })
}

fn valid_key(key: &str) -> bool {
    let mut characters = key.chars();

    let Some(first) = characters.next() else {
        return false;
    };

    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }

    characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn parsed(input: &str) -> Vec<(String, String)> {
        parse(input)
            .expect("input should parse")
            .into_iter()
            .map(|entry| (entry.key, entry.value.to_string()))
            .collect()
    }

    #[test]
    fn parses_basic_assignments() {
        let entries = parsed("FOO=bar\nEMPTY=\n");

        assert_eq!(
            entries,
            vec![
                ("FOO".to_owned(), "bar".to_owned()),
                ("EMPTY".to_owned(), String::new())
            ]
        );
    }

    #[test]
    fn parses_export_and_leading_whitespace() {
        let entries = parsed("export FOO=bar\n  BAZ=qux\n");

        assert_eq!(
            entries,
            vec![
                ("FOO".to_owned(), "bar".to_owned()),
                ("BAZ".to_owned(), "qux".to_owned())
            ]
        );
    }

    #[test]
    fn ignores_comments_and_blank_lines() {
        let entries = parsed("# comment\n\n  # indented comment\nFOO=bar\n");

        assert_eq!(entries, vec![("FOO".to_owned(), "bar".to_owned())]);
    }

    #[test]
    fn keeps_hashes_inside_values() {
        let entries = parsed("FOO=bar # not a comment\n");

        assert_eq!(
            entries,
            vec![("FOO".to_owned(), "bar # not a comment".to_owned())]
        );
    }

    #[test]
    fn parses_single_quoted_values_literally() {
        let entries = parsed("FOO='sin $expansion \\n'\n");

        assert_eq!(
            entries,
            vec![("FOO".to_owned(), "sin $expansion \\n".to_owned())]
        );
    }

    #[test]
    fn parses_double_quoted_escapes() {
        let entries = parsed("FOO=\"a\\\\b\\\"c\\nd\\te\\rf\"\n");

        assert_eq!(
            entries,
            vec![("FOO".to_owned(), "a\\b\"c\nd\te\rf".to_owned())]
        );
    }

    #[test]
    fn trims_unquoted_values() {
        let entries = parsed("FOO=  bar  \n");

        assert_eq!(entries, vec![("FOO".to_owned(), "bar".to_owned())]);
    }

    #[test]
    fn duplicate_keys_keep_the_last_value() {
        let entries = parsed("FOO=first\nFOO=second\n");

        assert_eq!(entries, vec![("FOO".to_owned(), "second".to_owned())]);
    }

    #[test]
    fn accepts_crlf_and_utf8() {
        let entries = parsed("FOO=bar\r\nNAME=Jose\u{301}\r\n");

        assert_eq!(
            entries,
            vec![
                ("FOO".to_owned(), "bar".to_owned()),
                ("NAME".to_owned(), "Jose\u{301}".to_owned())
            ]
        );
    }

    #[test]
    fn rejects_invalid_keys() {
        let error = parse("1FOO=bar\n").expect_err("key should be invalid");

        assert_eq!(error, ParseError::InvalidKey { line: 1 });
    }

    #[test]
    fn rejects_missing_equals() {
        let error = parse("FOO\n").expect_err("line should be invalid");

        assert_eq!(error, ParseError::MissingEquals { line: 1 });
    }

    #[test]
    fn rejects_unterminated_quotes() {
        let error = parse("FOO='bar\n").expect_err("quote should be unterminated");

        assert_eq!(
            error,
            ParseError::UnterminatedSingleQuote {
                line: 1,
                key: "FOO".to_owned()
            }
        );
    }

    #[test]
    fn rejects_unknown_escapes() {
        let error = parse("FOO=\"bar\\q\"\n").expect_err("escape should be invalid");

        assert_eq!(
            error,
            ParseError::UnsupportedEscape {
                line: 1,
                key: "FOO".to_owned()
            }
        );
    }

    #[test]
    fn rejects_characters_after_quoted_values() {
        let error = parse("FOO=\"bar\" baz\n").expect_err("trailing text should fail");

        assert_eq!(
            error,
            ParseError::TrailingCharacters {
                line: 1,
                key: "FOO".to_owned()
            }
        );
    }

    #[test]
    fn rejects_nul_values() {
        let error = parse("FOO=bar\0baz\n").expect_err("NUL should fail");

        assert_eq!(
            error,
            ParseError::NulValue {
                line: 1,
                key: "FOO".to_owned()
            }
        );
    }

    #[test]
    fn errors_do_not_contain_values() {
        let error =
            parse("SECRET='unterminated secret value\n").expect_err("quote should be unterminated");
        let rendered = error.to_string();

        assert!(!rendered.contains("unterminated secret value"));
    }

    #[test]
    fn rejects_profiles_above_the_limit() {
        let input = format!("A={}", "x".repeat(MAX_PROFILE_SIZE));
        let error = parse(&input).expect_err("profile should be too large");

        assert_eq!(error, ParseError::TooLarge);
    }
}
