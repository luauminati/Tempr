use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tempr"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    // A rejected command line exits without reading its input.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

#[test]
fn standard_streams_are_formatted() {
    let result = run(&["-", "--indent-width", "4"], "if x then y() end");

    assert_eq!(result.stdout, b"if x then\n    y()\nend\n");
    assert_eq!(result.status.code(), Some(0));
}

#[test]
fn minify_replaces_formatting() {
    let result = run(&["-", "--minify"], "print( 'hi' ) -- greet");

    assert_eq!(result.stdout, b"print\"hi\"");
    assert_eq!(result.status.code(), Some(0));
}

#[test]
fn minify_options_remove_types_and_names() {
    let options = [
        "-",
        "--minify",
        "--rename-locals",
        "unique",
        "--remove-types",
    ];
    let result = run(&options, "local text: string = 1 print(text)");

    assert_eq!(result.stdout, b"local L1_=1 print(L1_)");
}

#[test]
fn types_can_be_removed_without_minifying() {
    let result = run(&["-", "--remove-types"], "local x: T = y :: T");

    assert_eq!(result.stdout, b"local x = y\n");
}

#[test]
fn check_reports_through_the_exit_code() {
    assert_eq!(run(&["-", "--check"], "return 1\n").status.code(), Some(0));
    assert_eq!(run(&["-", "--check"], "return  1").status.code(), Some(1));
    assert_eq!(run(&["-", "--check"], "return =").status.code(), Some(2));
}

#[test]
fn files_are_written_beside_the_input_by_default() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.luau");
    fs::write(&input, "return  1").unwrap();

    assert!(run(&[input.to_str().unwrap()], "").status.success());

    let output = directory.path().join("input.formatted.luau");
    assert_eq!(fs::read_to_string(output).unwrap(), "return 1\n");
    assert_eq!(fs::read_to_string(input).unwrap(), "return  1");
}

#[test]
fn invalid_syntax_keeps_the_destination() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("output.luau");
    let path = output.to_str().unwrap();
    fs::write(&output, "original").unwrap();

    assert!(!run(&["-", "-o", path], "local =").status.success());
    assert_eq!(fs::read_to_string(&output).unwrap(), "original");

    assert!(run(&["-", "-o", path], "return  1").status.success());
    assert_eq!(fs::read_to_string(&output).unwrap(), "return 1\n");
}

fn create_folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();

    for (name, contents) in files {
        let path = folder.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    folder
}

fn read(folder: &Path, name: &str) -> String {
    fs::read_to_string(folder.join(name)).unwrap()
}

#[test]
fn folders_are_formatted_in_place() {
    let folder = create_folder(&[
        ("first.luau", "return  1"),
        ("nested/second.lua", "return  2"),
        ("notes.txt", "return  3"),
        (".hidden/third.luau", "return  4"),
    ]);
    let result = run(&[folder.path().to_str().unwrap()], "");

    assert_eq!(result.status.code(), Some(0));
    assert_eq!(read(folder.path(), "first.luau"), "return 1\n");
    assert_eq!(read(folder.path(), "nested/second.lua"), "return 2\n");
    assert_eq!(read(folder.path(), "notes.txt"), "return  3");
    assert_eq!(read(folder.path(), ".hidden/third.luau"), "return  4");
}

#[test]
fn folders_can_be_written_elsewhere() {
    let folder = create_folder(&[
        ("first.luau", "return  1"),
        ("nested/second.luau", "return 2\n"),
    ]);
    let output = tempfile::tempdir().unwrap();
    let output = output.path().join("output");
    let arguments = [
        folder.path().to_str().unwrap(),
        "-o",
        output.to_str().unwrap(),
    ];

    assert_eq!(run(&arguments, "").status.code(), Some(0));
    assert_eq!(read(folder.path(), "first.luau"), "return  1");
    assert_eq!(read(&output, "first.luau"), "return 1\n");
    assert_eq!(read(&output, "nested/second.luau"), "return 2\n");
}

#[test]
fn check_lists_the_files_of_a_folder_that_would_change() {
    let folder = create_folder(&[
        ("changed.luau", "return  1"),
        ("unchanged.luau", "return 2\n"),
    ]);
    let result = run(&[folder.path().to_str().unwrap(), "--check"], "");
    let changed = folder.path().join("changed.luau");
    let listed = String::from_utf8(result.stdout).unwrap();

    assert_eq!(result.status.code(), Some(1));
    assert_eq!(listed.trim_end(), changed.to_str().unwrap());
    assert_eq!(read(folder.path(), "changed.luau"), "return  1");
}

#[test]
fn invalid_files_do_not_stop_a_folder() {
    let folder = create_folder(&[
        ("invalid.luau", "local ="),
        ("valid.luau", "return  1"),
    ]);
    let result = run(&[folder.path().to_str().unwrap()], "");
    let errors = String::from_utf8(result.stderr).unwrap();

    assert_eq!(result.status.code(), Some(2));
    assert!(errors.contains("invalid.luau"));
    assert_eq!(read(folder.path(), "invalid.luau"), "local =");
    assert_eq!(read(folder.path(), "valid.luau"), "return 1\n");
}

#[test]
fn lossy_options_keep_the_files_of_a_folder() {
    let folder = create_folder(&[("typed.luau", "local x: T = 1\n")]);

    for option in ["--minify", "--remove-types"] {
        let result = run(&[folder.path().to_str().unwrap(), option], "");

        assert_eq!(result.status.code(), Some(2));
        assert_eq!(read(folder.path(), "typed.luau"), "local x: T = 1\n");
    }
}

#[test]
fn deeply_nested_files_of_a_folder_do_not_overflow() {
    let nested = format!("return {}1{}", "{".repeat(150), "}".repeat(150));
    let folder = create_folder(&[("nested.luau", &nested)]);
    let result = run(&[folder.path().to_str().unwrap()], "");

    assert_eq!(result.status.code(), Some(0));
}

#[test]
fn invalid_command_lines_are_reported() {
    for arguments in [
        &["-", "--column-width", "0"][..],
        &["-", "--indent-width", "x"],
        &["-", "--output"],
        &["-", "--unknown"],
        &["-", "--rename-locals", "unique"],
        &["-", "--minify", "--rename-locals", "longest"],
        &["-", "-"],
        &[],
    ] {
        let result = run(arguments, "return 1");
        assert_eq!(result.status.code(), Some(2));
        assert!(!result.stderr.is_empty());
    }
}
