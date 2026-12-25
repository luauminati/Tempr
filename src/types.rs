use crate::{
    Error,
    parser::{Node, NodeKind},
    syntax::{Syntax, Token, TypeSpan},
};
use std::{collections::HashSet, mem};

/// A module that exports types without a return evaluates to an empty table.
const EXPORT: &str = "export type T=nil";

/// Removes everything that only the type checker uses:
///
/// ```lua
/// type Pair = { number }
/// local function first(pair: Pair): number
///   return pair[1] :: number
/// end
/// ```
pub fn remove(syntax: &mut Syntax<'_>) -> Result<(), Error> {
    let needs_export = returns_exports(&syntax.nodes);
    let limiting_casts: HashSet<_> = (0..syntax.nodes.len())
        .filter(|index| needs_parentheses(&syntax.nodes, *index))
        .map(|index| syntax.nodes[index].offset as usize)
        .collect();

    let tokens = mem::take(&mut syntax.tokens);
    let types = mem::take(&mut syntax.types);
    syntax.tokens = tokens_without_types(tokens, &types, &limiting_casts);
    syntax.nodes = nodes_without_types(&syntax.nodes);

    if needs_export {
        append_export(syntax)?;
    }
    Ok(())
}

fn returns_exports(nodes: &[Node]) -> bool {
    let end = nodes[0].end as usize;
    let mut index = 1;
    let mut has_exported_type = false;
    let mut has_return = false;

    while index < end {
        let statement = &nodes[index];
        has_exported_type |=
            statement.kind == NodeKind::TypeAlias && statement.value != 0;
        has_return = statement.kind == NodeKind::Return;
        index = statement.end as usize;
    }

    has_exported_type && !has_return
}

fn append_export(syntax: &mut Syntax<'_>) -> Result<(), Error> {
    let export = Syntax::for_minifying(EXPORT)?;
    let source_end = syntax.source.len();
    let added = export.nodes.len() as u32 - 1;
    let node_offset = syntax.nodes.len() as u32 - 1;

    syntax
        .tokens
        .extend(export.tokens.into_iter().map(|token| Token {
            start: token.start + source_end,
            ..token
        }));
    syntax.nodes[0].end += added;
    syntax
        .nodes
        .extend(export.nodes[1..].iter().map(|node| Node {
            end: node.end + node_offset,
            offset: node.offset + source_end as u32,
            ..node.clone()
        }));

    Ok(())
}

/// Whether a cast also limits a call to one value, or ends a conditional that
/// would otherwise go on with what follows:
///
/// ```lua
/// local first = f() :: T
/// local either = if a then b else c :: T :: T or d
/// ```
fn needs_parentheses(nodes: &[Node], cast: usize) -> bool {
    if nodes[cast].kind != NodeKind::Cast {
        return false;
    }

    let is_limiting = nodes[cast].value != 0;
    match nodes[cast + 1].kind {
        NodeKind::Group => false,
        NodeKind::Conditional => true,
        _ => is_limiting,
    }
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
