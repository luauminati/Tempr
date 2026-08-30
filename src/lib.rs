mod document;
mod error;
mod layout;
mod literals;
mod parser;
mod printer;
mod syntax;

pub use error::Error;

use std::{ops::RangeInclusive, panic, thread};
use syntax::Syntax;

const INDENT_WIDTHS: RangeInclusive<u32> = 1..=16;
const COLUMN_WIDTHS: RangeInclusive<u32> = 20..=1000;

/// The parser limits nesting to a depth that can still overflow the stack of
/// a caller, above all without compiler optimizations.
const STACK_SIZE: usize = 32 * 1024 * 1024;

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
}

impl Default for Options {
    fn default() -> Self {
        Self {
            indent_style: IndentStyle::Spaces,
            indent_width: 2,
            column_width: 80,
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

    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || format_on_this_thread(source, options))
            .map_err(|_| Error::ParserFailure)?
            .join()
            .unwrap_or_else(|panic| panic::resume_unwind(panic))
    })
}

fn format_on_this_thread(
    source: &str,
    options: Options,
) -> Result<String, Error> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let (shebang, code) = split_shebang(source);
    let shebang_lines = u32::from(!shebang.is_empty());
    let syntax =
        Syntax::parse(code).map_err(|error| error.below(shebang_lines))?;
    let formatted = layout::render(&syntax, options, code.len());

    let is_unchanged = Syntax::parse(&formatted)
        .is_ok_and(|result| result.is_equivalent(&syntax));

    if !is_unchanged {
        return Err(Error::ChangedSyntax);
    }

    Ok(match shebang {
        "" => formatted,
        _ => format!("{}\n{formatted}", shebang.trim_end()),
    })
}

fn split_shebang(source: &str) -> (&str, &str) {
    if !source.starts_with("#!") {
        return ("", source);
    }

    let end = source.find('\n').map_or(source.len(), |index| index + 1);
    source.split_at(end)
}
