use tempr::{Error, MinifyOptions, RenameMode, minify};

const SHORTEST_NAMES: MinifyOptions = MinifyOptions {
    rename_locals: Some(RenameMode::Shortest),
    remove_types: false,
};

const UNIQUE_NAMES: MinifyOptions = MinifyOptions {
    rename_locals: Some(RenameMode::Unique),
    remove_types: false,
};

const REMOVE_TYPES: MinifyOptions = MinifyOptions {
    rename_locals: None,
    remove_types: true,
};

fn assert_minifies(cases: &[(&str, &str)]) {
    assert_minifies_with(MinifyOptions::default(), cases);
}

fn assert_minifies_with(options: MinifyOptions, cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        let minify = |source| minify(source, options);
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
        ("((f())):g()", "f():g()"),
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
        ("return `{({})}`", "return`{ {}}`"),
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
fn locals_get_short_names() {
    assert_minifies_with(
        SHORTEST_NAMES,
        &[
            (
                "local first = second return first",
                "local a=second return a",
            ),
            (
                "local function f(x, ...) return f(x, ...) end",
                "local function a(b,...)return a(b,...)end",
            ),
            (
                "for index = 1, 2 do print(index) end",
                "for a=1,2 do print(a)end",
            ),
            (
                "for key, value in t do print(value, key) end",
                "for a,b in t do print(b,a)end",
            ),
            (
                "repeat local done = f() until done",
                "repeat local a=f()until a",
            ),
        ],
    );
}

#[test]
fn locals_share_names_unless_both_are_used() {
    assert_minifies_with(
        SHORTEST_NAMES,
        &[
            (
                "local x = 1 local y = x return y",
                "local a=1 local a=a return a",
            ),
            (
                "local x = 1 local y = x return x + y",
                "local a=1 local b=a return a+b",
            ),
            (
                "local x = 1 do local y = 2 f(y) end return x",
                "local a=1 do local a=2 f(a)end return a",
            ),
            (
                "local x = 1 do local y = 2 f(x) end return x",
                "local a=1 do local b=2 f(a)end return a",
            ),
            (
                "do local x local y = function() local z return x end end",
                "do local a local a=function()local b return a end end",
            ),
        ],
    );
}

#[test]
fn some_names_stay() {
    assert_minifies_with(
        SHORTEST_NAMES,
        &[
            ("local x = a return b(x)", "local c=a return b(c)"),
            ("local x = {} x.y = x['z']", "local a={}a.y=a[\"z\"]"),
            (
                "local x = {} function x:y() return self, x end",
                "local a={}function a:y()return self,a end",
            ),
            (
                "export local x = 1 local y = x",
                "export local x=1 local a=x",
            ),
        ],
    );
}

#[test]
fn unique_names_are_never_reused() {
    assert_minifies_with(
        UNIQUE_NAMES,
        &[
            (
                "local x = 1 local x = x do local y = x end",
                "local L1_=1 local L2_=L1_ do local L3_=L2_ end",
            ),
            (
                "local function f(x, ...) return f(x) end local y",
                "local function L1_(L2_,...)return L1_(L2_)end local L3_",
            ),
            (
                "export local x = 1 local y function y:z() return self end",
                "export local x=1 local L1_ function L1_:z()return self end",
            ),
        ],
    );
}

#[test]
fn unique_names_occur_nowhere_else() {
    assert_minifies_with(
        UNIQUE_NAMES,
        &[
            ("local x = L1_", "local L2_=L1_"),
            ("local x = y.XL1_a", "local L2_=y.XL1_a"),
            ("local x = 'L1_L2_'", "local L3_=\"L1_L2_\""),
            ("local x = L1 .. L_ .. L10_", "local L1_=L1..L_..L10_"),
            ("local x = 1 -- L1_", "local L1_=1"),
        ],
    );
}

#[test]
fn types_follow_renamed_modules() {
    assert_minifies_with(
        SHORTEST_NAMES,
        &[
            (
                "local Module = require(m) local x: Module.Type = Module.x",
                "local a=require(m)local a:a.Type=a.x",
            ),
            (
                "local x = 1 type T = typeof(x)",
                "local a=1 type T=typeof(a)",
            ),
        ],
    );
}

#[test]
fn types_are_removed() {
    assert_minifies_with(
        REMOVE_TYPES,
        &[
            ("local x: number, y: { T } = 1, a", "local x,y=1,a"),
            (
                "local function f<T, U...>(x: T, ...: U...): (T, U...) end",
                "local function f(x,...)end",
            ),
            ("type T = number; export type U = T return x", "return x"),
            ("export type T = number x()", "x()export type T=nil"),
            ("export type T = number", "export type T=nil"),
            ("type function f(x: T) return x :: T end x()", "x()"),
            ("for i: number = 1, 2 do end", "for i=1,2 do end"),
            ("return x :: T, (x :: T).y", "return x,x.y"),
            ("return x :: | A | B", "return x"),
            (
                "return f<<T>>(x), x:f<<T>>('a'), x:f<<T>>(1)",
                "return f(x),x:f\"a\",x:f(1)",
            ),
            ("return x:f<<A<B>>>{}, x:f<<T>>(y)", "return x:f{},x:f(y)"),
            ("return -x :: T + y :: T", "return-x+y"),
            ("x = (nil :: any) :: T", "x=nil"),
            ("return ({} :: T).x, ({} :: T)", "return({}).x,{}"),
            ("return x and (-y :: T)", "return x and-y"),
        ],
    );
}

#[test]
fn removed_casts_keep_the_number_of_values() {
    assert_minifies_with(
        REMOVE_TYPES,
        &[
            ("return f() :: T", "return(f())"),
            ("return (f() :: T)", "return(f())"),
            ("return (f()) :: T", "return(f())"),
            ("return ... :: T", "return(...)"),
            ("return f() :: T, 1", "return f(),1"),
            ("return f(g() :: T) :: T", "return(f((g())))"),
            ("local x = f() :: T", "local x=f()"),
            ("local x, y = f() :: T", "local x,y=(f())"),
            ("return { f() :: T, g() :: T }", "return{f(),(g())}"),
            ("return (f() :: T).x", "return f().x"),
            ("return (f() :: any) :: T", "return(f())"),
            ("return ((f()) :: any) :: T", "return(f())"),
        ],
    );
}

#[test]
fn removed_types_leave_semicolons_between_calls() {
    assert_minifies_with(
        REMOVE_TYPES,
        &[
            ("a = b :: T;(c or d)()", "a=b;(c or d)()"),
            ("a = b :: T\n(c or d)()", "a=b;(c or d)()"),
            ("a = b type T = U;(c or d)()", "a=b;(c or d)()"),
            ("type T = U;(c or d)()", "(c or d)()"),
            ("local a: T;(c or d)()", "local a(c or d)()"),
        ],
    );
}

#[test]
fn syntax_errors_have_positions() {
    assert!(matches!(
        minify("#!/bin/luau\nlocal =", MinifyOptions::default()),
        Err(Error::Syntax {
            line: 2,
            column: 7,
            ..
        })
    ));
}

#[test]
fn removed_casts_still_end_conditionals() {
    assert_minifies_with(
        REMOVE_TYPES,
        &[
            (
                "return if a then b else c :: T :: T and d",
                "return(if a then b else c)and d",
            ),
            (
                "return if a then b else c :: T and d",
                "return if a then b else c and d",
            ),
            (
                "return 1 + if a then b else c :: T :: T",
                "return 1+(if a then b else c)",
            ),
        ],
    );
}

#[test]
fn return_types_in_parentheses_are_removed_whole() {
    assert_minifies_with(
        REMOVE_TYPES,
        &[
            ("function f(): (T) | {} end", "function f()end"),
            ("function f(): (T)? g() end", "function f()g()end"),
            ("type A = () -> (T)? a = 1", "a=1"),
            ("local a: () -> (T)? = b", "local a=b"),
        ],
    );
}

#[test]
fn short_names_never_hide_a_type_prefix() {
    assert_minifies_with(
        SHORTEST_NAMES,
        &[(
            "local name = 1 local other: a.T = name",
            "local b=1 local b:a.T=b",
        )],
    );
}

#[test]
fn classes_keep_the_names_they_need() {
    assert_minifies_with(
        MinifyOptions {
            remove_types: true,
            ..SHORTEST_NAMES
        },
        &[
            (
                "class Point public x: number \
                 function __init(self, x: number) self.x = x end end",
                "class Point public x function __init(self,a)self.x=a end end",
            ),
            (
                "class Point function at(x) return x end end",
                "class Point function at(a)return a end end",
            ),
            (
                "local base = 1 open class A end class B extends A end",
                "local a=1 open class A end class B extends A end",
            ),
        ],
    );
}
