mod wire;

use crate::{
    Error, STACK_SIZE,
    ffi::{Output, Parsed},
};
use std::thread;

pub fn parse(source: &[u8]) -> Result<Chunk, Error> {
    thread::scope(|scope| {
        let parser = thread::Builder::new()
            .name("luau-parser".into())
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || parse_on_this_thread(source))
            .map_err(Error::Thread)?;

        parser
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

fn parse_on_this_thread(source: &[u8]) -> Result<Chunk, Error> {
    let parsed = Parsed::new(source, Output::Tree)?;

    wire::decode(parsed.tree()).ok_or(Error::Failure)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Minus,
    Len,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Concat,
    CompareEq,
    CompareNe,
    CompareLt,
    CompareLe,
    CompareGt,
    CompareGe,
    And,
    Or,
}

/// A zero-based line and byte column, as the Luau parser reports them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub begin: Position,
    pub end: Position,
}

/// Indexes Chunk::locals. Each declaration has its own id, so shadowed
/// locals with the same name stay distinct.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LocalId(pub u32);

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub location: Location,
}

#[derive(Debug)]
pub struct Chunk {
    /// The root block, always StatKind::Block.
    pub root: Stat,
    pub locals: Vec<Local>,
}

impl Chunk {
    pub fn local(&self, id: LocalId) -> &Local {
        &self.locals[id.0 as usize]
    }
}

#[derive(Debug)]
pub struct Expr {
    pub location: Location,
    pub kind: ExprKind,
}

#[derive(Debug)]
pub enum ExprKind {
    Nil,
    Boolean(bool),
    Number(f64),
    Integer(i64),
    /// The string's bytes, escapes already decoded.
    String(Vec<u8>),
    Local(LocalId),
    Global(String),
    Varargs,
    Group(Box<Expr>),
    Unary {
        op: UnaryOp,
        value: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// table.name or, with method, table:name.
    IndexName {
        table: Box<Expr>,
        name: Vec<u8>,
        name_location: Location,
        method: bool,
    },
    IndexExpr {
        table: Box<Expr>,
        key: Box<Expr>,
    },
    Call {
        function: Box<Expr>,
        args: Vec<Expr>,
        self_call: bool,
    },
    Function(Box<Function>),
    Table(Vec<TableItem>),
    IfElse {
        condition: Box<Expr>,
        then_value: Box<Expr>,
        else_value: Box<Expr>,
    },
    /// value :: Type; the annotation is not kept.
    TypeAssertion(Box<Expr>),
    /// `a{x}b`; there is one more text than there are values.
    InterpolatedString {
        texts: Vec<Vec<u8>>,
        values: Vec<Expr>,
    },
    /// f<<T>>; the type arguments are not kept.
    Instantiate(Box<Expr>),
    /// Syntax without a node of its own, such as an if local expression.
    Other,
}

#[derive(Debug)]
pub struct Function {
    /// The implicit self of function t:m().
    pub receiver: Option<LocalId>,
    pub parameters: Vec<LocalId>,
    pub variadic: bool,
    pub body: Stat,
    pub debug_name: String,
}

/// A list item has no key; name = v has a string key.
#[derive(Debug)]
pub struct TableItem {
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Debug)]
pub struct Stat {
    pub location: Location,
    pub kind: StatKind,
}

#[derive(Debug)]
pub enum StatKind {
    Block(Vec<Stat>),
    Local {
        variables: Vec<LocalId>,
        values: Vec<Expr>,
    },
    Assign {
        targets: Vec<Expr>,
        values: Vec<Expr>,
    },
    CompoundAssign {
        op: BinaryOp,
        target: Expr,
        value: Expr,
    },
    Expression(Expr),
    Return(Vec<Expr>),
    If {
        /// The x of if local x = condition, in scope in then_body only.
        binding: Option<LocalId>,
        condition: Expr,
        then_body: Box<Stat>,
        /// A block, or the If of an elseif.
        else_body: Option<Box<Stat>>,
    },
    While {
        condition: Expr,
        body: Box<Stat>,
    },
    Repeat {
        body: Box<Stat>,
        condition: Expr,
    },
    NumericFor {
        variable: LocalId,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
        body: Box<Stat>,
    },
    GenericFor {
        variables: Vec<LocalId>,
        values: Vec<Expr>,
        body: Box<Stat>,
    },
    LocalFunction {
        name: LocalId,
        function: Expr,
    },
    Function {
        name: Expr,
        function: Expr,
    },
    Break,
    Continue,
    /// type T = ... or type function f() ... end.
    TypeDeclaration,
    /// A class or a declare statement.
    Other,
}
