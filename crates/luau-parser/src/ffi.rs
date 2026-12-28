#![allow(unsafe_code)]

use crate::{
    Error, SyntaxError,
    flat::{Detail, Local, Name, Node, Token, TypeSpan},
};
use std::{
    ffi::{CStr, c_char},
    ptr::NonNull,
    slice,
};

#[repr(C)]
struct RawParsed {
    tokens: *const Token,
    token_count: usize,
    nodes: *const Node,
    node_count: usize,
    locals: *const Local,
    local_count: usize,
    names: *const Name,
    name_count: usize,
    types: *const TypeSpan,
    type_count: usize,
    error: *const c_char,
    error_line: u32,
    error_column: u32,
}

unsafe extern "C" {
    fn luau_shim_parse(
        source: *const c_char,
        size: usize,
        has_scopes: bool,
    ) -> *const RawParsed;

    fn luau_shim_free(parsed: *const RawParsed);
}

pub struct Parsed(NonNull<RawParsed>);

impl Parsed {
    pub(crate) fn new(source: &[u8], detail: Detail) -> Result<Self, Error> {
        // SAFETY: the shim reads exactly source.len() bytes, keeps no
        // pointer to them and returns null or a result this value owns.
        let parsed = unsafe {
            luau_shim_parse(
                source.as_ptr().cast(),
                source.len(),
                detail == Detail::Scopes,
            )
        };
        let parsed = NonNull::new(parsed.cast_mut())
            .map(Self)
            .ok_or(Error::Failure)?;

        match parsed.error() {
            Some(error) => Err(Error::Syntax(error)),
            None => Ok(parsed),
        }
    }

    pub fn tokens(&self) -> &[Token] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.tokens, raw.token_count) }
    }

    pub fn nodes(&self) -> &[Node] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.nodes, raw.node_count) }
    }

    pub fn locals(&self) -> &[Local] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.locals, raw.local_count) }
    }

    pub fn names(&self) -> &[Name] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.names, raw.name_count) }
    }

    pub fn types(&self) -> &[TypeSpan] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.types, raw.type_count) }
    }

    fn error(&self) -> Option<SyntaxError> {
        let raw = self.raw();

        if raw.error.is_null() {
            return None;
        }

        // SAFETY: a non-null message is a C string that lives until the drop.
        let message = unsafe { CStr::from_ptr(raw.error) };

        Some(SyntaxError {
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
        unsafe { luau_shim_free(self.0.as_ptr()) }
    }
}

unsafe fn array<'a, T>(pointer: *const T, count: usize) -> &'a [T] {
    if pointer.is_null() {
        return &[];
    }

    // SAFETY: guaranteed by the caller.
    unsafe { slice::from_raw_parts(pointer, count) }
}
