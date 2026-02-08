use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidOptions,
    /// The source does not parse. Positions count from one.
    Syntax {
        line: u32,
        column: u32,
        message: String,
    },
    ParserFailure,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOptions => {
                formatter.write_str("invalid indentation or column width")
            }
            Self::Syntax {
                line,
                column,
                message,
            } => write!(formatter, "{line}:{column}: {message}"),
            Self::ParserFailure => {
                formatter.write_str("the Luau parser failed")
            }
        }
    }
}

impl std::error::Error for Error {}
