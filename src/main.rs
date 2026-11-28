mod arguments;

use arguments::{Command, Request};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

const STANDARD_STREAM: &str = "-";
const FAILURE_CODE: u8 = 2;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("tempr: {error}");
            ExitCode::from(FAILURE_CODE)
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let request = match arguments::parse(std::env::args().skip(1))? {
        Command::Help => {
            print!("{}", arguments::HELP);
            return Ok(ExitCode::SUCCESS);
        }
        Command::Rewrite(request) => request,
    };

    let source = read(&request.input)?;
    let result = if request.is_minify {
        tempr::minify(&source, request.minify_options)
    } else {
        tempr::format(&source, request.options)
    }
    .map_err(|error| format!("{}: {error}", request.input))?;

    if request.is_check {
        return Ok(ExitCode::from(u8::from(source != result)));
    }

    write(&output_path(&request), &result)?;
    Ok(ExitCode::SUCCESS)
}

fn output_path(request: &Request) -> String {
    match &request.output {
        Some(output) => output.clone(),
        None if request.input == STANDARD_STREAM => request.input.clone(),
        None => Path::new(&request.input)
            .with_extension(if request.is_minify {
                "minified.luau"
            } else {
                "formatted.luau"
            })
            .to_string_lossy()
            .into_owned(),
    }
}

fn read(path: &str) -> Result<String, Box<dyn Error>> {
    if path == STANDARD_STREAM {
        return Ok(io::read_to_string(io::stdin())?);
    }

    fs::read_to_string(path).map_err(|error| format!("{path}: {error}").into())
}

fn write(path: &str, contents: &str) -> Result<(), Box<dyn Error>> {
    if path == STANDARD_STREAM {
        return Ok(io::stdout().write_all(contents.as_bytes())?);
    }

    replace(Path::new(path), contents)
        .map_err(|error| format!("{path}: {error}").into())
}

/// Writes beside the destination first, so a failure keeps the old file.
fn replace(path: &Path, contents: &str) -> io::Result<()> {
    let path = std::path::absolute(path)?;
    let directory = path.parent().unwrap_or(&path);
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    staged.write_all(contents.as_bytes())?;

    if let Ok(metadata) = fs::metadata(&path) {
        staged.as_file().set_permissions(metadata.permissions())?;
    }

    staged.persist(&path)?;
    Ok(())
}
