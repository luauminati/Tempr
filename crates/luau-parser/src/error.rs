use std::{fmt, io};

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    Syntax(Vec<SyntaxError>),
    Failure,
    Thread(io::Error),
}

/// Positions count from one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(errors) => {
                for (index, error) in errors.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str("\n")?;
                    }
                    error.fmt(formatter)?;
                }
                Ok(())
            }
            Self::Failure => formatter.write_str("the Luau parser failed"),
            Self::Thread(error) => {
                write!(formatter, "could not start the parser: {error}")
            }
        }
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for Error {}

impl std::error::Error for SyntaxError {}
