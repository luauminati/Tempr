use crate::syntax::{Mark, Role, Token};

pub fn can_wrap(
    left: &Token<'_>,
    right: &Token<'_>,
    right_mark: &Mark,
) -> bool {
    !right.is_comment()
        && (left.text == ","
            || right_mark.role == Role::Binary
            || matches!(right.text, "|" | "&"))
}

pub fn needs_space(
    left: (&Token<'_>, &Mark),
    right: (&Token<'_>, &Mark),
) -> bool {
    let (left, left_role) = (left.0.text, left.1.role);
    let (right, right_role) = (right.0.text, right.1.role);

    if opens_interpolation(left) || closes_interpolation(right) {
        return false;
    }
    if is_tight(left_role) || is_tight(right_role) {
        return left == ">" && (right == "=" || is_word(right));
    }
    if matches!(right, ")" | "]" | "," | ";" | "." | ":" | "?")
        || matches!(left, "(" | "[" | "@[" | ".")
    {
        return false;
    }
    if right == "(" {
        return precedes_operand(left, left_role);
    }
    if right == "[" {
        return left == ";";
    }
    if left_role == Role::Unary && left != "not" {
        return left == "-" && right.starts_with('-');
    }

    if left == "..." {
        return !is_word(right)
            || matches!(right, "do" | "then" | "elseif" | "else");
    }

    true
}

fn precedes_operand(text: &str, role: Role) -> bool {
    matches!(role, Role::Assignment | Role::Binary)
        || matches!(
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

fn is_tight(role: Role) -> bool {
    matches!(role, Role::Method | Role::Angle)
}

fn opens_interpolation(text: &str) -> bool {
    text.ends_with('{') && text.starts_with(['`', '}'])
}

fn closes_interpolation(text: &str) -> bool {
    text.len() > 1 && text.starts_with('}')
}

fn is_word(text: &str) -> bool {
    text.starts_with(|first: char| {
        first.is_ascii_alphanumeric() || first == '_'
    })
}
