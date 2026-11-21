mod strings;
mod tokens;

use crate::{
    parser::{Node, NodeKind},
    syntax::{Syntax, Token},
};
use std::iter;
use tokens::must_separate;

pub use strings::shorten;

pub fn render(syntax: &Syntax<'_>) -> String {
    let mut output = String::with_capacity(syntax.source.len());
    let mut previous = "";

    for token in Minifier::new(syntax).remaining_tokens() {
        if must_separate(previous, &token.text) {
            output.push(' ');
        }
        output.push_str(&token.text);
        previous = &token.text;

        if token.is_comment() {
            output.push('\n');
            previous = "";
        }
    }

    output
}

struct Minifier<'s> {
    syntax: &'s Syntax<'s>,
    closing_parentheses: Vec<usize>,
    is_removed: Vec<bool>,
}

impl<'s> Minifier<'s> {
    fn new(syntax: &'s Syntax<'s>) -> Self {
        Self {
            syntax,
            closing_parentheses: closing_parentheses(&syntax.tokens),
            is_removed: syntax
                .tokens
                .iter()
                .map(|token| token.is_comment() && !is_directive(token))
                .collect(),
        }
    }

    fn remaining_tokens(mut self) -> impl Iterator<Item = &'s Token<'s>> {
        self.remove_trailing_separators();

        for index in 0..self.syntax.nodes.len() {
            self.minify_node(index);
        }

        self.syntax
            .tokens
            .iter()
            .zip(self.is_removed)
            .filter_map(|(token, is_removed)| (!is_removed).then_some(token))
    }

    fn remove_trailing_separators(&mut self) {
        for index in 0..self.syntax.tokens.len() {
            if matches!(self.text(index), "," | ";")
                && self.text_after(index) == "}"
            {
                self.is_removed[index] = true;
            }
        }
    }

    fn minify_node(&mut self, index: usize) {
        let node = self.node(index);
        let Some(token) = self.token_before(node.offset) else {
            return;
        };

        match (node.kind, self.text(token)) {
            (NodeKind::RedundantGroup, "(") => self.remove_pair(token),
            (NodeKind::Call, "(") if self.takes_bare_argument(index) => {
                self.remove_pair(token);
            }
            (_, ";") if !self.needs_semicolon(index, token) => {
                self.is_removed[token] = true;
            }
            _ => {}
        }
    }

    fn remove_pair(&mut self, opening: usize) {
        self.is_removed[opening] = true;
        self.is_removed[self.closing_parentheses[opening]] = true;
    }

    /// Whether a call can go without parentheses, which Luau allows around a
    /// single string or table:
    ///
    /// ```lua
    /// print"text"
    /// print{ 1, 2 }
    /// ```
    fn takes_bare_argument(&self, call: usize) -> bool {
        let mut arguments = self.children(call).skip(1);

        let (Some(argument), None) = (arguments.next(), arguments.next())
        else {
            return false;
        };

        matches!(
            self.node(self.unwrapped(argument)).kind,
            NodeKind::Table | NodeKind::String
        )
    }

    fn needs_semicolon(&self, statement: usize, semicolon: usize) -> bool {
        self.text_after(semicolon) == "(" && self.ends_with_callable(statement)
    }

    fn ends_with_callable(&self, index: usize) -> bool {
        match self.node(index).kind {
            NodeKind::Name
            | NodeKind::Group
            | NodeKind::Field
            | NodeKind::Index
            | NodeKind::Call
            | NodeKind::Instantiate => true,
            NodeKind::Repeat
            | NodeKind::Local
            | NodeKind::Assignment
            | NodeKind::CallStatement
            | NodeKind::RedundantGroup
            | NodeKind::Unary
            | NodeKind::Binary
            | NodeKind::Conditional => self
                .children(index)
                .last()
                .is_some_and(|last| self.ends_with_callable(last)),
            _ => false,
        }
    }

    fn node(&self, index: usize) -> &'s Node {
        &self.syntax.nodes[index]
    }

    fn unwrapped(&self, mut index: usize) -> usize {
        while self.node(index).kind == NodeKind::RedundantGroup {
            index += 1;
        }
        index
    }

    fn children(&self, index: usize) -> impl Iterator<Item = usize> {
        let end = self.node(index).end as usize;
        let within = move |child: &usize| *child < end;

        iter::successors(Some(index + 1).filter(within), move |child| {
            Some(self.node(*child).end as usize).filter(within)
        })
    }

    fn text(&self, token: usize) -> &'s str {
        &self.syntax.tokens[token].text
    }

    fn text_after(&self, token: usize) -> &'s str {
        self.syntax.tokens[token + 1..]
            .iter()
            .find(|token| !token.is_comment())
            .map_or("", |token| &token.text)
    }

    fn token_before(&self, offset: u32) -> Option<usize> {
        self.syntax
            .tokens
            .partition_point(|token| token.start < offset as usize)
            .checked_sub(1)
    }
}

fn is_directive(token: &Token<'_>) -> bool {
    token.text.starts_with("--!")
}

fn closing_parentheses(tokens: &[Token<'_>]) -> Vec<usize> {
    let mut closing = vec![0; tokens.len()];
    let mut unclosed = Vec::new();

    for (index, token) in tokens.iter().enumerate() {
        match &*token.text {
            "(" => unclosed.push(index),
            ")" => {
                if let Some(opening) = unclosed.pop() {
                    closing[opening] = index;
                }
            }
            _ => {}
        }
    }

    closing
}
