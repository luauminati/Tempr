use std::fs;

const INCLUDES: [&str; 2] =
    ["vendor/luau/Ast/include", "vendor/luau/Common/include"];
const SOURCES: [&str; 3] =
    ["shim", "vendor/luau/Ast/src", "vendor/luau/Common/src"];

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
