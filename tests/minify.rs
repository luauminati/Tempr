use tempr::{Error, minify};

fn assert_minifies(cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(minify(source).as_deref(), Ok(*expected), "{source}");
        assert_eq!(minify(expected).as_deref(), Ok(*expected), "{expected}");
    }
}

#[test]
fn spaces_stay_only_between_tokens_that_would_merge() {
    assert_minifies(&[
        ("local a = 1 .. 2", "local a=1 ..2"),
        ("return a .. ...", "return a.. ..."),
        ("return a .. 0.5", "return a..0.5"),
        ("return - -a - -b", "return- -a- -b"),
        (
            "return a[ [[b\\c\\d\\e\\f]] ]",
            "return a[ [[b\\c\\d\\e\\f]]]",
        ),
        ("type A<T> = T", "type A<T> =T"),
        ("return `{ {} }{a}`", "return`{ {}}{a}`"),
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
