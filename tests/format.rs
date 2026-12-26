use tempr::{Error, IndentStyle, Options, format};

fn formatted(source: &str) -> String {
    let result = format(source, Options::default()).unwrap();
    let again = format(&result, Options::default()).unwrap();
    assert_eq!(result, again, "formatting is not idempotent");
    result
}

fn assert_formats(source: &str, expected: &str) {
    assert_eq!(formatted(source), expected);
}

fn assert_returns(source: &str, expected: &str) {
    assert_formats(
        &format!("return {source}"),
        &format!("return {expected}\n"),
    );
}

fn assert_formats_without_types(source: &str, expected: &str) {
    let options = Options {
        remove_types: true,
        ..Options::default()
    };
    assert_eq!(format(source, options).as_deref(), Ok(expected));
    assert_formats(expected, expected);
}

macro_rules! fixture_tests {
    ($($name:ident: $file:literal,)*) => {
        $(
            #[test]
            fn $name() {
                assert_formats(
                    include_str!(concat!("fixtures/", $file, ".luau")),
                    include_str!(concat!(
                        "fixtures/",
                        $file,
                        ".formatted.luau"
                    )),
                );
            }
        )*
    };
}

fixture_tests! {
    statements: "layout",
    loops: "loops",
    calls: "calls",
    closures: "closures",
    operators: "operators",
    spacing: "spacing",
    strings: "strings",
    comments: "comments",
    comments_in_containers: "container-comments",
    types: "types",
    long_types: "long-types",
    luau_extensions: "extensions",
    classes: "classes",
}

#[test]
fn interpolated_tables_stay_apart_from_the_brace() {
    let cases = [
        ("`{ {} }`", "`{ {}}`"),
        ("`{({ 1 })}`", "`{ { 1 }}`"),
        ("`{(({}))}`", "`{ {}}`"),
        ("`{({}) == a}`", "`{ {} == a}`"),
        ("`{ {} :: T }`", "`{ {} :: T}`"),
        ("`{({} :: T)}`", "`{({} :: T)}`"),
        ("`{({})[1]}`", "`{({})[1]}`"),
        ("`{`{({})}`}`", "`{`{ {}}`}`"),
        ("`{(-- 1\n{})}`", "`{ { -- 1\n}}`"),
    ];

    for (source, expected) in cases {
        assert_returns(source, expected);
    }
}

#[test]
fn open_ended_operands_keep_their_parentheses() {
    let cases = [
        (
            "(not if a then 1 else 2) or 3",
            "(not if a then 1 else 2) or 3",
        ),
        (
            "(-a ^ if b then 1 else 2) + 3",
            "(-a ^ if b then 1 else 2) + 3",
        ),
        ("(not a :: T) < b", "(not a :: T) < b"),
        ("(not a) or b", "not a or b"),
    ];

    for (source, expected) in cases {
        assert_returns(source, expected);
    }
}

#[test]
fn minus_signs_never_start_a_comment() {
    let cases = [
        ("- -a", "- -a"),
        ("-(-1)", "-(-1)"),
        ("#(-1)", "#-1"),
        ("-(--[[c]] a)", "- --[[c]] a"),
        ("-((--[[c]] a)) ^ 2", "- --[[c]] a ^ 2"),
    ];

    for (source, expected) in cases {
        assert_returns(source, expected);
    }
}

#[test]
fn leading_type_operators_stay_where_they_matter() {
    let cases = [
        ("local a: | T", "local a: | T\n"),
        ("local a: | T | U", "local a: T | U\n"),
        (
            "type A = () -> | () -> () | T",
            "type A = () -> | () -> () | T\n",
        ),
        ("type A = () -> () & T", "type A = () -> () & T\n"),
    ];

    for (source, expected) in cases {
        assert_formats(source, expected);
    }
}

#[test]
fn method_type_arguments_stay_on_one_line() {
    let options = Options {
        column_width: 30,
        ..Options::default()
    };

    assert_eq!(
        format("a = b:packed_types<<(string,number)>>(1)", options).unwrap(),
        "a =\n  b:packed_types<<(string, number)>>(\n    1\n  )\n"
    );
}

#[test]
fn moved_comments_keep_their_order() {
    let cases = [
        ("a = -- 1\nb -- 2", "a = b -- 1\n-- 2\n"),
        ("f(({ -- 1\n}))", "f({ -- 1\n})\n"),
        (
            "a = (b -- 1\n) -- 2\n''",
            "a = (b)( -- 1\n  -- 2\n  \"\"\n)\n",
        ),
        ("return (--[[1]] (a))", "return --[[1]] a\n"),
        ("f --[[1]] (a)", "f --[[1]] (a)\n"),
        ("a = b\n-- 1\n;", "a = b\n-- 1\n"),
    ];

    for (source, expected) in cases {
        assert_formats(source, expected);
    }
}

#[test]
fn tabs_indent_at_the_configured_width() {
    let options = Options {
        indent_style: IndentStyle::Tabs,
        indent_width: 4,
        column_width: 20,
        ..Options::default()
    };

    assert_eq!(
        format("if a then call(first, second) end", options).unwrap(),
        "if a then\n\tcall(\n\t\tfirst,\n\t\tsecond\n\t)\nend\n"
    );
}

