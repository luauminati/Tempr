use std::{
    fs,
    io::Write,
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
