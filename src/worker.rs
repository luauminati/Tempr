use std::{
    cell::Cell,
    io,
    thread::{self, Scope, ScopedJoinHandle},
};

/// The parser limits nesting to a depth that can still overflow the stack of
/// a caller, above all without compiler optimizations.
const STACK_SIZE: usize = 32 * 1024 * 1024;

thread_local! {
    static IS_WORKER: Cell<bool> = const { Cell::new(false) };
}

/// Spawns a thread with enough stack for the most deeply nested source.
///
/// [`format`](crate::format) and [`minify`](crate::minify) start such a thread
/// for every call, unless they already run on one. Use this to rewrite many
/// files without that cost.
pub fn spawn_worker<'scope, T: Send + 'scope>(
    scope: &'scope Scope<'scope, '_>,
    work: impl FnOnce() -> T + Send + 'scope,
) -> io::Result<ScopedJoinHandle<'scope, T>> {
    thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn_scoped(scope, || {
            IS_WORKER.set(true);
            work()
        })
}

pub fn is_worker() -> bool {
    IS_WORKER.get()
}
