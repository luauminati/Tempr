use tempr::{Error, minify};

fn assert_minifies(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(minify(source).as_deref(), Ok(*expected), "{source}");
        assert_eq!(minify(expected).as_deref(), Ok(*expected), "{expected}");
    }
}

#[test]
fn calls_lose_the_parentheses_of_a_string_or_table() {
    assert_minifies(&[
        ("print('hi')", "print\"hi\""),
        ("print({})", "print{}"),
        ("print(`hi`)", "print\"hi\""),
        ("print(((\"hi\")))", "print\"hi\""),
        ("print([[a]]).b('c'):d({ 1 })", "print\"a\".b\"c\":d{1}"),
        ("print( -- comment\n'hi')", "print\"hi\""),
        ("f<<number>>('x')", "f<<number>>\"x\""),
        ("return (a or b)('x')", "return(a or b)\"x\""),
    ]);
}

#[test]
fn other_calls_keep_their_parentheses() {
    assert_minifies(&[
        ("print()", "print()"),
        ("print('a', 'b')", "print(\"a\",\"b\")"),
        ("print('a' .. 'b')", "print(\"a\"..\"b\")"),
        ("print(`{a}`)", "print(`{a}`)"),
        ("print(#'a')", "print(#\"a\")"),
        ("print(('a'):rep(2))", "print((\"a\"):rep(2))"),
        ("print((f()))", "print((f()))"),
        ("print(({}).a)", "print(({}).a)"),
        ("type A = typeof('a')", "type A=typeof(\"a\")"),
        ("type A = ('a') -> ()", "type A=(\"a\")->()"),
    ]);
}

#[test]
fn semicolons_stay_only_before_a_possible_call() {
    assert_minifies(&[
        ("a = 1; b = 2;", "a=1 b=2"),
        ("a();b();return;", "a()b()return"),
        ("a = b;(c or d)()", "a=b;(c or d)()"),
        ("a();-- comment\n(c or d)()", "a();(c or d)()"),
        ("a = 1 + -b.c;(c or d)()", "a=1+-b.c;(c or d)()"),
        ("repeat until a;(c or d)()", "repeat until a;(c or d)()"),
        ("a = 1;(c or d)()", "a=1(c or d)()"),
        ("a = nil;(c or d)()", "a=nil(c or d)()"),
        ("a = 'b';(c or d)()", "a=\"b\"(c or d)()"),
        ("a = {};(c or d)()", "a={}(c or d)()"),
        ("a = b :: T;(c or d)()", "a=b::T(c or d)()"),
        ("local a;(c or d)()", "local a(c or d)()"),
        ("local a: T;(c or d)()", "local a:T(c or d)()"),
        ("do end;(c or d)()", "do end(c or d)()"),
    ]);
}

#[test]
fn spaces_stay_only_between_tokens_that_would_merge() {
    assert_minifies(&[
        ("local a = 1 .. 2", "local a=1 ..2"),
        ("return a .. ...", "return a.. ..."),
        ("return a .. 0.5", "return a.. .5"),
        ("return - -a - -b", "return- -a- -b"),
        (
            "return a[ [[b\\c\\d\\e\\f]] ]",
            "return a[ [[b\\c\\d\\e\\f]]]",
        ),
        ("type A<T> = T", "type A<T> =T"),
        ("return `{ {} }{a}`", "return`{ {}}{a}`"),
        ("if (a) then return 'b' end", "if a then return\"b\"end"),
    ]);
}

#[test]
fn tables_lose_their_last_separator() {
    assert_minifies(&[
        ("return { a, b, }", "return{a,b}"),
        ("return { a; [1] = b; }", "return{a;[1]=b}"),
        ("type A = { a: b, c: d, }", "type A={a:b,c:d}"),
        (
            "return { function() a(); b() end; c }",
            "return{function()a()b()end;c}",
        ),
    ]);
}

#[test]
fn comments_are_removed_and_shebangs_stay() {
    assert_minifies(&[
        ("--!strict\nlocal a --[[ b ]] = 1 -- c", "local a=1"),
        ("-- only a comment", ""),
        ("#!/bin/luau\r\nreturn  1", "#!/bin/luau\nreturn 1"),
    ]);
}

#[test]
fn parentheses_stay_only_where_they_matter() {
    assert_minifies(&[
        ("(a).b = (c.d).e", "a.b=c.d.e"),
        ("(a)()", "a()"),
        ("a = b;(c)()", "a=b c()"),
        ("return (a()).b, (a())", "return a().b,(a())"),
        ("return ((a()))", "return(a())"),
        ("local a = (b())", "local a=b()"),
        ("local a, c = (b())", "local a,c=(b())"),
        ("a((b()), (b()))", "a(b(),(b()))"),
        ("return { (a()), b = (a()) }", "return{a(),b=a()}"),
        ("return { (a()), (a()) }", "return{a(),(a())}"),
        ("for a in (b()) do end", "for a in(b())do end"),
        ("return (...)", "return(...)"),
        ("return ({}).a, ('a'):b()", "return({}).a,(\"a\"):b()"),
    ]);
}

#[test]
fn syntax_errors_have_positions() {
    assert!(matches!(
        minify("#!/bin/luau\nlocal ="),
        Err(Error::Syntax {
            line: 2,
            column: 7,
            ..
        })
    ));
}
