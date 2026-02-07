mod document;
mod error;
mod parser;
mod printer;

pub use error::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Columns per level, from 1 to 16.
    pub indent_width: u32,
    /// The width lines wrap at, from 20 to 1000.
    pub column_width: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            indent_width: 2,
            column_width: 80,
        }
    }
}
