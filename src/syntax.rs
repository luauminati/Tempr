use crate::{
    Error, literals, minify,
    parser::{Node, NodeKind, Parsed, RawToken, TokenKind},
};
use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
};

pub struct Token<'a> {
    pub text: Cow<'a, str>,
    pub kind: TokenKind,
    pub start: usize,
    pub starts_line: bool,
    pub follows_blank_line: bool,
}

impl Token<'_> {
    pub fn is_comment(&self) -> bool {
        self.kind != TokenKind::Code
    }

    fn is_significant(&self) -> bool {
        !self.is_comment()
            && !matches!(&*self.text, "(" | ")" | "," | ";" | "|" | "&")
    }
}

pub struct Syntax<'a> {
    pub source: &'a str,
    pub tokens: Vec<Token<'a>>,
    pub nodes: Vec<Node>,
}

impl<'a> Syntax<'a> {
    pub fn for_formatting(source: &'a str) -> Result<Self, Error> {
        Self::parse(source, literals::normalize)
    }

    pub fn for_minifying(source: &'a str) -> Result<Self, Error> {
        Self::parse(source, minify::shorten_literal)
    }

    fn parse(
        source: &'a str,
        spell_literal: fn(&str) -> Cow<'_, str>,
    ) -> Result<Self, Error> {
        reject_nul(source)?;
        let parsed = Parsed::new(source)?;

        Ok(Self {
            source,
            tokens: read_tokens(source, parsed.tokens(), spell_literal),
            nodes: parsed.nodes().to_vec(),
        })
    }

    pub fn is_same_program(&self, other: &Self) -> bool {
        self.significant_nodes().eq(other.significant_nodes())
            && self.significant_tokens().eq(other.significant_tokens())
    }

    pub fn has_same_comments(&self, other: &Self) -> bool {
        self.comments_hash() == other.comments_hash()
    }

    fn significant_nodes(&self) -> impl Iterator<Item = (NodeKind, i32, u32)> {
        let is_significant =
            |node: &Node| node.kind != NodeKind::RedundantGroup;
        let mut counts = Vec::with_capacity(self.nodes.len() + 1);
        let mut count = 0;

        for node in &self.nodes {
            counts.push(count);
            count += u32::from(is_significant(node));
        }
        counts.push(count);

        self.nodes
            .iter()
            .enumerate()
            .filter(move |(_, node)| is_significant(node))
            .map(move |(index, node)| {
                let size = counts[node.end as usize] - counts[index];
                (node.kind, node.value, size)
            })
    }

    fn significant_tokens(&self) -> impl Iterator<Item = &str> {
        self.tokens
            .iter()
            .filter(|token| token.is_significant())
            .map(|token| &*token.text)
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
                start,
                starts_line: newlines.next().is_some() || is_first,
                follows_blank_line: newlines.next().is_some(),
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
