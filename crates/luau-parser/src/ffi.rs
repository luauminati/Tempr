#![allow(unsafe_code)]

use crate::{
    Error, SyntaxError,
    flat::{Local, Name, Node, Token, TypeSpan},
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
    tree: *const u8,
    tree_size: usize,
    errors: *const RawSyntaxError,
    error_count: usize,
}

#[repr(C)]
struct RawSyntaxError {
    line: u32,
    column: u32,
    message: *const c_char,
}

unsafe extern "C" {
    fn luau_shim_parse(
        source: *const c_char,
        size: usize,
        output: Output,
    ) -> *const RawParsed;

    fn luau_shim_free(parsed: *const RawParsed);
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Output {
    Syntax,
    Scopes,
    Tree,
}

pub struct Parsed(NonNull<RawParsed>);

impl Parsed {
    pub(crate) fn new(source: &[u8], output: Output) -> Result<Self, Error> {
        // SAFETY: the shim reads exactly source.len() bytes, keeps no
        // pointer to them and returns null or a result this value owns.
        let parsed = unsafe {
            luau_shim_parse(source.as_ptr().cast(), source.len(), output)
        };
        let parsed = NonNull::new(parsed.cast_mut())
            .map(Self)
            .ok_or(Error::Failure)?;
        let errors = parsed.errors();

        if errors.is_empty() {
            Ok(parsed)
        } else {
            Err(Error::Syntax(errors))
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

    pub(crate) fn tree(&self) -> &[u8] {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        unsafe { array(raw.tree, raw.tree_size) }
    }

    fn errors(&self) -> Vec<SyntaxError> {
        let raw = self.raw();
        // SAFETY: the shim filled this array and keeps it until the drop.
        let errors = unsafe { array(raw.errors, raw.error_count) };

        errors
            .iter()
            .map(|error| {
                // SAFETY: the message is a C string that lives as long.
                let message = unsafe { CStr::from_ptr(error.message) };

                SyntaxError {
                    line: error.line + 1,
                    column: error.column + 1,
                    message: message.to_string_lossy().into_owned(),
                }
            })
            .collect()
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
