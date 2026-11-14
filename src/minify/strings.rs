use std::{borrow::Cow, iter::Peekable, str::Chars};

pub fn shorten(token: &str) -> Cow<'_, str> {
    match token.as_bytes() {
        [b'"' | b'\'', ..] | [b'`', .., b'`'] => {
            let content = unescape(&token[1..token.len() - 1]);
            Cow::Owned(shortest_string(&content))
        }
        [b'[', b'[' | b'=', ..] => {
            Cow::Owned(shortest_string(long_content(token).as_bytes()))
        }
        [b'0', b'.', b'0'..=b'9', ..] => Cow::Borrowed(&token[1..]),
        _ => Cow::Borrowed(token),
    }
}

fn shortest_string(content: &[u8]) -> String {
    let quoted = quoted_string(content);

    match long_string(content) {
        Some(long) if long.len() < quoted.len() => long,
        _ => quoted,
    }
}

fn quoted_string(content: &[u8]) -> String {
    let count = |quote| content.iter().filter(|byte| **byte == quote).count();
    let quote = if count(b'"') > count(b'\'') {
        '\''
    } else {
        '"'
    };
    let mut result = String::with_capacity(content.len() + 2);
    result.push(quote);

    for chunk in content.utf8_chunks() {
        let mut characters = chunk.valid().chars().peekable();

        while let Some(character) = characters.next() {
            match character {
                '\n' => result.push_str("\\n"),
                '\r' => result.push_str("\\r"),
                '\u{b}' => result.push_str("\\v"),
                '\u{c}' => result.push_str("\\f"),
                '\\' => result.push_str("\\\\"),
                _ if character == quote => {
                    result.push('\\');
                    result.push(quote);
                }
                _ if is_plain(character) => result.push(character),
                _ => {
                    let code = character as u32;
                    let precedes_digit = characters
                        .peek()
                        .is_some_and(|next| next.is_ascii_digit());

                    result.push_str(&if precedes_digit {
                        format!("\\{code:03}")
                    } else {
                        format!("\\{code}")
                    });
                }
            }
        }

        for byte in chunk.invalid() {
            result.push_str(&format!("\\{byte}"));
        }
    }

    result.push(quote);
    result
}

fn long_string(content: &[u8]) -> Option<String> {
    let content = str::from_utf8(content).ok()?;

    if !content.chars().all(|next| next == '\n' || is_plain(next)) {
        return None;
    }

    let mut level = String::new();

    while format!("{content}]").contains(&format!("]{level}]")) {
        level.push('=');
    }

    // The first newline is not part of the string.
    let newline = if content.starts_with('\n') { "\n" } else { "" };
    Some(format!("[{level}[{newline}{content}]{level}]"))
}

fn is_plain(character: char) -> bool {
    character == '\t' || !character.is_ascii_control()
}

fn long_content(token: &str) -> String {
    let bracket = token[1..].find('[').map_or(0, |index| index + 2);
    let content = token[bracket..token.len() - bracket].replace("\r\n", "\n");

    match content.strip_prefix('\n') {
        Some(rest) => rest.to_owned(),
        None => content,
    }
}

fn unescape(content: &str) -> Vec<u8> {
    let mut result = Vec::with_capacity(content.len());
    let mut characters = content.chars().peekable();

    while let Some(character) = characters.next() {
        if character != '\\' {
            push_character(&mut result, character);
            continue;
        }

        match characters.next().unwrap_or_default() {
            'a' => result.push(0x07),
            'b' => result.push(0x08),
            't' => result.push(b'\t'),
            'n' => result.push(b'\n'),
            'v' => result.push(0x0b),
            'f' => result.push(0x0c),
            'r' => result.push(b'\r'),
            '\r' => {
                characters.next_if_eq(&'\n');
                result.push(b'\n');
            }
            'x' => result.push(read_digits(&mut characters, 16, 2, 0) as u8),
            'u' => {
                characters.next_if_eq(&'{');
                let code = read_digits(&mut characters, 16, 16, 0);
                characters.next_if_eq(&'}');
                push_code_point(&mut result, code);
            }
            'z' => while characters.next_if(is_space).is_some() {},
            digit if digit.is_ascii_digit() => {
                let first = digit as u32 - '0' as u32;
                result.push(read_digits(&mut characters, 10, 2, first) as u8);
            }
            other => push_character(&mut result, other),
        }
    }

    result
}

fn read_digits(
    characters: &mut Peekable<Chars<'_>>,
    radix: u32,
    limit: usize,
    first: u32,
) -> u32 {
    let mut value = first;

    for _ in 0..limit {
        let Some(digit) = characters.peek().and_then(|c| c.to_digit(radix))
        else {
            break;
        };
        value = value * radix + digit;
        characters.next();
    }

    value
}

fn push_character(result: &mut Vec<u8>, character: char) {
    result.extend(character.encode_utf8(&mut [0; 4]).as_bytes());
}

/// Encodes a code point like Luau, which also accepts surrogates.
fn push_code_point(result: &mut Vec<u8>, code: u32) {
    match char::from_u32(code) {
        Some(character) => push_character(result, character),
        None => result.extend([
            0xe0 | (code >> 12) as u8,
            0x80 | (code >> 6 & 0x3f) as u8,
            0x80 | (code & 0x3f) as u8,
        ]),
    }
}

fn is_space(character: &char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n' | '\u{b}' | '\u{c}')
}

#[cfg(test)]
mod tests {
    use super::shorten;

    #[test]
    fn strings_take_their_shortest_form() {
        for (source, expected) in [
            ("[[plain]]", "\"plain\""),
            ("[==[\nfirst\r\nsecond]==]", "\"first\\nsecond\""),
            ("[[say \"hi\"]]", "'say \"hi\"'"),
            ("'\\'\\''", "\"''\""),
            (r#""\072\x69\u{21}""#, "\"Hi!\""),
            (r#""\u{1F600}\240\159\152\128""#, "\"😀😀\""),
            (r#""\0001\0\255\u{D800}""#, r#""\0001\0\255\237\160\128""#),
            ("\"a\\z \n  b\\\nc\"", "\"ab\\nc\""),
            (r#""\a\b\t\n\v\f\r\q""#, "\"\\7\\8\t\\n\\v\\f\\rq\""),
            (r#""a\\b\\c\\d\\e\\f""#, r"[[a\b\c\d\e\f]]"),
            (r#""\\\\\\\\\\]""#, r"[=[\\\\\]]=]"),
            (r#""\n\\\\\\\\\\\\""#, "[[\n\n\\\\\\\\\\\\]]"),
            ("`\\{plain\\}`", "\"{plain}\""),
            ("\"\"", "\"\""),
        ] {
            assert_eq!(shorten(source), expected);
            assert_eq!(shorten(expected), expected);
        }
    }

    #[test]
    fn numbers_lose_their_leading_zero() {
        assert_eq!(shorten("0.5"), ".5");

        for token in ["0", "0x1F", "10.5", "0.", "[", "`{", "}`", "name"] {
            assert_eq!(shorten(token), token);
        }
    }
}
