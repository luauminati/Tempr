use luau_parser::{
    Error,
    tree::{BinaryOp, ExprKind, StatKind, UnaryOp, parse},
};

fn statements(source: &str) -> Vec<StatKind> {
    let chunk = parse(source.as_bytes()).unwrap();
    let StatKind::Block(statements) = chunk.root.kind else {
        panic!("the root is a block");
    };

    statements
        .into_iter()
        .map(|statement| statement.kind)
        .collect()
}

#[test]
fn locals_are_declared_once_and_referenced_by_id() {
    let chunk = parse(b"local x = 1\nlocal x = x + 1\nreturn x").unwrap();
    let names: Vec<_> = chunk.locals.iter().map(|l| l.name.as_str()).collect();

    assert_eq!(names, ["x", "x"]);
    assert_eq!(chunk.locals[1].location.begin.line, 1);
}

#[test]
fn operators_decode_to_enums() {
    let [StatKind::Return(values)] = &statements("return -a .. b, not c")[..]
    else {
        panic!("one return");
    };

    let ExprKind::Binary { op, left, .. } = &values[0].kind else {
        panic!("a binary expression");
    };
    assert_eq!(*op, BinaryOp::Concat);
    assert!(matches!(
        left.kind,
        ExprKind::Unary {
            op: UnaryOp::Minus,
            ..
        }
    ));
    assert!(matches!(
        values[1].kind,
        ExprKind::Unary {
            op: UnaryOp::Not,
            ..
        }
    ));
}

#[test]
fn compound_assignment_keeps_its_operator() {
    let [StatKind::CompoundAssign { op, .. }] = &statements("x //= 2")[..]
    else {
        panic!("one compound assignment");
    };

    assert_eq!(*op, BinaryOp::FloorDiv);
}

#[test]
fn numbers_keep_exact_bits_and_strings_keep_bytes() {
    let source = b"return 0.1, \"\\255\\0\"";
    let chunk = parse(source).unwrap();
    let StatKind::Block(statements) = chunk.root.kind else {
        panic!("the root is a block");
    };
    let StatKind::Return(values) = &statements[0].kind else {
        panic!("a return");
    };

    let ExprKind::Number(number) = values[0].kind else {
        panic!("a number");
    };
    assert_eq!(number.to_bits(), 0.1_f64.to_bits());
    assert!(matches!(&values[1].kind, ExprKind::String(bytes)
        if bytes == &[255, 0]));
}

#[test]
fn declarations_and_typed_syntax_have_their_own_nodes() {
    let kinds = statements(
        "type T = number\ntype function f() return nil end\n\
         declare x: number\nreturn `a{1}b`, f<<number>>",
    );

    assert!(matches!(kinds[0], StatKind::TypeDeclaration));
    assert!(matches!(kinds[1], StatKind::TypeDeclaration));
    assert!(matches!(kinds[2], StatKind::Other));
    let StatKind::Return(values) = &kinds[3] else {
        panic!("a return");
    };
    let ExprKind::InterpolatedString {
        texts,
        values: parts,
    } = &values[0].kind
    else {
        panic!("an interpolated string");
    };
    assert_eq!(texts, &[b"a".to_vec(), b"b".to_vec()]);
    assert_eq!(parts.len(), 1);
    assert!(matches!(values[1].kind, ExprKind::Instantiate(_)));
}

#[test]
fn every_syntax_error_is_reported_with_one_based_positions() {
    let Err(Error::Syntax(errors)) = parse(b"local x =\nlocal") else {
        panic!("a syntax error");
    };

    assert!(errors.len() > 1);
    assert!(errors.iter().all(|error| error.line == 2));
}

#[test]
fn classes_have_no_node_of_their_own() {
    let kinds = statements("class Point\npublic x: number\nend");

    assert!(matches!(kinds[..], [StatKind::Other]));
}

#[test]
fn class_stays_usable_as_a_name() {
    let kinds = statements("class = 1\nclass('Point')\nlocal class = class");

    assert!(matches!(
        kinds[..],
        [
            StatKind::Assign { .. },
            StatKind::Expression(_),
            StatKind::Local { .. }
        ]
    ));
}

#[test]
fn hostile_nesting_is_rejected_without_overflowing_the_stack() {
    let depth = 100_000;
    let source = format!("return {}1{}", "(".repeat(depth), ")".repeat(depth));

    let result = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || parse(source.as_bytes()).map(|_| ()))
        .unwrap()
        .join()
        .unwrap();

    assert!(result.is_err());
}

#[test]
fn long_operator_and_index_chains_do_not_overflow_the_stack() {
    let length = 200_000;
    let sources = [
        format!("return a{}", ".b".repeat(length)),
        format!("return 1{}", " + 1".repeat(length)),
        format!("return x{}", " .. x".repeat(length)),
    ];

    for source in sources {
        let outcome = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || parse(source.as_bytes()).map(|_| ()))
            .unwrap()
            .join();

        assert!(outcome.is_ok(), "parsing a long chain panicked");
    }
}
