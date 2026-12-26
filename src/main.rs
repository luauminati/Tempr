mod arguments;
mod files;

use arguments::{Command, Request};
use files::STANDARD_STREAM;
use std::{error::Error, path::Path, process::ExitCode};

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

    let source = files::read(&request.input)?;
    let result = if request.is_minify {
        tempr::minify(&source, request.minify_options)
    } else {
        tempr::format(&source, request.options)
    }
    .map_err(|error| format!("{}: {error}", request.input))?;

    if request.is_check {
        return Ok(ExitCode::from(u8::from(source != result)));
    }

    files::write(&output_path(&request), &result)?;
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
