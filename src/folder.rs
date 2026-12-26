use crate::{Request, files, rewrite};
use std::{
    cmp::Reverse,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

pub enum Outcome {
    Unchanged,
    Changed,
    Failed(String),
}

struct Source {
    path: PathBuf,
    size: u64,
}

/// Rewrites every Luau file below the input and returns what happened to each,
/// in the order of their paths.
pub fn run(
    request: &Request,
) -> Result<Vec<(PathBuf, Outcome)>, Box<dyn Error>> {
    let mut sources = Vec::new();
    find_sources(Path::new(&request.input), &mut sources)
        .map_err(|error| format!("{}: {error}", request.input))?;

    // A large file that starts last would keep one thread busy alone.
    sources.sort_unstable_by_key(|source| Reverse(source.size));

    let threads = thread::available_parallelism()?.get().min(sources.len());
    let next = AtomicUsize::new(0);
    let work = || {
        let mut outcomes = Vec::new();

        while let Some(source) =
            sources.get(next.fetch_add(1, Ordering::Relaxed))
        {
            let outcome = rewrite_file(&source.path, request)
                .unwrap_or_else(|error| Outcome::Failed(error.to_string()));
            outcomes.push((source.path.clone(), outcome));
        }
        outcomes
    };

    let mut outcomes = thread::scope(|scope| {
        let workers = (0..threads)
            .map(|_| tempr::spawn_worker(scope, work))
            .collect::<io::Result<Vec<_>>>()?;

        Ok::<_, io::Error>(
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("workers do not panic"))
                .collect::<Vec<_>>(),
        )
    })?;
    outcomes.sort_unstable_by(|(first, _), (second, _)| first.cmp(second));

    Ok(outcomes)
}

fn find_sources(folder: &Path, sources: &mut Vec<Source>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();

        if kind.is_dir() {
            if !entry.file_name().as_encoded_bytes().starts_with(b".") {
                find_sources(&path, sources)?;
            }
        } else if kind.is_file() && is_source(&path) {
            let size = entry.metadata()?.len();
            sources.push(Source { path, size });
        }
    }
    Ok(())
}

fn is_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "luau" || extension == "lua")
}

fn rewrite_file(
    path: &Path,
    request: &Request,
) -> Result<Outcome, Box<dyn Error>> {
    let source = fs::read_to_string(path)?;
    let result = rewrite(&source, request)?;
    let is_changed = result != source;

    if !request.is_check {
        match &request.output {
            Some(output) => {
                let relative = path.strip_prefix(&request.input)?;
                let destination = Path::new(output).join(relative);

                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent)?;
                }
                files::replace(&destination, &result)?;
            }
            None if is_changed => files::replace(path, &result)?,
            None => {}
        }
    }

    Ok(if is_changed {
        Outcome::Changed
    } else {
        Outcome::Unchanged
    })
}