#[test]
fn long_lines_wrap_by_construct() {
    let options = Options {
        column_width: 24,
        ..Options::default()
    };

    for (source, expected) in [
        (
            "while firstCondition and second do end",
            "while\n  firstCondition\n  and second\ndo\nend\n",
        ),
        (
            "local first, second = firstValue, 2",
            "local first, second =\n  firstValue, 2\n",
        ),
        (
            "return if first then 1 elseif second then 2 else 3",
            "return if first\n  then 1\n  elseif second then 2\n  else 3\n",
        ),
    ] {
        assert_eq!(format(source, options).unwrap(), expected);
    }
}

#[test]
fn width_counts_utf16_units() {
    let options = Options {
        column_width: 20,
        ..Options::default()
    };

    let fits = "print(\"😀😀\", 1, 23)\n";
    assert_eq!(format(fits, options).unwrap(), fits);

    let too_long = "print(\"😀😀\", 1, 234)\n";
    assert_ne!(format(too_long, options).unwrap(), too_long);
}

#[test]
fn line_endings_and_shebangs_are_normalized() {
    assert_eq!(
        formatted("\u{feff}#!/bin/luau\r\nlocal x=1 -- one\r\nreturn x"),
        "#!/bin/luau\nlocal x = 1 -- one\nreturn x\n"
    );
    assert_eq!(formatted(""), "");
}

#[test]
fn syntax_errors_have_positions() {
    let position = |source| match format(source, Options::default()) {
        Err(Error::Syntax { line, column, .. }) => (line, column),
        result => panic!("expected a syntax error, got {result:?}"),
    };

    assert_eq!(position("local x\nlocal ="), (2, 7));
    assert_eq!(position("return 1\n\0return 2"), (2, 1));
    assert_eq!(position("#!/bin/luau\nlocal ="), (2, 7));
}

#[test]
fn hostile_nesting_does_not_overflow_the_stack() {
    let nested = |depth| {
        let functions = "return function() ".repeat(depth);
        format!("{functions}{}", "end ".repeat(depth))
    };

    let format_on_small_stack = |source: String| {
        std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(move || format(&source, Options::default()))
            .unwrap()
            .join()
            .unwrap()
    };

    assert!(format_on_small_stack(nested(300)).is_ok());
    assert!(matches!(
        format_on_small_stack(nested(5000)),
        Err(Error::Syntax { .. })
    ));
}

#[test]
fn out_of_range_options_are_rejected() {
    for (indent_width, column_width) in [(0, 80), (17, 80), (2, 19), (2, 1001)]
    {
        let options = Options {
            indent_width,
            column_width,
            ..Options::default()
        };
        assert_eq!(format("", options), Err(Error::InvalidOptions));
    }
}

#[test]
fn types_can_be_removed() {
    assert_formats_without_types(
        include_str!("fixtures/removed-types.luau"),
        include_str!("fixtures/removed-types.formatted.luau"),
    );
}

#[test]
fn removed_types_leave_only_needed_parentheses() {
    let cases = [
        ("return (a :: T).b", "return a.b\n"),
        ("return ((a :: any) :: T):b()", "return a:b()\n"),
        ("return ({} :: T).b", "return ({}).b\n"),
        ("return (a).b", "return (a).b\n"),
        ("class A public b: T end", "class A\n  public b\nend\n"),
        ("return f() :: T", "return (f())\n"),
        ("f<<\nT\n>>(1)", "f(1)\n"),
        ("return (f() :: any) :: T", "return (f())\n"),
        ("return\n-- 1\nf() :: T, 1", "return\n  -- 1\n  f(),\n  1\n"),
    ];

    for (source, expected) in cases {
        assert_formats_without_types(source, expected);
    }
}

#[test]
fn removed_types_still_separate_statements() {
    let cases = [
        ("a = b :: T\n(c or d)()", "a = b;\n(c or d)()\n"),
        ("type T = U;(c or d)()", "(c or d)()\n"),
        ("do type T = U;(c or d)() end", "do\n  (c or d)()\nend\n"),
        ("export type T = U", "export type T = nil\n"),
    ];

    for (source, expected) in cases {
        assert_formats_without_types(source, expected);
    }
}

#[test]
fn moved_comments_leave_a_settled_layout() {
    let cases = [
        ("f(a == -- 1\nb)", "f(\n  a == b -- 1\n)\n"),
        ("type A = -- 1\nT | U", "type A =\n  | T\n  | U -- 1\n"),
    ];

    for (source, expected) in cases {
        assert_formats(source, expected);
    }
}

#[test]
fn moved_comments_take_whole_blocks_along() {
    let options = Options {
        column_width: 30,
        ..Options::default()
    };
    let source = "proptab.vec3compsum = function -- 1
(vec: vector) if a then b() end end";
    let expected = "\
proptab.vec3compsum =
  function( -- 1
    vec: vector
  )
    if a then
      b()
    end
  end
";

    assert_eq!(format(source, options).as_deref(), Ok(expected));
}

#[test]
fn wrapped_tables_do_not_change_the_operators_around_them() {
    let options = Options {
        column_width: 22,
        ..Options::default()
    };
    let expected = "assert(f({ 1 }) < f({\n  1,\n  2,\n  3,\n}))\n";

    let result = format("assert(f({1}) < f({1,2,3}))", options).unwrap();
    assert_eq!(result, expected);
    assert_eq!(format(&result, options).as_deref(), Ok(expected));
}
