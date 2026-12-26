use tempr::{IndentStyle, MinifyOptions, Options, RenameMode};

pub const HELP: &str = "\
tempr INPUT [-o OUTPUT]

INPUT and OUTPUT may be '-' for standard input and output. OUTPUT defaults to
INPUT with the extension .formatted.luau, or .minified.luau with --minify.

If INPUT is a folder, every .luau and .lua file in it is formatted in place, or
into the folder OUTPUT. Folders whose names start with a dot are skipped.

  -o, --output PATH     Where to write the result
  --minify              Make INPUT as short as possible instead of formatting it
  --rename-locals MODE  With --minify, rename locals: shortest or unique
  --remove-types        Remove types
  --check               Exit with 1 if INPUT would change, and write nothing;
                        lists the files of a folder that would
  --indent-type TYPE    spaces or tabs (default spaces)
  --indent-width N      Columns per level (default 2)
  --column-width N      Wrapping width (default 80)
  -h, --help            Print this text
";

pub enum Command {
    Help,
    Rewrite(Request),
}

pub struct Request {
    pub input: String,
    pub output: Option<String>,
    pub is_check: bool,
    pub is_minify: bool,
    pub options: Options,
    pub minify_options: MinifyOptions,
}

pub fn parse(
    mut arguments: impl Iterator<Item = String>,
) -> Result<Command, String> {
    let mut input = None;
    let mut output = None;
    let mut is_check = false;
    let mut is_minify = false;
    let mut options = Options::default();
    let mut minify_options = MinifyOptions::default();

    while let Some(argument) = arguments.next() {
        let mut value = || {
            arguments
                .next()
                .ok_or_else(|| format!("missing value for {argument}"))
        };

        match argument.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--check" => is_check = true,
            "--minify" => is_minify = true,
            "--rename-locals" => {
                minify_options.rename_locals = Some(rename_mode(&value()?)?);
            }
            "--remove-types" => {
                options.remove_types = true;
                minify_options.remove_types = true;
            }
            "-o" | "--output" => output = Some(value()?),
            "--indent-type" => options.indent_style = style(&value()?)?,
            "--indent-width" => options.indent_width = number(&value()?)?,
            "--column-width" => options.column_width = number(&value()?)?,
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("unknown option {flag}"));
            }
            _ if input.is_none() => input = Some(argument),
            _ => return Err("expected one input".to_owned()),
        }
    }

    if !is_minify && minify_options.rename_locals.is_some() {
        return Err("--rename-locals needs --minify".to_owned());
    }

    Ok(Command::Rewrite(Request {
        input: input.ok_or("expected an input")?,
        output,
        is_check,
        is_minify,
        options,
        minify_options,
    }))
}

fn style(text: &str) -> Result<IndentStyle, String> {
    match text {
        "spaces" => Ok(IndentStyle::Spaces),
        "tabs" => Ok(IndentStyle::Tabs),
        _ => Err(format!("invalid indent type {text}")),
    }
}

fn rename_mode(text: &str) -> Result<RenameMode, String> {
    match text {
        "shortest" => Ok(RenameMode::Shortest),
        "unique" => Ok(RenameMode::Unique),
        _ => Err(format!("invalid rename mode {text}")),
    }
}

fn number(text: &str) -> Result<u32, String> {
    text.parse().map_err(|_| format!("invalid number {text}"))
}
