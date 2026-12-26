mod document;
mod error;
mod layout;
mod literals;
mod minify;
mod parser;
mod printer;
mod syntax;
mod types;

pub use error::Error;

use std::{ops::RangeInclusive, panic, thread};
use syntax::{Parentheses, Syntax, Token};

const INDENT_WIDTHS: RangeInclusive<u32> = 1..=16;
const COLUMN_WIDTHS: RangeInclusive<u32> = 20..=1000;

/// The parser limits nesting to a depth that can still overflow the stack of
/// a caller, above all without compiler optimizations.
const STACK_SIZE: usize = 32 * 1024 * 1024;

/// A comment that moves behind the code after it can let more code fit on the
/// line, which takes another pass to notice.
const MAX_PASSES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentStyle {
    Spaces,
    Tabs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub indent_style: IndentStyle,
    /// Columns per level, from 1 to 16.
    pub indent_width: u32,
    /// The width lines wrap at, from 20 to 1000.
    pub column_width: u32,
    pub remove_types: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            indent_style: IndentStyle::Spaces,
            indent_width: 2,
            column_width: 80,
            remove_types: false,
        }
    }
}

/// Formats source, or fails if it does not parse or an option is out of range.
///
/// ```
/// use tempr::{Options, format};
///
/// let options = Options { column_width: 100, ..Options::default() };
/// assert_eq!(format("print{1,2}", options)?, "print({ 1, 2 })\n");
/// # Ok::<(), tempr::Error>(())
/// ```
pub fn format(source: &str, options: Options) -> Result<String, Error> {
    if !INDENT_WIDTHS.contains(&options.indent_width)
        || !COLUMN_WIDTHS.contains(&options.column_width)
    {
        return Err(Error::InvalidOptions);
    }

    rewrite(source, |code| {
        if options.remove_types {
            format_code(&types::remove(code)?, options)
        } else {
            format_code(code, options)
        }
    })
}

fn format_code(code: &str, options: Options) -> Result<String, Error> {
    let syntax = Syntax::for_formatting(code)?;
    let has_comments = syntax.tokens.iter().any(Token::is_comment);
    let mut formatted = layout::render(&syntax, options, code.len());

    for _ in 1..MAX_PASSES {
        if formatted == code {
            return Ok(formatted);
        }

        let result = parse_unchanged(&formatted, &syntax)?;
        if !has_comments {
            return Ok(formatted);
        }

        let next = layout::render(&result, options, formatted.len());
        if next == formatted {
            return Ok(formatted);
        }
        formatted = next;
    }

    parse_unchanged(&formatted, &syntax)?;
    Ok(formatted)
}

fn parse_unchanged<'a>(
    formatted: &'a str,
    original: &Syntax<'_>,
) -> Result<Syntax<'a>, Error> {
    let result =
        Syntax::for_formatting(formatted).map_err(|_| Error::ChangedSyntax)?;

    if result.is_same_program(original, Parentheses::Meaningful)
        && result.has_same_comments(original)
    {
        Ok(result)
    } else {
        Err(Error::ChangedSyntax)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameMode {
    /// Reuses the shortest names: `a`, `b`, `c`.
    Shortest,
    /// Gives every local a name that is easy to search for: `L1_`, `L2_`.
    Unique,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MinifyOptions {
    pub rename_locals: Option<RenameMode>,
    pub remove_types: bool,
}

/// Makes source as short as possible, or fails if it does not parse.
///
/// ```
/// use tempr::{MinifyOptions, RenameMode, minify};
///
/// let options = MinifyOptions {
///     rename_locals: Some(RenameMode::Shortest),
///     remove_types: true,
/// };
/// let source = "local text: string = [[hi]]; print( text )";
/// assert_eq!(minify(source, options)?, "local a=\"hi\"print(a)");
/// # Ok::<(), tempr::Error>(())
/// ```
pub fn minify(source: &str, options: MinifyOptions) -> Result<String, Error> {
    rewrite(source, |code| minify::minify(code, options))
}

fn rewrite(
    source: &str,
    rewrite_code: impl FnOnce(&str) -> Result<String, Error> + Send,
) -> Result<String, Error> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let (shebang, code) = split_shebang(source);
    let shebang_lines = u32::from(!shebang.is_empty());

    let rewritten = thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || rewrite_code(code))
            .map_err(|_| Error::ParserFailure)?
            .join()
            .unwrap_or_else(|panic| panic::resume_unwind(panic))
    })
    .map_err(|error| error.below(shebang_lines))?;

    Ok(match shebang {
        "" => rewritten,
        _ => format!("{}\n{rewritten}", shebang.trim_end()),
    })
}

fn split_shebang(source: &str) -> (&str, &str) {
    if !source.starts_with("#!") {
        return ("", source);
    }

    let end = source.find('\n').map_or(source.len(), |index| index + 1);
    source.split_at(end)
}
