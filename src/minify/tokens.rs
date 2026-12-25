pub fn must_separate(previous: &str, next: &str) -> bool {
    let (Some(&last), Some(&first)) =
        (previous.as_bytes().last(), next.as_bytes().first())
    else {
        return false;
    };

    match (last, first) {
        (b'-', b'-') | (b'[', b'[') | (b'>', b'=') => true,
        (b'{', b'{') => previous != "{",
        (_, b'.') => previous == ".." || is_number(previous),
        _ => is_word_byte(first) && (is_word_byte(last) || is_number(previous)),
    }
}

fn is_number(token: &str) -> bool {
    token
        .trim_start_matches('.')
        .starts_with(|first: char| first.is_ascii_digit())
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[cfg(test)]
mod tests {
    use super::must_separate;

    #[test]
    fn spaces_keep_tokens_apart() {
        for (previous, next) in [
            ("local", "x"),
            ("1", "and"),
            ("1.", "and"),
            ("-", "-"),
            ("[", "[[x]]"),
            (">", "="),
            ("1", ".."),
            (".5", ".."),
            ("..", ".5"),
            ("..", "..."),
            ("`{", "{"),
        ] {
            assert!(must_separate(previous, next), "{previous} {next}");
        }
    }

    #[test]
    fn other_tokens_touch() {
        for (previous, next) in [
            ("", "x"),
            ("x", "=="),
            ("x", ".."),
            ("return", "\"x\""),
            ("\"x\"", "local"),
            ("]]", "]"),
            ("{", "{"),
            ("...", ".."),
            ("..", "1"),
        ] {
            assert!(!must_separate(previous, next), "{previous}{next}");
        }
    }
}
