use tempr::{Error, Options, format};

fn formatted(source: &str) -> String {
    let result = format(source, Options::default()).unwrap();
    let again = format(&result, Options::default()).unwrap();
    assert_eq!(result, again, "formatting is not idempotent");
    result
}

fn assert_formats(source: &str, expected: &str) {
    assert_eq!(formatted(source), expected);
}

#[test]
fn statements_get_their_own_lines() {
    for (source, expected) in [
        ("local x=1 local y=2", "local x = 1\nlocal y = 2\n"),
        ("do local x=1 end", "do\n  local x = 1\nend\n"),
        ("f(a,b) return a.b", "f(a, b)\nreturn a.b\n"),
        ("local t={a,b;c}", "local t = { a, b; c }\n"),
        ("return a-b,-a,not a", "return a - b, -a, not a\n"),
        ("a:b() x+=1", "a:b()\nx += 1\n"),
        ("return -(-a), - -a", "return -(-a), - -a\n"),
    ] {
        assert_formats(source, expected);
    }
}

#[test]
fn long_lines_wrap_by_construct() {
    let options = Options {
        column_width: 24,
        ..Options::default()
    };

    for (source, expected) in [
        (
            "call(firstArgument, second)",
            "call(\n  firstArgument, second\n)\n",
        ),
        (
            "return {firstArgument, second}",
            "return {\n  firstArgument, second\n}\n",
        ),
    ] {
        assert_eq!(format(source, options).unwrap(), expected);
    }
}

#[test]
fn syntax_errors_have_positions() {
    let position = |source| match format(source, Options::default()) {
        Err(Error::Syntax { line, column, .. }) => (line, column),
        result => panic!("expected a syntax error, got {result:?}"),
    };

    assert_eq!(position("local x\nlocal ="), (2, 7));
}

#[test]
fn out_of_range_options_are_rejected() {
    for (indent_width, column_width) in [(0, 80), (17, 80), (2, 19), (2, 1001)]
    {
        let options = Options {
            indent_width,
            column_width,
        };
        assert_eq!(format("", options), Err(Error::InvalidOptions));
    }
}
