//! The C++ boundary to the official Luau parser (shim), and the crate's only
//! unsafe code. The types mirror shim/syntax.h; keep them in step.

#![allow(unsafe_code)]

use crate::Error;
use std::{
    ffi::{CStr, c_char},
    ptr::NonNull,
    slice,
};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
#[allow(dead_code, reason = "constructed by the shim")]
pub enum TokenKind {
    Code,
    LineComment,
    BlockComment,
}

#[repr(C)]
pub struct RawToken {
    pub kind: TokenKind,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
#[allow(dead_code, reason = "constructed by the shim")]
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
pub struct RawLocal {
    pub visible_from: u32,
    pub visible_until: u32,
}

#[repr(C)]
pub struct RawName {
    pub offset: u32,
    pub local: u32,
}

#[repr(C)]
pub struct RawTypeSpan {
    pub start: u32,
    pub end: u32,
    pub cast_start: u32,
}

pub const NONE: u32 = u32::MAX;

#[repr(C)]
struct RawParsed {
    tokens: *const RawToken,
    token_count: usize,
    nodes: *const Node,
    node_count: usize,
    locals: *const RawLocal,
    local_count: usize,
    names: *const RawName,
    name_count: usize,
    types: *const RawTypeSpan,
    type_count: usize,
    error: *const c_char,
    error_line: u32,
    error_column: u32,
}

unsafe extern "C" {
    fn tempr_parse(
        source: *const c_char,
        size: usize,
        has_scopes: bool,
    ) -> *const RawParsed;

    fn tempr_free(parsed: *const RawParsed);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    Syntax,
    Scopes,
}

pub struct Parsed(NonNull<RawParsed>);

impl Parsed {
    pub fn new(source: &str, detail: Detail) -> Result<Self, Error> {
        // SAFETY: the shim reads exactly source.len() bytes, keeps no
        // pointer to them and returns null or a result this value owns.
        let parsed = unsafe {
            tempr_parse(
                source.as_ptr().cast(),
                source.len(),
                detail == Detail::Scopes,
            )
        };
        let parsed = NonNull::new(parsed.cast_mut())
            .map(Self)
            .ok_or(Error::ParserFailure)?;

        match parsed.error() {
            Some(error) => Err(error),
            None => Ok(parsed),
        }
    }

    pub fn tokens(&self) -> &[RawToken] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.tokens, raw.token_count) }
    }

    pub fn nodes(&self) -> &[Node] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.nodes, raw.node_count) }
    }

    pub fn locals(&self) -> &[RawLocal] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.locals, raw.local_count) }
    }

    pub fn names(&self) -> &[RawName] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.names, raw.name_count) }
    }

    pub fn types(&self) -> &[RawTypeSpan] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.types, raw.type_count) }
    }

    fn error(&self) -> Option<Error> {
        let raw = self.raw();

        if raw.error.is_null() {
            return None;
        }

        // SAFETY: a non-null message is a C string that lives until the drop.
        let message = unsafe { CStr::from_ptr(raw.error) };

        Some(Error::Syntax {
            line: raw.error_line + 1,
            column: raw.error_column + 1,
            message: message.to_string_lossy().into_owned(),
        })
    }

    fn raw(&self) -> &RawParsed {
        // SAFETY: the pointer is valid and unshared until the drop.
        unsafe { self.0.as_ref() }
    }
}

impl Drop for Parsed {
    fn drop(&mut self) {
        // SAFETY: the shim allocated this result and it is freed only here.
        unsafe { tempr_free(self.0.as_ptr()) }
    }
}

/// Views a C++ array, whose pointer may be null when it is empty.
///
/// # Safety
///
/// A non-null pointer must address count initialized values that
/// outlive the returned slice.
unsafe fn array<'a, T>(pointer: *const T, count: usize) -> &'a [T] {
    if pointer.is_null() {
        return &[];
    }

    // SAFETY: guaranteed by the caller.
    unsafe { slice::from_raw_parts(pointer, count) }
}
