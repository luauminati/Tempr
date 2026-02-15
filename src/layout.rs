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
        self.sequence(range, DocId::INDENTED_LINE)
    }

    fn sequence(&mut self, range: Range<usize>, after_comma: DocId) -> DocId {
        let sequence = self.document.start_sequence();
        let mut index = range.start;

        while index < range.end {
            if index > range.start {
                self.push_separator(index, after_comma);
            }

            let (element, next) = self.element(index, range.end);
            self.document.push(element);
            index = next;
        }

        let content = self.document.finish_sequence(sequence);
        self.document.group(content)
    }

    fn push_separator(&mut self, index: usize, after_comma: DocId) {
        let left = (
            &self.syntax.tokens[index - 1],
            &self.syntax.marks[index - 1],
        );
        let right = (&self.syntax.tokens[index], &self.syntax.marks[index]);

        if spacing::can_wrap(left.0, right.0, right.1) {
            self.document.push(if left.0.text == "," {
                after_comma
            } else {
                DocId::INDENTED_LINE
            });
        } else if spacing::needs_space(left, right) {
            self.document.push(DocId::SPACE);
        }
    }

    fn element(&mut self, index: usize, end: usize) -> (DocId, usize) {
        let mark = &self.syntax.marks[index];

        if let Some(close) = mark.close
            && close < end
        {
            return (self.brackets(index, close), close + 1);
        }

        (self.token(index), index + 1)
    }

    fn brackets(&mut self, open: usize, close: usize) -> DocId {
        let before = self.token(open);
        let after = self.token(close);

        if open + 1 == close {
            return self.document.concat([before, after]);
        }

        let line = match self.text(open) {
            "{" => DocId::LINE,
            _ => DocId::SOFT_LINE,
        };
        let content = self.sequence(open + 1..close, DocId::LINE);
        let body = self.document.concat([line, content]);
        let body = self.document.indent(body);
        let brackets = self.document.concat([before, body, line, after]);
        self.document.group(brackets)
    }

    fn text(&self, index: usize) -> &'a str {
        self.syntax.tokens[index].text
    }

    fn token(&mut self, index: usize) -> DocId {
        self.document.text(self.text(index))
    }
}
