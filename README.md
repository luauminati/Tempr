# Tempr

Tempr is a blazingly fast formatter and minifier for Lua*u*.

## Architecture

Instead of relying on fragile, unofficial parsers whose output may not match the behavior of the Luau parser, Tempr uses the official [Luau parser](https://github.com/luau-lang/luau) to parse the source code into an AST.

The AST is then converted into a Document Intermediate Representation (IR), which is a tree of nodes that represents the structure of the code. It works similarly to [Prettier's Document IR](https://github.com/prettier/prettier/blob/main/commands.md). The Document IR is then printed according to the specified options. The minifier skips the IR and writes the shortest code directly.

## Usage

The API makes it easy to use Tempr in downstream projects, and the CLI makes it easy to use as a standalone tool. Building it requires Rust 1.88 or newer and a C++ compiler.

### Library

```sh
cargo add tempr --git https://github.com/luauminati/Tempr
```

Formatting:

```rs
use tempr::{IndentStyle, Options, format};

fn main() -> Result<(), tempr::Error> {
    let source = "local point={x=1,y=2}";

    let formatted = format(source, Options::default())?;
    assert_eq!(formatted, "local point = { x = 1, y = 2 }\n");

    let options = Options {
        indent_style: IndentStyle::Tabs, // Default: Spaces
        indent_width: 4,                 // Default: 2
        column_width: 100,               // Default: 80
        remove_types: true,              // Default: false
    };
    let formatted = format("local x: number = 1", options)?;
    assert_eq!(formatted, "local x = 1\n");

    Ok(())
}
```

Minifying:

```rs
use tempr::{MinifyOptions, RenameMode, minify};

fn main() -> Result<(), tempr::Error> {
    let options = MinifyOptions {
        rename_locals: Some(RenameMode::Shortest), // Or Unique, default: None
        remove_types: true,                        // Default: false
    };
    let minified = minify("local text: string = 'hi' print(text)", options)?;
    assert_eq!(minified, "local a=\"hi\"print(a)");

    Ok(())
}
```

Handling syntax errors:

```rs
use tempr::{Error, Options, format};

fn main() {
    match format("local =", Options::default()) {
        Ok(formatted) => print!("{formatted}"),
        Err(Error::Syntax { line, column, message }) => {
            eprintln!("{line}:{column}: {message}");
        }
        Err(error) => eprintln!("{error}"),
    }
}
```

Both functions parse their output again and return `Error::ChangedSyntax` if it's not the same program as the source.

If you need to process a lot of files, call them inside `tempr::spawn_worker`. Otherwise, every call has to spawn its own thread:

```rs
use tempr::{Options, format, spawn_worker};

fn main() -> std::io::Result<()> {
    let sources = ["return  1", "return  2"];

    std::thread::scope(|scope| {
        spawn_worker(scope, || {
            for source in sources {
                println!("{:?}", format(source, Options::default()));
            }
        })?;
        Ok(())
    })
}
```

### CLI

```sh
cargo install --git https://github.com/luauminati/Tempr
```

```sh
tempr script.luau                # Writes script.formatted.luau
tempr script.luau -o output.luau # Writes output.luau
tempr src                        # Formats every .luau and .lua file in src in place
tempr src --check                # Lists the files that would change
tempr - < script.luau            # Reads standard input, writes standard output

tempr script.luau --remove-types
tempr script.luau --indent-type tabs --column-width 100
tempr script.luau --minify --rename-locals shortest # Writes script.minified.luau
```

Run `tempr --help` to see all of the options.

## Performance

On most benchmarks, Tempr is at least 5 times (and in some cases 20 times) faster than [StyLua](https://github.com/JohnnyMorganz/StyLua).

```
                                   Tempr    StyLua 2.6.0
Check 456 files                    93 ms         1363 ms   14.6x faster
Format 456 files                  233 ms         1541 ms    6.6x faster
Format 456 formatted files         60 ms         1384 ms     23x faster
Check one large file (1.3 MB)      35 ms          215 ms    6.1x faster
```

The files are the Luau scripts (5.6 MB in total) from the [Luau repository](https://github.com/luau-lang/luau) at v0.741. The times are medians and both tools use the same formatting options.

## TODO (in no particular order)

- [ ] File configuration with formatting options (akin to `stylua.toml`)
- [ ] Fix weird edge cases (mostly related to function call/vararg arity) in scripts that use heavy type annotation obfuscation
- [ ] Coverage-based fuzzer
- [ ] Bigger collection of scripts in tests to ensure correctness and performance
- [ ] Add support for Lua (5.1 - 5.5) and MoonScript in addition to Luau
- [ ] Basic constant folding (?)

## License

MIT License.
