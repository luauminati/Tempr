mod names;
mod strings;
mod tokens;

use crate::{
    Error, MinifyOptions,
    parser::{Node, NodeKind},
    syntax::{Parentheses, Syntax, Token},
    types,
};
use std::iter;
use tokens::must_separate;

pub use strings::shorten as shorten_literal;

pub fn minify(code: &str, options: MinifyOptions) -> Result<String, Error> {
    if options.remove_types {
        let mut syntax = Syntax::for_minifying(code)?;
        types::remove(&mut syntax)?;

        let untyped = render_checked(&syntax, Parentheses::All)?;
        return minify_values(&untyped, options);
    }

    minify_values(code, options)
}

fn minify_values(code: &str, options: MinifyOptions) -> Result<String, Error> {
    let mut syntax = Syntax::for_minifying(code)?;

    if let Some(mode) = options.rename_locals {
        names::rename(&mut syntax, mode);
    }
    find_redundant_groups(&mut syntax.nodes);

    render_checked(&syntax, Parentheses::Meaningful)
}

fn render_checked(
    syntax: &Syntax<'_>,
    parentheses: Parentheses,
) -> Result<String, Error> {
    let output = render(syntax);
    let result =
        Syntax::for_minifying(&output).map_err(|_| Error::ChangedSyntax)?;

    if result.is_same_program(syntax, parentheses) {
        Ok(output)
    } else {
        Err(Error::ChangedSyntax)
    }
}

fn find_redundant_groups(nodes: &mut [Node]) {
    for index in (0..nodes.len()).rev() {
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
    let edits = Minifier::new(syntax).edits();
    let mut output = String::with_capacity(syntax.source.len());
    let mut previous = "";

    for (token, edit) in syntax.tokens.iter().zip(edits) {
        if edit == Edit::Remove {
            continue;
        }
        if must_separate(previous, &token.text) {
            output.push(' ');
        }
        output.push_str(&token.text);
        previous = &token.text;

        if edit == Edit::AddSemicolon {
            output.push(';');
            previous = ";";
        }
    }

    output
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    Keep,
    Remove,
    AddSemicolon,
}

struct Minifier<'s> {
    syntax: &'s Syntax<'s>,
    closing_parentheses: Vec<usize>,
    edits: Vec<Edit>,
}

impl<'s> Minifier<'s> {
    fn new(syntax: &'s Syntax<'s>) -> Self {
        let edit = |token: &Token<'_>| match token.is_comment() {
            true => Edit::Remove,
            false => Edit::Keep,
        };

        Self {
            syntax,
            closing_parentheses: closing_parentheses(&syntax.tokens),
            edits: syntax.tokens.iter().map(edit).collect(),
        }
    }

    fn edits(mut self) -> Vec<Edit> {
        self.remove_trailing_separators();

        for index in 0..self.syntax.nodes.len() {
            self.remove_parentheses(index);
        }
        for index in 0..self.syntax.nodes.len() {
            if self.node(index).kind.is_statement() {
                self.separate_statement(index);
            }
        }

        self.edits
    }

    fn remove_trailing_separators(&mut self) {
        for index in 0..self.syntax.tokens.len() {
            if matches!(self.text(index), "," | ";")
                && self.text_after(index) == "}"
            {
                self.edits[index] = Edit::Remove;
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
            self.edits[token] = Edit::Remove;
            self.edits[self.closing_parentheses[token]] = Edit::Remove;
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

    /// Keeps or adds a semicolon only where the next statement would otherwise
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

        self.edits[last] = match (self.text(last), is_needed) {
            (";", false) => Edit::Remove,
            (";", true) | (_, false) => Edit::Keep,
            (_, true) => Edit::AddSemicolon,
        };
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
        (token + 1..self.edits.len())
            .find(|next| self.edits[*next] != Edit::Remove)
            .map_or("", |next| self.text(next))
    }

    fn token_before(&self, offset: u32) -> Option<usize> {
        let end = self
            .syntax
            .tokens
            .partition_point(|token| token.start < offset as usize);

        (0..end)
            .rev()
            .find(|token| self.edits[*token] != Edit::Remove)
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
