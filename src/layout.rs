use crate::{
    Options,
    document::{DocId, Document},
    parser::TokenKind,
    printer::Printer,
    spacing,
    syntax::{Conditional, Role, Syntax},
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
        if self.is_header(&range) {
            return self.header(range);
        }
        if let Some(operator) = self.multiple_assignment(range.clone()) {
            return self.assignment(range, operator);
        }

        self.sequence(range, DocId::INDENTED_LINE)
    }

    fn is_header(&self, range: &Range<usize>) -> bool {
        range.len() >= 3
            && matches!(self.text(range.start), "if" | "elseif" | "while")
            && matches!(self.text(range.end - 1), "then" | "do")
    }

    fn header(&mut self, range: Range<usize>) -> DocId {
        let condition =
            self.sequence(range.start + 1..range.end - 1, DocId::LINE);
        let head = self.token(range.start);
        let tail = self.token(range.end - 1);

        let body = self.document.concat([DocId::HARD_LINE, condition]);
        let body = self.document.indent(body);
        let broken = self.document.concat([head, body, DocId::HARD_LINE, tail]);
        let flat = self.document.concat([
            head,
            DocId::SPACE,
            condition,
            DocId::SPACE,
            tail,
        ]);

        let header = self.document.if_broken(broken, flat);
        self.document.group(header)
    }

    fn multiple_assignment(&self, range: Range<usize>) -> Option<usize> {
        let operator = range
            .clone()
            .find(|index| self.syntax.marks[*index].role == Role::Assignment)?;
        let mut depth = 0;

        for index in range.clone() {
            let is_angle = self.syntax.marks[index].role == Role::Angle;

            match self.text(index) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                "<" if is_angle => depth += 1,
                ">" if is_angle => depth -= 1,
                "," if depth == 0 && operator + 1 < range.end => {
                    return Some(operator);
                }
                _ => {}
            }
        }

        None
    }

    fn assignment(&mut self, range: Range<usize>, operator: usize) -> DocId {
        let targets = self.sequence(range.start..operator + 1, DocId::LINE);
        let values = self.sequence(operator + 1..range.end, DocId::LINE);

        let body = self.document.concat([DocId::LINE, values]);
        let body = self.document.indent(body);
        let assignment = self.document.concat([targets, body]);
        self.document.group(assignment)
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

        if let Role::Conditional(conditional) = mark.role
            && let Some(element) = self.conditional(index, conditional, end)
        {
            return element;
        }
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

    fn conditional(
        &mut self,
        start: usize,
        first: usize,
        end: usize,
    ) -> Option<(DocId, usize)> {
        let clauses = self.clauses(start, first, end)?;
        let last = clauses.last()?;

        let head = self.token(start);
        let condition =
            self.sequence(clauses[0].condition.clone(), DocId::LINE);
        let branches = self.document.start_sequence();

        for (position, clause) in clauses.iter().enumerate() {
            let mut branch =
                self.branch(clause.condition.end, &clause.consequence);

            if position > 0 {
                let test =
                    self.branch(clause.condition.start - 1, &clause.condition);
                branch = self.document.concat([test, DocId::SPACE, branch]);
            }
            self.push_branch(branch);
        }

        let alternative =
            self.branch(last.alternative.start - 1, &last.alternative);
        self.push_branch(alternative);

        let branches = self.document.finish_sequence(branches);
        let branches = self.document.indent(branches);
        let conditional =
            self.document
                .concat([head, DocId::SPACE, condition, branches]);

        Some((self.document.group(conditional), last.alternative.end))
    }

    fn branch(&mut self, keyword: usize, operand: &Range<usize>) -> DocId {
        let keyword = self.token(keyword);
        let operand = self.sequence(operand.clone(), DocId::LINE);
        self.document.concat([keyword, DocId::SPACE, operand])
    }

    fn push_branch(&mut self, branch: DocId) {
        let branch = self.document.group(branch);
        self.document.push(DocId::LINE);
        self.document.push(branch);
    }

    fn clauses(
        &self,
        mut start: usize,
        first: usize,
        end: usize,
    ) -> Option<Vec<&'s Conditional>> {
        let mut clause = &self.syntax.conditionals[first];
        let mut clauses = Vec::new();

        loop {
            let alternative = clause.alternative.start;

            if clause.condition.start != start + 1
                || clause.consequence.start != clause.condition.end + 1
                || clause.alternative.end > end
            {
                return None;
            }
            clauses.push(clause);

            match self.syntax.marks[alternative].role {
                Role::Conditional(next)
                    if alternative == clause.consequence.end =>
                {
                    start = alternative;
                    clause = &self.syntax.conditionals[next];
                }
                _ if alternative == clause.consequence.end + 1 => {
                    return Some(clauses);
                }
                _ => return None,
            }
        }
    }

    fn text(&self, index: usize) -> &'a str {
        self.syntax.tokens[index].text
    }

    fn token(&mut self, index: usize) -> DocId {
        self.document.text(self.text(index))
    }
}
