use crate::{
    Error,
    parser::{Node, NodeKind, Parsed, RawToken, TokenKind},
};
use std::ops::Range;

pub struct Token<'a> {
    pub text: &'a str,
    pub kind: TokenKind,
    pub follows_newline: bool,
}

impl Token<'_> {
    pub fn is_comment(&self) -> bool {
        self.kind != TokenKind::Code
    }
}

impl PartialEq for Token<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.text == other.text
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Plain,
    Assignment,
    Unary,
    Binary,
    Method,
    Angle,
    Conditional(usize),
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Mark {
    pub role: Role,
    pub starts_line: bool,
    pub indent: i32,
    pub close: Option<usize>,
}

#[derive(PartialEq, Eq)]
pub struct Conditional {
    pub condition: Range<usize>,
    pub consequence: Range<usize>,
    pub alternative: Range<usize>,
}

#[derive(PartialEq)]
pub struct Syntax<'a> {
    pub tokens: Vec<Token<'a>>,
    pub marks: Vec<Mark>,
    pub conditionals: Vec<Conditional>,
}

impl<'a> Syntax<'a> {
    pub fn parse(source: &'a str) -> Result<Self, Error> {
        reject_nul(source)?;

        let parsed = Parsed::new(source)?;
        let raw_tokens = parsed.tokens();
        let mut syntax = Self {
            tokens: read_tokens(source, raw_tokens),
            marks: vec![Mark::default(); raw_tokens.len()],
            conditionals: Vec::new(),
        };

        syntax.mark_nodes(parsed.nodes(), raw_tokens);
        syntax.mark_attributes();
        syntax.mark_brackets();

        Ok(syntax)
    }

    fn mark_nodes(&mut self, nodes: &[Node], raw_tokens: &[RawToken]) {
        let index_at =
            |offset| raw_tokens.partition_point(|token| token.start < offset);
        let range = |node: &Node| index_at(node.start)..index_at(node.end);

        for (position, node) in nodes.iter().enumerate() {
            let start = index_at(node.start);

            match node.kind {
                NodeKind::Statement => self.marks[start].starts_line = true,
                NodeKind::Body => self.indent(range(node)),
                NodeKind::DoBlock => {
                    self.indent(start + 1..index_at(node.end) - 1);
                }
                NodeKind::Assignment => {
                    let operator = self.code_before(start);
                    self.marks[operator].role = Role::Assignment;
                }
                NodeKind::Unary => self.marks[start].role = Role::Unary,
                NodeKind::Binary => {
                    let operator = self.code_from(start);
                    self.marks[operator].role = Role::Binary;
                }
                NodeKind::Method => self.marks[start].role = Role::Method,
                NodeKind::Conditional => {
                    self.marks[start].role =
                        Role::Conditional(self.conditionals.len());
                    self.conditionals.push(Conditional {
                        condition: range(&nodes[position + 1]),
                        consequence: range(&nodes[position + 2]),
                        alternative: range(&nodes[position + 3]),
                    });
                }
                NodeKind::Condition
                | NodeKind::Consequence
                | NodeKind::Alternative => {}
            }
        }
    }

    fn mark_attributes(&mut self) {
        let mut in_list = false;

        for index in 0..self.tokens.len() {
            let text = self.tokens[index].text;

            if text.starts_with('@') {
                self.marks[index].starts_line = true;
                in_list = text == "@[";
            }

            let ends_attribute = if in_list {
                text == "]"
            } else {
                text.starts_with('@')
            };

            if ends_attribute {
                in_list = false;
                self.marks[index + 1].starts_line = true;
            }
        }
    }

    fn mark_brackets(&mut self) {
        let mut open = Vec::<OpenBracket>::new();
        let mut commas = Vec::new();
        let mut scope = 0;
        let mut line_starts = 0;
        let mut last_line_comment = 0;

        for index in 0..self.tokens.len() {
            let token = &self.tokens[index];
            let mark = &mut self.marks[index];
            let previous_line_starts = line_starts;
            scope += mark.indent;
            line_starts += usize::from(mark.starts_line);

            if matches!(token.text, "<" | ">") && mark.role == Role::Plain {
                mark.role = Role::Angle;
            }

            if let Some(close) = closing_bracket(token.text, mark.role) {
                open.push(OpenBracket {
                    index,
                    close,
                    first_comma: commas.len(),
                    scope,
                    line_starts,
                });
            } else if token.kind == TokenKind::LineComment {
                last_line_comment = index;
            } else if token.text == "," {
                if open.last().is_some_and(|bracket| bracket.scope == scope) {
                    commas.push(index);
                }
            } else if let Some(bracket) =
                open.pop_if(|bracket| bracket.close == token.text)
            {
                self.marks[bracket.index].close = Some(index);

                let holds_lines = previous_line_starts > bracket.line_starts
                    || last_line_comment > bracket.index;
                let is_list =
                    commas.len() > bracket.first_comma || bracket.close == "}";

                if holds_lines && is_list {
                    let items = &commas[bracket.first_comma..];
                    self.expand(bracket.index + 1..index, items);
                }
                commas.truncate(bracket.first_comma);
            }
        }
    }

    fn expand(&mut self, items: Range<usize>, commas: &[usize]) {
        for comma in commas {
            let next = self.code_from(comma + 1);

            if next < items.end {
                self.marks[next].starts_line = true;
            }
        }

        self.indent(items);
    }

    fn indent(&mut self, range: Range<usize>) {
        self.marks[range.start].starts_line = true;
        self.marks[range.start].indent += 1;
        self.marks[range.end].starts_line = true;
        self.marks[range.end].indent -= 1;
    }

    fn code_from(&self, mut index: usize) -> usize {
        while self.tokens[index].is_comment() {
            index += 1;
        }
        index
    }

    fn code_before(&self, mut index: usize) -> usize {
        index -= 1;

        while self.tokens[index].is_comment() {
            index -= 1;
        }
        index
    }
}

struct OpenBracket {
    index: usize,
    close: &'static str,
    first_comma: usize,
    scope: i32,
    line_starts: usize,
}

fn closing_bracket(text: &str, role: Role) -> Option<&'static str> {
    match text {
        "(" => Some(")"),
        "[" | "@[" => Some("]"),
        "{" => Some("}"),
        "<" if role == Role::Angle => Some(">"),
        _ => None,
    }
}

fn read_tokens<'a>(source: &'a str, raw: &[RawToken]) -> Vec<Token<'a>> {
    let mut previous_end = 0;

    raw.iter()
        .map(|token| {
            let start = token.start as usize;
            let end = token.end as usize;
            let gap = &source[previous_end..start];
            previous_end = end;

            Token {
                text: &source[start..end],
                kind: token.kind,
                follows_newline: gap.contains('\n'),
            }
        })
        .collect()
}

/// The official lexer takes NUL for the end of the source, which would drop
/// everything after it.
fn reject_nul(source: &str) -> Result<(), Error> {
    let Some(offset) = source.find('\0') else {
        return Ok(());
    };

    let before = &source[..offset];
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);

    Err(Error::Syntax {
        line: before.matches('\n').count() as u32 + 1,
        column: (offset - line_start) as u32 + 1,
        message: "unexpected NUL byte".to_owned(),
    })
}
