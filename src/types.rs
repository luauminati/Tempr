use crate::{
    Error,
    syntax::{Parentheses, Syntax, Token, TypeSpan},
};
use luau_parser::flat::{Node, NodeKind, TokenKind};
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
pub fn remove(code: &str) -> Result<String, Error> {
    let mut syntax = Syntax::for_removing_types(code)?;
    let needs_export = returns_exports(&syntax.nodes);
    let removal = Removal::new(&syntax.nodes);

    let tokens = mem::take(&mut syntax.tokens);
    let types = mem::take(&mut syntax.types);
    syntax.tokens = removal.tokens(tokens, &types);
    syntax.nodes = removal.nodes(&syntax.nodes);
    separate_statements(&mut syntax);

    if needs_export {
        append_export(&mut syntax)?;
    }

    let untyped = write(&syntax);
    let result = Syntax::for_removing_types(&untyped)
        .map_err(|_| Error::ChangedSyntax)?;

    if result.is_same_program(&syntax, Parentheses::All)
        && result.has_same_comments(&syntax)
    {
        Ok(untyped)
    } else {
        Err(Error::ChangedSyntax)
    }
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
    let export = Syntax::for_removing_types(EXPORT)?;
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

/// Which parentheses change when their types go, by position.
struct Removal {
    casts_to_enclose: HashSet<usize>,
    groups_to_open: HashSet<usize>,
}

impl Removal {
    fn new(nodes: &[Node]) -> Self {
        let offsets = |is_affected: fn(&[Node], usize) -> bool| {
            (0..nodes.len())
                .filter(|index| is_affected(nodes, *index))
                .map(|index| nodes[index].offset as usize)
                .collect()
        };

        Self {
            casts_to_enclose: offsets(needs_parentheses),
            groups_to_open: offsets(only_holds_cast),
        }
    }

    fn tokens<'a>(
        &self,
        tokens: Vec<Token<'a>>,
        types: &[TypeSpan],
    ) -> Vec<Token<'a>> {
        let mut remaining: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
        let mut types = types.iter().peekable();
        let mut removed_until = 0;
        let mut open_groups = Vec::new();
        let mut starts_line = false;
        let mut follows_blank_line = false;

        for mut token in tokens {
            while let Some(span) =
                types.next_if(|span| span.start <= token.start)
            {
                if span.end <= removed_until {
                    continue;
                }

                remove_type_operator(&mut remaining);
                removed_until = span.end;

                if span
                    .cast_start
                    .is_some_and(|start| self.casts_to_enclose.contains(&start))
                {
                    remaining.push(Token::inserted(")", span.start));
                }
            }

            let is_removed = token.start < removed_until
                || self.is_opened_group(&token, &mut open_groups);

            // What follows a removed type takes its place on the line, except
            // for arguments, which must start on the line of their function.
            if is_removed || token.text != "(" {
                token.starts_line |= starts_line;
                token.follows_blank_line |= follows_blank_line;
            }
            starts_line = false;
            follows_blank_line = false;

            if is_removed {
                starts_line = token.starts_line;
                follows_blank_line = token.follows_blank_line;
                continue;
            }
            if self.casts_to_enclose.contains(&token.start) {
                remaining.push(Token {
                    starts_line: mem::take(&mut token.starts_line),
                    follows_blank_line: mem::take(
                        &mut token.follows_blank_line,
                    ),
                    ..Token::inserted("(", token.start)
                });
            }
            remaining.push(token);
        }

        remaining
    }

    fn is_opened_group(
        &self,
        token: &Token<'_>,
        open_groups: &mut Vec<bool>,
    ) -> bool {
        match &*token.text {
            "(" => {
                let is_opened =
                    self.groups_to_open.contains(&(token.start + 1));
                open_groups.push(is_opened);
                is_opened
            }
            ")" => open_groups.pop().unwrap_or(false),
            _ => false,
        }
    }

    fn nodes(&self, nodes: &[Node]) -> Vec<Node> {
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
                NodeKind::Group | NodeKind::RedundantGroup
                    if only_holds_cast(nodes, index) => {}
                NodeKind::Cast | NodeKind::RedundantGroup => {
                    remaining.push(Node {
                        kind: NodeKind::Group,
                        ..node.clone()
                    });
                }
                _ => remaining.push(node.clone()),
            }
        }
        new_indices.push(remaining.len() as u32);

        for node in &mut remaining {
            node.end = new_indices[node.end as usize];
        }

        remaining
    }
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

/// Whether a group is only there for a cast, as in `(object :: T).name`.
fn only_holds_cast(nodes: &[Node], group: usize) -> bool {
    if !is_group(&nodes[group])
        || nodes[group + 1].kind != NodeKind::Cast
        || needs_parentheses(nodes, group + 1)
    {
        return false;
    }

    let parent = &nodes[group - 1];
    let limits_values = nodes[group].value != 0
        || parent.kind == NodeKind::Cast && parent.value != 0;
    let content = nodes[group..]
        .iter()
        .find(|node| !is_group(node) && node.kind != NodeKind::Cast);

    !limits_values
        && content.is_some_and(|node| {
            matches!(
                node.kind,
                NodeKind::Name
                    | NodeKind::Field
                    | NodeKind::Index
                    | NodeKind::Call
            )
        })
}

fn is_group(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Group | NodeKind::RedundantGroup)
}

fn remove_type_operator(tokens: &mut Vec<Token<'_>>) {
    if let Some(last) = tokens.iter().rposition(|token| !token.is_comment())
        && matches!(&*tokens[last].text, ":" | "::" | "<")
    {
        tokens.remove(last);
    }
}

/// Adds a semicolon where a type kept the next statement from calling the end
/// of the one before it:
///
/// ```lua
/// local first = second :: T
/// (third or fourth)()
/// ```
fn separate_statements(syntax: &mut Syntax<'_>) {
    let mut separators: Vec<usize> = syntax
        .nodes
        .iter()
        .filter(|node| node.kind.is_statement())
        .filter_map(|node| {
            let next = syntax
                .tokens
                .partition_point(|token| token.start < node.offset as usize);
            let last = syntax.tokens[..next]
                .iter()
                .rposition(|token| !token.is_comment())?;
            let following = syntax.tokens[next..]
                .iter()
                .find(|token| !token.is_comment())?;

            (syntax.tokens[last].text != ";" && following.text == "(")
                .then_some(last + 1)
        })
        .collect();
    separators.sort_unstable();
    separators.dedup();

    for position in separators.into_iter().rev() {
        let start = syntax.tokens[position - 1].start;
        syntax.tokens.insert(position, Token::inserted(";", start));
    }
}

fn write(syntax: &Syntax<'_>) -> String {
    let mut output = String::with_capacity(syntax.source.len());
    let mut follows_line_comment = false;

    for token in &syntax.tokens {
        if token.follows_blank_line {
            output.push('\n');
        }
        if token.starts_line || follows_line_comment {
            output.push('\n');
            output.push_str(syntax.indentation(token));
        } else {
            output.push(' ');
        }

        output.push_str(&token.text);
        follows_line_comment = token.kind == TokenKind::LineComment;
    }

    output
}
