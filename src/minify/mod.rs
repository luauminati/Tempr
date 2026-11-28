mod names;
mod strings;
mod tokens;

use crate::{
    Error, MinifyOptions,
    parser::{Node, NodeKind},
    syntax::{Syntax, Token},
};
use std::iter;
use tokens::must_separate;

pub use strings::shorten as shorten_literal;

pub fn minify(code: &str, options: MinifyOptions) -> Result<String, Error> {
    let mut syntax = Syntax::for_minifying(code)?;

    if options.rename_locals {
        names::shorten(&mut syntax);
    }
    find_redundant_groups(&mut syntax.nodes);

    render_checked(&syntax)
}

fn render_checked(syntax: &Syntax<'_>) -> Result<String, Error> {
    let output = render(syntax);
    let result =
        Syntax::for_minifying(&output).map_err(|_| Error::ChangedSyntax)?;

    if result.is_same_program(syntax) {
        Ok(output)
    } else {
        Err(Error::ChangedSyntax)
    }
}

fn find_redundant_groups(nodes: &mut [Node]) {
    for index in 0..nodes.len() {
        let node = &nodes[index];
        let is_limiting = node.value != 0;

        if node.kind == NodeKind::Group
            && !is_limiting
            && matches!(
                nodes[unwrapped(nodes, index + 1)].kind,
                NodeKind::Name
                    | NodeKind::Field
                    | NodeKind::Index
                    | NodeKind::Call
            )
        {
            nodes[index].kind = NodeKind::RedundantGroup;
        }
    }
}

fn unwrapped(nodes: &[Node], mut index: usize) -> usize {
    while nodes[index].kind == NodeKind::RedundantGroup {
        index += 1;
    }
    index
}

fn render(syntax: &Syntax<'_>) -> String {
    let mut output = String::with_capacity(syntax.source.len());
    let mut previous = "";

    for token in Minifier::new(syntax).remaining_tokens() {
        if must_separate(previous, &token.text) {
            output.push(' ');
        }
        output.push_str(&token.text);
        previous = &token.text;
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
            is_removed: syntax.tokens.iter().map(Token::is_comment).collect(),
        }
    }

    fn remaining_tokens(mut self) -> impl Iterator<Item = &'s Token<'s>> {
        self.remove_trailing_separators();

        for index in 0..self.syntax.nodes.len() {
            self.remove_parentheses(index);
        }
        for index in 0..self.syntax.nodes.len() {
            if self.node(index).kind.is_statement() {
                self.separate_statement(index);
            }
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

    fn remove_parentheses(&mut self, index: usize) {
        let is_removable = match self.node(index).kind {
            NodeKind::RedundantGroup => true,
            NodeKind::Call => self.takes_bare_argument(index),
            _ => false,
        };

        if is_removable
            && let Some(token) = self.token_before(self.node(index).offset)
            && self.text(token) == "("
        {
            self.is_removed[token] = true;
            self.is_removed[self.closing_parentheses[token]] = true;
        }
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
            self.node(unwrapped(&self.syntax.nodes, argument)).kind,
            NodeKind::Table | NodeKind::String
        )
    }

    /// Keeps a semicolon only where the next statement would otherwise
    /// call the end of this one:
    ///
    /// ```lua
    /// local first = second;
    /// (third or fourth)()
    /// ```
    fn separate_statement(&mut self, index: usize) {
        let Some(last) = self.token_before(self.node(index).offset) else {
            return;
        };
        let is_needed =
            self.text_after(last) == "(" && self.ends_with_callable(index);

        if self.text(last) == ";" && !is_needed {
            self.is_removed[last] = true;
        }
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
        (token + 1..self.is_removed.len())
            .find(|next| !self.is_removed[*next])
            .map_or("", |next| self.text(next))
    }

    fn token_before(&self, offset: u32) -> Option<usize> {
        let end = self
            .syntax
            .tokens
            .partition_point(|token| token.start < offset as usize);

        (0..end).rev().find(|token| !self.is_removed[*token])
    }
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
