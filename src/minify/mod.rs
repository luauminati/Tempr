mod tokens;

use crate::syntax::Syntax;
use tokens::must_separate;

pub fn render(syntax: &Syntax<'_>) -> String {
    let mut output = String::with_capacity(syntax.source.len());
    let mut previous = "";

    for token in syntax.tokens.iter().filter(|token| !token.is_comment()) {
        if must_separate(previous, &token.text) {
            output.push(' ');
        }
        output.push_str(&token.text);
        previous = &token.text;
    }

    output
}
