use crate::Error;
use full_moon::{
    LuaVersion,
    ast::{self, Ast, Block, Expression},
    node::Node as _,
    tokenizer::{Position, Token, TokenType},
    visitors::Visitor,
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Statement,
    Body,
    Assignment,
    Unary,
    Binary,
    Method,
    Conditional,
    Condition,
    Consequence,
    Alternative,
}

pub struct Node {
    pub kind: NodeKind,
    pub start: usize,
    pub end: usize,
}

pub struct Parsed {
    pub tokens: Vec<RawToken>,
    pub nodes: Vec<Node>,
}

impl Parsed {
    pub fn new(source: &str) -> Result<Self, Error> {
        let ast = full_moon::parse_fallible(source, LuaVersion::luau())
            .into_result()
            .map_err(|errors| syntax_error(&errors[0]))?;

        let mut parsed = Self {
            tokens: read_tokens(&ast),
            nodes: Vec::new(),
        };
        parsed.visit_ast(&ast);
        Ok(parsed)
    }

    fn add(&mut self, kind: NodeKind, start: Position, end: Position) {
        self.nodes.push(Node {
            kind,
            start: start.bytes(),
            end: end.bytes(),
        });
    }

    fn add_at(&mut self, kind: NodeKind, node: &impl full_moon::node::Node) {
        if let Some((start, end)) = node.range() {
            self.add(kind, start, end);
        }
    }

    fn add_body(
        &mut self,
        opening: &impl full_moon::node::Node,
        closing: &impl full_moon::node::Node,
    ) {
        let start = opening
            .tokens()
            .filter_map(|token| token.end_position())
            .max();

        if let (Some(start), Some(end)) = (start, closing.start_position()) {
            self.add(NodeKind::Body, start, end);
        }
    }
}

impl Visitor for Parsed {
    fn visit_block(&mut self, block: &Block) {
        for statement in block.stmts() {
            self.add_at(NodeKind::Statement, statement);
        }
        if let Some(last) = block.last_stmt() {
            self.add_at(NodeKind::Statement, last);
        }
    }

    fn visit_do(&mut self, node: &ast::Do) {
        self.add_body(node.do_token(), node.end_token());
    }

    fn visit_while(&mut self, node: &ast::While) {
        self.add_body(node.do_token(), node.end_token());
    }

    fn visit_repeat(&mut self, node: &ast::Repeat) {
        self.add_body(node.repeat_token(), node.until_token());
    }

    fn visit_numeric_for(&mut self, node: &ast::NumericFor) {
        self.add_body(node.do_token(), node.end_token());
    }

    fn visit_generic_for(&mut self, node: &ast::GenericFor) {
        self.add_body(node.do_token(), node.end_token());
    }

    fn visit_if(&mut self, node: &ast::If) {
        let mut opening = node.then_token();

        for branch in node.else_if().into_iter().flatten() {
            self.add_body(opening, branch.else_if_token());
            opening = branch.then_token();
        }
        if let Some(keyword) = node.else_token() {
            self.add_body(opening, keyword);
            opening = keyword;
        }
        self.add_body(opening, node.end_token());
    }

    fn visit_function_body(&mut self, node: &ast::FunctionBody) {
        match node.return_type() {
            Some(result) => self.add_body(result, node.end_token()),
            None => {
                self.add_body(node.parameters_parentheses(), node.end_token());
            }
        }
    }

    fn visit_assignment(&mut self, node: &ast::Assignment) {
        self.add_at(NodeKind::Assignment, node.equal_token());
    }

    fn visit_local_assignment(&mut self, node: &ast::LocalAssignment) {
        if let Some(operator) = node.equal_token() {
            self.add_at(NodeKind::Assignment, operator);
        }
    }

    fn visit_const_assignment(&mut self, node: &ast::luau::ConstAssignment) {
        if let Some(operator) = node.equal_token() {
            self.add_at(NodeKind::Assignment, operator);
        }
    }

    fn visit_compound_op(&mut self, operator: &ast::CompoundOp) {
        self.add_at(NodeKind::Assignment, operator);
    }

    fn visit_un_op(&mut self, operator: &ast::UnOp) {
        self.add_at(NodeKind::Unary, operator);
    }

    fn visit_expression(&mut self, expression: &Expression) {
        if let Expression::BinaryOperator { binop, .. } = expression {
            self.add_at(NodeKind::Binary, binop);
        }
    }

    fn visit_method_call(&mut self, call: &ast::MethodCall) {
        self.add_at(NodeKind::Method, call.colon_token());
    }

    fn visit_function_name(&mut self, name: &ast::FunctionName) {
        if let Some(colon) = name.method_colon() {
            self.add_at(NodeKind::Method, colon);
        }
    }

    fn visit_if_expression(&mut self, node: &ast::luau::IfExpression) {
        let Some((start, end)) = node.range() else {
            return;
        };
        let mut start = start;
        let mut condition = node.condition();
        let mut consequence = node.if_expression();

        for branch in node.else_if_expressions().into_iter().flatten() {
            let Some(next) = branch.start_position() else {
                return;
            };
            self.add(NodeKind::Conditional, start, end);
            self.add_at(NodeKind::Condition, condition);
            self.add_at(NodeKind::Consequence, consequence);
            self.add(NodeKind::Alternative, next, end);

            start = next;
            condition = branch.condition();
            consequence = branch.expression();
        }

        self.add(NodeKind::Conditional, start, end);
        self.add_at(NodeKind::Condition, condition);
        self.add_at(NodeKind::Consequence, consequence);
        self.add_at(NodeKind::Alternative, node.else_expression());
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
