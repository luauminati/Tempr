mod arguments;
mod files;
mod folder;

use arguments::{Command, Request};
use files::STANDARD_STREAM;
use folder::Outcome;
use std::{error::Error, path::Path, process::ExitCode};

const CHANGED_CODE: u8 = 1;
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

    if Path::new(&request.input).is_dir() {
        rewrite_folder(&request)
    } else {
        rewrite_file(&request)
    }
}

fn rewrite_file(request: &Request) -> Result<ExitCode, Box<dyn Error>> {
    let source = files::read(&request.input)?;
    let result = rewrite(&source, request)
        .map_err(|error| format!("{}: {error}", request.input))?;

    if request.is_check {
        return Ok(check_code(source != result));
    }

    files::write(&output_path(request), &result)?;
    Ok(ExitCode::SUCCESS)
}

fn rewrite_folder(request: &Request) -> Result<ExitCode, Box<dyn Error>> {
    let is_lossy = request.is_minify || request.options.remove_types;
    if is_lossy && request.output.is_none() && !request.is_check {
        return Err("--minify and --remove-types need --output for a folder, \
             to keep its files"
            .into());
    }

    let mut has_changes = false;
    let mut has_failures = false;

    for (path, outcome) in folder::run(request)? {
        match outcome {
            Outcome::Unchanged => {}
            Outcome::Changed => {
                has_changes = true;
                if request.is_check {
                    println!("{}", path.display());
                }
            }
            Outcome::Failed(error) => {
                has_failures = true;
                eprintln!("tempr: {}: {error}", path.display());
            }
        }
    }

    Ok(if has_failures {
        ExitCode::from(FAILURE_CODE)
    } else {
        check_code(request.is_check && has_changes)
    })
}

fn check_code(has_changes: bool) -> ExitCode {
    ExitCode::from(if has_changes { CHANGED_CODE } else { 0 })
}

fn rewrite(source: &str, request: &Request) -> Result<String, tempr::Error> {
    if request.is_minify {
        tempr::minify(source, request.minify_options)
    } else {
        tempr::format(source, request.options)
    }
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
