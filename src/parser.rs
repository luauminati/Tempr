use crate::Error;
use full_moon::{
    LuaVersion,
    ast::Ast,
    node::Node as _,
    tokenizer::{Token, TokenType},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Code,
    LineComment,
    BlockComment,
}

pub struct RawToken {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

pub struct Parsed {
    pub tokens: Vec<RawToken>,
}

impl Parsed {
    pub fn new(source: &str) -> Result<Self, Error> {
        let ast = full_moon::parse_fallible(source, LuaVersion::luau())
            .into_result()
            .map_err(|errors| syntax_error(&errors[0]))?;

        Ok(Self {
            tokens: read_tokens(&ast),
        })
    }
}

fn read_tokens(ast: &Ast) -> Vec<RawToken> {
    let mut tokens: Vec<_> = ast
        .nodes()
        .tokens()
        .chain([ast.eof()])
        .flat_map(|token| {
            token
                .leading_trivia()
                .chain([token.token()])
                .chain(token.trailing_trivia())
        })
        .filter_map(read_token)
        .collect();

    tokens.sort_unstable_by_key(|token| token.start);
    tokens
}

fn read_token(token: &Token) -> Option<RawToken> {
    let kind = match token.token_type() {
        TokenType::Eof | TokenType::Whitespace { .. } => return None,
        TokenType::SingleLineComment { .. } => TokenKind::LineComment,
        TokenType::MultiLineComment { .. } => TokenKind::BlockComment,
        _ => TokenKind::Code,
    };

    Some(RawToken {
        kind,
        start: token.start_position().bytes(),
        end: token.end_position().bytes(),
    })
}

fn syntax_error(error: &full_moon::Error) -> Error {
    let (start, _) = error.range();

    Error::Syntax {
        line: start.line() as u32,
        column: start.character() as u32,
        message: error.error_message().into_owned(),
    }
}
