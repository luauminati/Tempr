mod calls;
mod expressions;
mod lists;
mod statements;
mod types;

use crate::{
    Options,
    document::{DocId, Document},
    parser::{Node, NodeKind, TokenKind},
    printer::Printer,
    syntax::{Syntax, Token},
};

pub fn render(
    syntax: &Syntax<'_>,
    options: Options,
    capacity: usize,
) -> String {
    let mut printer = Printer::new(options, capacity);
    let mut layout = Layout {
        syntax,
        position: 0,
        document: Document::new(),
    };

    layout.root(&mut printer);
    printer.finish()
}

struct Layout<'s> {
    syntax: &'s Syntax<'s>,
    position: usize,
    document: Document<'s>,
}

#[derive(Clone, Copy)]
struct Children {
    next: usize,
    end: usize,
}

impl<'s> Layout<'s> {
    fn node(&self, index: usize) -> &'s Node {
        &self.syntax.nodes[index]
    }

    fn kind(&self, index: usize) -> NodeKind {
        self.node(index).kind
    }

    fn unwrapped(&self, mut index: usize) -> usize {
        while self.kind(index) == NodeKind::RedundantGroup {
            index += 1;
        }
        index
    }

    fn children(&self, index: usize) -> Children {
        Children {
            next: index + 1,
            end: self.node(index).end as usize,
        }
    }

    fn next_child(&self, children: &mut Children) -> Option<usize> {
        if children.next == children.end {
            return None;
        }

        let child = children.next;
        children.next = self.node(child).end as usize;
        Some(child)
    }

    fn next_kind(&self, children: Children) -> Option<NodeKind> {
        (children.next != children.end).then(|| self.kind(children.next))
    }

    fn child(&self, children: &mut Children) -> usize {
        self.next_child(children)
            .expect("the shim emits every operand")
    }
}

impl<'s> Layout<'s> {
    fn build(&mut self, content: impl FnOnce(&mut Self)) -> DocId {
        let start = self.document.start_sequence();
        content(self);
        self.document.finish_sequence(start)
    }

    fn push(&mut self, item: DocId) {
        self.document.push(item);
    }

    fn group(&mut self, content: impl FnOnce(&mut Self)) {
        let content = self.build(content);
        let group = self.document.group(content);
        self.push(group);
    }

    fn indent(&mut self, content: impl FnOnce(&mut Self)) {
        let content = self.build(content);
        let indented = self.document.indent(content);
        self.push(indented);
    }

    fn insert(&mut self, text: &'static str) {
        let text = self.document.text(text);
        self.push(text);
    }

    fn separate(&mut self, separator: DocId) {
        self.trailing_comments();
        self.push(separator);
    }

    fn space(&mut self) {
        self.separate(DocId::SPACE);
    }
}

impl<'s> Layout<'s> {
    fn token_at(&self, position: usize) -> Option<&'s Token<'s>> {
        self.syntax.tokens.get(position)
    }

    fn peek(&self) -> &'s str {
        self.peek_past(0)
    }

    fn peek_past(&self, count: usize) -> &'s str {
        self.syntax.tokens[self.position..]
            .iter()
            .filter(|token| !token.is_comment())
            .nth(count)
            .map_or("", |token| &token.text)
    }

    fn token(&mut self) {
        self.leading_comments();

        if let Some(token) = self.token_at(self.position) {
            let text = self.document.text(&token.text);
            self.push(text);
            self.position += 1;
        }
    }

    fn word(&mut self) {
        self.token();
        self.space();
    }

    fn skip(&mut self) {
        self.leading_comments();
        self.position += 1;
    }

    fn take(&mut self, text: &str) -> bool {
        let is_next = self.peek() == text;

        if is_next {
            self.token();
        }
        is_next
    }

    fn trailing_comments(&mut self) {
        while let Some(token) = self.token_at(self.position)
            && !token.starts_line
            && self.ends_line(self.position)
        {
            let comment = self.document.comment(&token.text);
            self.push(comment);
            self.position += 1;
        }
    }

    fn ends_line(&self, position: usize) -> bool {
        self.syntax.tokens[position..]
            .iter()
            .enumerate()
            .take_while(|(index, token)| *index == 0 || !token.starts_line)
            .all(|(_, token)| token.is_comment())
    }

    fn leading_comments(&mut self) {
        self.trailing_comments();

        while let Some(token) = self.token_at(self.position)
            && token.is_comment()
        {
            if self.has_own_line(self.position) {
                self.own_line_comment();
                self.push(DocId::FRESH_LINE);
            } else {
                self.inline_comment();
            }
        }
    }

    fn has_own_line(&self, position: usize) -> bool {
        self.syntax.tokens[position].starts_line && self.ends_line(position)
    }

    fn own_line_comment(&mut self) {
        let comment = &self.syntax.tokens[self.position];
        self.push(DocId::FRESH_LINE);

        if comment.kind == TokenKind::LineComment {
            self.push(DocId::BREAK);
        }

        let comment = self.document.text(&comment.text);
        self.push(comment);
        self.position += 1;
    }

    fn inline_comment(&mut self) {
        let comment = &self.syntax.tokens[self.position];
        let comment = self.document.text(&comment.text);
        let is_before_operand = !matches!(
            self.peek(),
            ")" | "]" | "}" | "," | ";" | "." | ":" | "(" | "?"
        );

        if is_before_operand {
            self.push(comment);
            self.push(DocId::SPACE);
        } else {
            self.push(DocId::SPACE);
            self.push(comment);
        }
        self.position += 1;
    }

    fn final_comments(&mut self) {
        self.trailing_comments();

        while let Some(token) = self.token_at(self.position)
            && token.is_comment()
            && self.has_own_line(self.position)
        {
            self.blank_line();
            self.own_line_comment();
        }
    }

    fn blank_line(&mut self) {
        self.trailing_comments();

        if self
            .token_at(self.position)
            .is_some_and(|token| token.follows_blank_line)
        {
            self.push(DocId::BLANK_LINE);
        }
    }

    fn verbatim(&mut self, index: usize) {
        self.leading_comments();

        let Some(first) = self.token_at(self.position) else {
            return;
        };
        let end = self.node(index).value as usize;
        let text = self.document.text(&self.syntax.source[first.start..end]);
        self.push(text);

        self.position = self
            .syntax
            .tokens
            .partition_point(|token| token.start < end);
    }
}
