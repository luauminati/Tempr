use super::{Children, DocId, Layout, NodeKind, lists::ListEnd};

const MIN_LINKS: usize = 2;

const SHORT_NAME_LENGTH: usize = 4;

struct Suffix {
    document: DocId,
    is_link: bool,
    is_call: bool,
}

impl<'s> Layout<'s> {
    /// Lays out an expression and everything that applies to it. A chain of
    /// calls that is too long gets a line per call:
    ///
    /// ```lua
    /// object
    ///   :first()
    ///   :second()
    /// ```
    pub(super) fn chain(&mut self, index: usize) {
        let mut nodes = Vec::new();
        let mut head = index;

        while is_suffix(self.kind(head)) {
            nodes.push(head);
            head += 1;
        }

        let is_inlinable = self.is_short_name(head);
        let head = self.build(|layout| layout.expression(head));
        let suffixes = self.suffixes(&nodes);

        let inline = self.build(|layout| {
            layout.push(head);
            for suffix in &suffixes {
                layout.push(suffix.document);
            }
        });

        let links = suffixes.iter().filter(|suffix| suffix.is_link).count();
        let names = nodes
            .iter()
            .filter(|node| is_name(self.kind(**node)))
            .count();
        let is_short = links < MIN_LINKS || is_inlinable && names == MIN_LINKS;

        if is_short {
            self.push(inline);
            return;
        }

        let stacked = self.stacked_chain(head, &suffixes, is_inlinable);
        let prefix = self.chain_prefix(head, &suffixes, nodes[0]);
        let chain = self.document.choice(inline, prefix, stacked);
        self.push(chain);
    }

    fn is_short_name(&self, head: usize) -> bool {
        self.kind(head) == NodeKind::Name
            && (self.peek().len() <= SHORT_NAME_LENGTH
                || self
                    .peek()
                    .starts_with(|first: char| first.is_ascii_uppercase()))
    }

    fn suffixes(&mut self, nodes: &[usize]) -> Vec<Suffix> {
        (0..nodes.len())
            .rev()
            .map(|position| {
                let kind = self.kind(nodes[position]);
                let is_called = position > 0
                    && matches!(
                        self.kind(nodes[position - 1]),
                        NodeKind::Call | NodeKind::Instantiate
                    );

                Suffix {
                    document: self
                        .build(|layout| layout.suffix(nodes[position])),
                    is_link: is_name(kind) && is_called,
                    is_call: kind == NodeKind::Call,
                }
            })
            .collect()
    }

    fn suffix(&mut self, index: usize) {
        let mut children = self.children(index);
        self.child(&mut children);

        match self.kind(index) {
            NodeKind::Index => {
                let key = self.child(&mut children);
                self.index_brackets(key);
            }
            NodeKind::Call => self.arguments(children),
            NodeKind::Instantiate
                if self.kind(index + 1) == NodeKind::Method =>
            {
                // The arguments must start on the line of the method's name.
                let types = self.build(|layout| layout.instantiation(children));
                let types = self.document.flat(types);
                self.push(types);
            }
            NodeKind::Instantiate => self.instantiation(children),
            _ => {
                self.token();
                self.token();
            }
        }
    }

    fn instantiation(&mut self, children: Children) {
        self.token();
        self.token();
        let items = self.items(children, ListEnd::Bracket, Self::type_argument);
        let items = self.join(&items, DocId::SPACE);
        self.push(items);
        self.token();
        self.token();
    }

    fn stacked_chain(
        &mut self,
        head: DocId,
        suffixes: &[Suffix],
        keeps_first_link: bool,
    ) -> DocId {
        let first_link = suffixes.iter().position(|suffix| suffix.is_link);

        self.build(|layout| {
            layout.push(head);
            layout.indent(|layout| {
                for (position, suffix) in suffixes.iter().enumerate() {
                    let is_kept = keeps_first_link
                        && position == 0
                        && first_link == Some(position);

                    if suffix.is_link && !is_kept {
                        layout.push(DocId::HARD_LINE);
                    }
                    layout.push(suffix.document);
                }
            });
        })
    }

    fn chain_prefix(
        &self,
        head: DocId,
        suffixes: &[Suffix],
        last: usize,
    ) -> u32 {
        let width = |document| self.document.node(document).flat;
        let count = suffixes.len();
        let breaks_inside =
            suffixes[count - 1].is_call && self.breaks_inside(last);

        let end = if breaks_inside { count - 1 } else { count };
        let before = suffixes[..end]
            .iter()
            .map(|suffix| width(suffix.document))
            .fold(width(head), u32::saturating_add);

        if breaks_inside {
            let arguments = self.document.node(suffixes[end].document);
            before.saturating_add(arguments.prefix)
        } else {
            before
        }
    }

    fn arguments(&mut self, children: Children) {
        let is_bare = self.peek() != "(";

        if !is_bare && self.at_comment() {
            self.space();
        }
        if children.is_empty() {
            self.token();
            self.token();
            return;
        }

        let open = self.build(|layout| {
            layout.parenthesis("(", is_bare);
            layout.trailing_comments();
        });
        let end = if is_bare {
            ListEnd::Open
        } else {
            ListEnd::Bracket
        };
        let items = self.items(children, end, Self::expression);
        let comments = self.build(|layout| {
            if !is_bare {
                layout.final_comments();
            }
        });
        let close = self.build(|layout| layout.parenthesis(")", is_bare));

        let content = self.join(&items, DocId::LINE);
        let body = self.document.concat([DocId::SOFT_LINE, content, comments]);
        let body = self.document.indent(body);
        let stacked =
            self.document.concat([open, body, DocId::SOFT_LINE, close]);
        let stacked = self.document.group(stacked);

        let is_commented = self.document.node(open).is_multiline()
            || self.document.node(comments).is_multiline();

        if is_commented {
            self.push(stacked);
        } else {
            self.hug([open, close], &items, stacked);
        }
    }

    fn parenthesis(&mut self, text: &'static str, is_missing: bool) {
        if is_missing {
            self.insert(text);
        } else {
            self.token();
        }
    }
}

fn is_suffix(kind: NodeKind) -> bool {
    is_name(kind)
        || matches!(
            kind,
            NodeKind::Index | NodeKind::Call | NodeKind::Instantiate
        )
}

fn is_name(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::Field | NodeKind::Method)
}
