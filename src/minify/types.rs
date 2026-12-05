use crate::{
    parser::{Node, NodeKind},
    syntax::{Syntax, Token, TypeSpan},
};
use std::{collections::HashSet, mem};

/// Removes everything that only the type checker uses:
///
/// ```lua
/// type Pair = { number }
/// local function first(pair: Pair): number
///   return pair[1] :: number
/// end
/// ```
pub fn remove(syntax: &mut Syntax<'_>) {
    let limiting_casts: HashSet<_> = (0..syntax.nodes.len())
        .filter(|index| needs_parentheses(&syntax.nodes, *index))
        .map(|index| syntax.nodes[index].offset as usize)
        .collect();

    let tokens = mem::take(&mut syntax.tokens);
    let types = mem::take(&mut syntax.types);
    syntax.tokens = tokens_without_types(tokens, &types, &limiting_casts);
    syntax.nodes = nodes_without_types(&syntax.nodes);
}

fn needs_parentheses(nodes: &[Node], cast: usize) -> bool {
    nodes[cast].kind == NodeKind::Cast
        && nodes[cast].value != 0
        && nodes[cast + 1].kind != NodeKind::Group
}

fn tokens_without_types<'a>(
    tokens: Vec<Token<'a>>,
    types: &[TypeSpan],
    limiting_casts: &HashSet<usize>,
) -> Vec<Token<'a>> {
    let mut remaining = Vec::with_capacity(tokens.len());
    let mut types = types.iter().peekable();
    let mut removed_until = 0;

    for token in tokens {
        while let Some(span) = types.next_if(|span| span.start <= token.start) {
            if span.end <= removed_until {
                continue;
            }

            remove_type_operator(&mut remaining);
            removed_until = span.end;

            if span
                .cast_start
                .is_some_and(|start| limiting_casts.contains(&start))
            {
                remaining.push(Token::inserted(")", span.start));
            }
        }

        if token.start < removed_until {
            continue;
        }
        if limiting_casts.contains(&token.start) {
            remaining.push(Token::inserted("(", token.start));
        }
        remaining.push(token);
    }

    remaining
}

fn remove_type_operator(tokens: &mut Vec<Token<'_>>) {
    while tokens.last().is_some_and(Token::is_comment) {
        tokens.pop();
    }
    tokens.pop_if(|token| matches!(&*token.text, ":" | "::" | "<"));
}

fn nodes_without_types(nodes: &[Node]) -> Vec<Node> {
    let mut remaining = Vec::with_capacity(nodes.len());
    let mut new_indices = Vec::with_capacity(nodes.len() + 1);
    let mut removed_until = 0;

    for (index, node) in nodes.iter().enumerate() {
        new_indices.push(remaining.len() as u32);

        if index < removed_until {
            continue;
        }

        match node.kind {
            NodeKind::TypeAlias | NodeKind::TypeFunction => {
                removed_until = node.end as usize;
            }
            kind if kind.is_type() => removed_until = node.end as usize,
            NodeKind::Instantiate => {}
            NodeKind::Cast if !needs_parentheses(nodes, index) => {}
            NodeKind::Cast | NodeKind::RedundantGroup => remaining.push(Node {
                kind: NodeKind::Group,
                ..node.clone()
            }),
            _ => remaining.push(node.clone()),
        }
    }
    new_indices.push(remaining.len() as u32);

    for node in &mut remaining {
        node.end = new_indices[node.end as usize];
    }

    remaining
}
