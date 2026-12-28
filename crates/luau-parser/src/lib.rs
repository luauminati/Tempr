mod error;
mod ffi;
pub mod flat;

pub use error::{Error, SyntaxError};
pub const STACK_SIZE: usize = 32 * 1024 * 1024;
