use std::fs;

const INCLUDES: [&str; 2] =
    ["vendor/luau/Ast/include", "vendor/luau/Common/include"];
const SOURCES: [&str; 3] =
    ["shim", "vendor/luau/Ast/src", "vendor/luau/Common/src"];

/// Global names of the parser that get another one, so that a program can
/// also link its own copy of it.
const GLOBAL_NAMES: [&str; 6] = [
    "Luau",
    "FFlag",
    "FInt",
    "DFFlag",
    "DFInt",
    "luau_telemetry_parsed_return_type_variadic_with_type_suffix",
];

fn main() {
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .includes(INCLUDES)
        .define("NDEBUG", None)
        .warnings(false)
        .flag_if_supported("/utf-8")
        .flag_if_supported("/EHsc");

    for name in GLOBAL_NAMES {
        build.define(name, format!("Tempr{name}").as_str());
    }

    for directory in SOURCES {
        for entry in fs::read_dir(directory).expect("source directory") {
            let path = entry.expect("source file").path();

            if path.extension() == Some("cpp".as_ref()) {
                build.file(path);
            }
        }
    }

    build.compile("tempr_parser");

    for directory in ["shim", "vendor"] {
        println!("cargo::rerun-if-changed={directory}");
    }
}
