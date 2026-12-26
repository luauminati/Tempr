use std::{
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
};

pub const STANDARD_STREAM: &str = "-";

pub fn read(path: &str) -> Result<String, Box<dyn Error>> {
    if path == STANDARD_STREAM {
        return Ok(io::read_to_string(io::stdin())?);
    }

    fs::read_to_string(path).map_err(|error| format!("{path}: {error}").into())
}

pub fn write(path: &str, contents: &str) -> Result<(), Box<dyn Error>> {
    if path == STANDARD_STREAM {
        return Ok(io::stdout().write_all(contents.as_bytes())?);
    }

    replace(Path::new(path), contents)
        .map_err(|error| format!("{path}: {error}").into())
}

/// Writes beside the destination first, so a failure keeps the old file.
pub fn replace(path: &Path, contents: &str) -> io::Result<()> {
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
