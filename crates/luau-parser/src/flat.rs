use crate::{Error, ffi::Output};

pub use crate::ffi::Parsed;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Syntax,
    /// Also what each name refers to and where the types are.
    Scopes,
}

/// Parses source into its tokens and a flat list of syntax nodes.
///
/// This needs a thread with [`STACK_SIZE`](crate::STACK_SIZE) of stack.
pub fn parse(source: &str, detail: Detail) -> Result<Parsed, Error> {
    let output = match detail {
        Detail::Syntax => Output::Syntax,
        Detail::Scopes => Output::Scopes,
    };

    Parsed::new(source.as_bytes(), output)
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum TokenKind {
    Code,
    LineComment,
    BlockComment,
}

#[repr(C)]
pub struct Token {
    pub kind: TokenKind,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum NodeKind {
    Block,
    Do,
    If,
    While,
    Repeat,
    NumericFor,
    GenericFor,
    Return,
    Jump,
    Local,
    Assignment,
    CallStatement,
    FunctionStatement,
    Class,
    TypeAlias,
    TypeFunction,
    Atom,
    Name,
    String,
    Group,
    RedundantGroup,
    Field,
    Method,
    Index,
    Call,
    Instantiate,
    Function,
    Table,
    NamedItem,
    KeyedItem,
    Unary,
    Binary,
    Cast,
    Conditional,
    InterpolatedString,
    ClassProperty,
    ClassMethod,
    TypeReference,
    TypeSingleton,
    TypeTable,
    TypeArray,
    TypeProperty,
    TypeIndexer,
    TypeCallback,
    Typeof,
    Union,
    Intersection,
    Optional,
    TypeGroup,
    TypePack,
    BareTypePack,
    VariadicPack,
    GenericPack,
    Verbatim,
}

impl NodeKind {
    pub fn is_statement(self) -> bool {
        (Self::Do..=Self::TypeFunction).contains(&self)
    }

    pub fn is_type(self) -> bool {
        (Self::TypeReference..=Self::GenericPack).contains(&self)
    }
}

/// A syntax node. Nodes are in preorder: the ones after a node and before its
/// end are its descendants, in the order of the source.
#[derive(Clone)]
#[repr(C)]
pub struct Node {
    pub kind: NodeKind,
    pub end: u32,
    /// Binary: the precedence, negative if right associative.
    /// Group and Cast: whether it limits a call or vararg to one value.
    /// String and TypeSingleton: a hash of the string they stand for.
    /// TypeAlias: whether it is exported.
    /// TypeReference: whether it has a parameter list.
    pub value: i32,
    /// A position in the source, or 0 for other kinds.
    /// Statements and Verbatim: the end, after any semicolon.
    /// Groups and Call: behind the opening parenthesis.
    /// Cast: the start.
    pub offset: u32,
}

#[repr(C)]
pub struct Local {
    pub visible_from: u32,
    pub visible_until: u32,
}

#[repr(C)]
pub struct Name {
    pub offset: u32,
    pub local: u32,
}

#[repr(C)]
pub struct TypeSpan {
    pub start: u32,
    pub end: u32,
    pub cast_start: u32,
}

pub const NONE: u32 = u32::MAX;
