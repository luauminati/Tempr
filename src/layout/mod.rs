mod blocks;
mod calls;
mod containers;
mod expressions;
mod functions;
mod lists;
mod statements;
mod tokens;
mod types;

use crate::{
    Options,
    document::{DocId, Document},
    printer::Printer,
    syntax::{Syntax, Token},
};
use luau_parser::flat::{Node, NodeKind, TokenKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    First,
    /// Only comments can still move in formatted code, so statements without
    /// any are copied.
    Again,
}

pub fn render(syntax: &Syntax<'_>, options: Options, pass: Pass) -> String {
    let mut printer = Printer::new(options, syntax.source.len());
    let mut layout = Layout {
        syntax,
        pass,
        position: 0,
        document: Document::with_capacity(syntax.tokens.len()),
    };
    layout.root(&mut printer);

    if printer.has_moved_copies() {
        return render(syntax, options, Pass::First);
    }
    printer.finish()
}

struct Layout<'s> {
    syntax: &'s Syntax<'s>,
    pass: Pass,
    position: usize,
    document: Document<'s>,
}

#[derive(Clone, Copy)]
struct Children {
    next: usize,
    end: usize,
}

impl Children {
    fn is_empty(self) -> bool {
        self.next == self.end
    }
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
        if children.is_empty() {
            return None;
        }

        let child = children.next;
        children.next = self.node(child).end as usize;
        Some(child)
    }

    fn next_kind(&self, children: Children) -> Option<NodeKind> {
        (!children.is_empty()).then(|| self.kind(children.next))
    }

    fn only_child(&self, mut children: Children) -> Option<usize> {
        self.next_child(&mut children)
            .filter(|_| children.is_empty())
    }

    fn child(&self, children: &mut Children) -> usize {
        self.next_child(children)
            .expect("the shim emits every operand")
    }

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
