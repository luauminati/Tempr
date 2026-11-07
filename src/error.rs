use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    InvalidOptions,
    /// The source does not parse. Positions count from one.
    Syntax {
        line: u32,
        column: u32,
        message: String,
    },
    ParserFailure,
    /// The output would not have the tokens and structure of the source.
    ChangedSyntax,
}

impl Error {
    pub(crate) fn below(mut self, lines: u32) -> Self {
        if let Self::Syntax { line, .. } = &mut self {
            *line += lines;
        }
        self
    }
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
            Self::ChangedSyntax => {
                formatter.write_str("the result would not be the same program")
            }
        }
    }
}

impl std::error::Error for Error {}
