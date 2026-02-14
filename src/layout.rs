use crate::{
    Options,
    document::{DocId, Document},
    parser::TokenKind,
    printer::Printer,
    spacing,
    syntax::Syntax,
};
use std::ops::Range;

pub fn render(
    syntax: &Syntax<'_>,
    options: Options,
    capacity: usize,
) -> String {
    let mut printer = Printer::new(options, capacity);
    let mut layout = Layout {
        syntax,
        document: Document::new(),
    };
    let mut depth = 0u32;
    let mut start = 0;

    while start < syntax.tokens.len() {
        depth = depth.saturating_add_signed(syntax.marks[start].indent);
        let line_depth = depth;
        let mut end = start + 1;

        while end < syntax.tokens.len() && !starts_line(syntax, end) {
            depth = depth.saturating_add_signed(syntax.marks[end].indent);
            end += 1;
        }

        layout.document.clear();
        let line = layout.line(start..end);
        printer.print_line(&layout.document, line, line_depth);
        start = end;
    }

    printer.finish()
}

fn starts_line(syntax: &Syntax<'_>, index: usize) -> bool {
    let token = &syntax.tokens[index];

    syntax.marks[index].starts_line
        || token.is_comment() && token.follows_newline
        || syntax.tokens[index - 1].kind == TokenKind::LineComment
}

struct Layout<'a, 's> {
    syntax: &'s Syntax<'a>,
    document: Document<'a>,
}

impl<'a, 's> Layout<'a, 's> {
    fn line(&mut self, range: Range<usize>) -> DocId {
        let sequence = self.document.start_sequence();

        for index in range.clone() {
            if index > range.start && self.has_space_before(index) {
                self.document.push(DocId::SPACE);
            }

            let token = self.token(index);
            self.document.push(token);
        }

        self.document.finish_sequence(sequence)
    }

    fn has_space_before(&self, index: usize) -> bool {
        let token =
            |index| (&self.syntax.tokens[index], &self.syntax.marks[index]);
        spacing::needs_space(token(index - 1), token(index))
    }

    fn text(&self, index: usize) -> &'a str {
        self.syntax.tokens[index].text
    }

    fn token(&mut self, index: usize) -> DocId {
        self.document.text(self.text(index))
    }
}
