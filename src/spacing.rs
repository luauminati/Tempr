use crate::syntax::Token;

pub fn needs_space(left: &Token<'_>, right: &Token<'_>) -> bool {
    let (left, right) = (left.text, right.text);

    if matches!(right, ")" | "]" | "," | ";" | "." | ":" | "?")
        || matches!(left, "(" | "[" | ".")
    {
        return false;
    }
    if right == "(" {
        return precedes_operand(left);
    }
    if right == "[" {
        return left == ";";
    }

    if left == "..." {
        return !is_word(right)
            || matches!(right, "do" | "then" | "elseif" | "else");
    }

    true
}

fn precedes_operand(text: &str) -> bool {
    matches!(
        text,
        "if" | "elseif"
            | "while"
            | "until"
            | "then"
            | "else"
            | "not"
            | "return"
            | "in"
            | "="
            | ":"
            | "::"
            | "->"
            | "|"
            | "&"
    )
}

fn is_word(text: &str) -> bool {
    text.starts_with(|first: char| {
        first.is_ascii_alphanumeric() || first == '_'
    })
}
