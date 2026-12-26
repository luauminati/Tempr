use crate::{
    Error, literals, minify,
    parser::{Detail, NONE, Node, NodeKind, Parsed, RawToken, TokenKind},
};
use std::{
    borrow::Cow,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

pub struct Token<'a> {
    pub text: Cow<'a, str>,
    pub kind: TokenKind,
    pub binding: Binding,
    pub start: usize,
    pub starts_line: bool,
    pub follows_blank_line: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    None,
    /// Also a local whose name must stay, such as an exported one.
    Global,
    Local(usize),
}

impl Token<'_> {
    pub fn inserted(text: &'static str, start: usize) -> Self {
        Self {
            text: Cow::Borrowed(text),
            kind: TokenKind::Code,
            binding: Binding::None,
            start,
            starts_line: false,
            follows_blank_line: false,
        }
    }

    pub fn local(&self) -> Option<usize> {
        match self.binding {
            Binding::Local(local) => Some(local),
            _ => None,
        }
    }

    pub fn is_comment(&self) -> bool {
        self.kind != TokenKind::Code
    }

    fn is_significant(&self) -> bool {
        !self.is_comment()
            && !matches!(&*self.text, "(" | ")" | "," | ";" | "|" | "&")
    }
}

pub struct Local {
    pub visible_from: usize,
    pub visible_until: usize,
}

pub struct TypeSpan {
    pub start: usize,
    pub end: usize,
    pub cast_start: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Parentheses {
    Meaningful,
    All,
}

pub struct Syntax<'a> {
    pub source: &'a str,
    pub tokens: Vec<Token<'a>>,
    pub nodes: Vec<Node>,
    pub locals: Vec<Local>,
    pub types: Vec<TypeSpan>,
}

impl<'a> Syntax<'a> {
    pub fn for_formatting(source: &'a str) -> Result<Self, Error> {
        Self::parse(source, Detail::Syntax, literals::normalize)
    }

    pub fn for_minifying(source: &'a str) -> Result<Self, Error> {
        Self::parse(source, Detail::Scopes, minify::shorten_literal)
    }

    pub fn for_removing_types(source: &'a str) -> Result<Self, Error> {
        Self::parse(source, Detail::Scopes, literals::normalize)
    }

    fn parse(
        source: &'a str,
        detail: Detail,
        spell_literal: fn(&str) -> Cow<'_, str>,
    ) -> Result<Self, Error> {
        reject_nul(source)?;
        let parsed = Parsed::new(source, detail)?;
        let mut tokens = read_tokens(source, parsed.tokens(), spell_literal);
        bind_names(&mut tokens, &parsed);

        Ok(Self {
            source,
            tokens,
            nodes: parsed.nodes().to_vec(),
            locals: read_locals(&parsed),
            types: read_types(&parsed),
        })
    }

    /// The whitespace before the first token of a line.
    pub fn indentation(&self, token: &Token<'_>) -> &'a str {
        let before = &self.source[..token.start.min(self.source.len())];
        let code = before.trim_end_matches([' ', '\t']);
        &before[code.len()..]
    }

    pub fn is_same_program(
        &self,
        other: &Self,
        parentheses: Parentheses,
    ) -> bool {
        self.significant_nodes(parentheses)
            .eq(other.significant_nodes(parentheses))
            && self.significant_tokens().eq(other.significant_tokens())
    }

    pub fn has_same_comments(&self, other: &Self) -> bool {
        self.comments_hash() == other.comments_hash()
    }

    fn significant_nodes(
        &self,
        parentheses: Parentheses,
    ) -> impl Iterator<Item = (NodeKind, i32, u32)> {
        let significant = move |node: &Node| match (node.kind, parentheses) {
            (NodeKind::RedundantGroup, Parentheses::Meaningful) => None,
            (NodeKind::Group | NodeKind::RedundantGroup, Parentheses::All) => {
                Some((NodeKind::Group, 0))
            }
            (kind, _) => Some((kind, node.value)),
        };

        let mut counts = Vec::with_capacity(self.nodes.len() + 1);
        let mut count = 0;

        for node in &self.nodes {
            counts.push(count);
            count += u32::from(significant(node).is_some());
        }
        counts.push(count);

        self.nodes
            .iter()
            .enumerate()
            .filter_map(move |(index, node)| {
                let (kind, value) = significant(node)?;
                let size = counts[node.end as usize] - counts[index];
                Some((kind, value, size))
            })
    }

    /// Locals count as the same if their first uses are at the same place,
    /// whatever their names are.
    fn significant_tokens(&self) -> impl Iterator<Item = Word<'_>> {
        let mut numbers = HashMap::new();

        self.tokens
            .iter()
            .filter(|token| token.is_significant())
            .map(move |token| match token.binding {
                Binding::Local(local) => {
                    let next = numbers.len();
                    Word::Local(*numbers.entry(local).or_insert(next))
                }
                _ => Word::Text(&token.text),
            })
    }

    fn comments_hash(&self) -> u64 {
        self.tokens
            .iter()
            .filter(|token| token.is_comment())
            .map(|token| {
                let mut hasher = DefaultHasher::new();
                token.text.hash(&mut hasher);
                hasher.finish()
            })
            .fold(0, u64::wrapping_add)
    }
}

#[derive(PartialEq, Eq)]
enum Word<'a> {
    Text(&'a str),
    Local(usize),
}

fn read_tokens<'a>(
    source: &'a str,
    raw: &[RawToken],
    spell_literal: fn(&str) -> Cow<'_, str>,
) -> Vec<Token<'a>> {
    let mut previous_end = 0;

    raw.iter()
        .map(|token| {
            let start = token.start as usize;
            let end = token.end as usize;
            let text = &source[start..end];
            let gap = &source.as_bytes()[previous_end..start];
            let mut newlines = gap.iter().filter(|byte| **byte == b'\n');
            let is_first = previous_end == 0;
            previous_end = end;

            Token {
                text: match token.kind {
                    TokenKind::Code => spell_literal(text),
                    TokenKind::LineComment => Cow::Borrowed(text.trim_end()),
                    TokenKind::BlockComment => Cow::Borrowed(text),
                },
                kind: token.kind,
                binding: Binding::None,
                start,
                starts_line: newlines.next().is_some() || is_first,
                follows_blank_line: newlines.next().is_some(),
            }
        })
        .collect()
}

fn bind_names(tokens: &mut [Token<'_>], parsed: &Parsed) {
    for name in parsed.names() {
        let offset = name.offset as usize;

        if let Ok(index) =
            tokens.binary_search_by_key(&offset, |token| token.start)
        {
            tokens[index].binding = match name.local {
                NONE => Binding::Global,
                local => Binding::Local(local as usize),
            };
        }
    }
}

fn read_locals(parsed: &Parsed) -> Vec<Local> {
    parsed
        .locals()
        .iter()
        .map(|local| Local {
            visible_from: local.visible_from as usize,
            visible_until: local.visible_until as usize,
        })
        .collect()
}

fn read_types(parsed: &Parsed) -> Vec<TypeSpan> {
    parsed
        .types()
        .iter()
        .map(|span| TypeSpan {
            start: span.start as usize,
            end: span.end as usize,
            cast_start: (span.cast_start != NONE)
                .then_some(span.cast_start as usize),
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
