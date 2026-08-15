use std::borrow::Cow;

pub fn normalize(token: &str) -> Cow<'_, str> {
    match token.as_bytes() {
        [b'"' | b'\'', content @ .., _] => {
            normalize_quotes(token, count_quotes(content))
        }
        [b'.', b'0'..=b'9', ..] => Cow::Owned(format!("0{token}")),
        _ => Cow::Borrowed(token),
    }
}

struct QuoteCounts {
    single: usize,
    double: usize,
}

fn count_quotes(content: &[u8]) -> QuoteCounts {
    let count = |quote| content.iter().filter(|byte| **byte == quote).count();

    QuoteCounts {
        single: count(b'\''),
        double: count(b'"'),
    }
}

fn normalize_quotes(token: &str, counts: QuoteCounts) -> Cow<'_, str> {
    let quote = if counts.double > counts.single {
        '\''
    } else {
        '"'
    };

    if token.starts_with(quote) && counts.single + counts.double == 0 {
        return Cow::Borrowed(token);
    }

    let mut result = String::with_capacity(token.len() + counts.double);
    let mut characters = token[1..token.len() - 1].chars();
    result.push(quote);

    while let Some(character) = characters.next() {
        let escaped = match character {
            '\\' => characters.next(),
            _ => None,
        };

        match escaped.unwrap_or(character) {
            inner @ ('"' | '\'') => {
                if inner == quote {
                    result.push('\\');
                }
                result.push(inner);
            }
            inner => {
                if escaped.is_some() {
                    result.push('\\');
                }
                result.push(inner);
            }
        }
    }

    result.push(quote);
    Cow::Owned(result)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn quotes_need_the_fewest_escapes() {
        for (source, expected) in [
            (r"'plain'", r#""plain""#),
            (r#""plain""#, r#""plain""#),
            (r#"'say "hi"'"#, r#"'say "hi"'"#),
            (r#""say \"hi\"""#, r#"'say "hi"'"#),
            (r#"'it\'s'"#, r#""it's""#),
            (r#"'\'"'"#, r#""'\"""#),
            (r#"'\\'"#, r#""\\""#),
            (r#"'\\\''"#, r#""\\'""#),
            (r#"'\n\065\z \x41'"#, r#""\n\065\z \x41""#),
            ("'a\\\nb'", "\"a\\\nb\""),
            ("''", "\"\""),
        ] {
            assert_eq!(normalize(source), expected);
        }
    }

    #[test]
    fn only_literals_change() {
        assert_eq!(normalize(".5"), "0.5");

        for token in ["...", "..", ".", "1.5", "[['\"]]", "`'`", "name"] {
            assert_eq!(normalize(token), token);
        }
    }
}
