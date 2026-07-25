use super::{Children, DocId, Layout, NodeKind, lists::ListEnd};

impl<'s> Layout<'s> {
    pub(super) fn chain(&mut self, index: usize) {
        let mut nodes = Vec::new();
        let mut head = index;

        while is_suffix(self.kind(head)) {
            nodes.push(head);
            head += 1;
        }

        self.expression(head);
        for node in nodes.into_iter().rev() {
            self.suffix(node);
        }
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
            NodeKind::Instantiate => {
                self.instantiation(children);
            }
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

    fn arguments(&mut self, children: Children) {
        if self.peek() != "(" {
            self.insert("(");
            self.expression(children.next);
            self.insert(")");
            return;
        }

        if children.next == children.end {
            self.token();
            self.token();
            return;
        }

        let open = self.build(|layout| {
            layout.token();
            layout.trailing_comments();
        });
        let items = self.items(children, ListEnd::Bracket, Self::expression);
        let comments = self.build(Self::final_comments);
        let close = self.build(Self::token);

        let content = self.join(&items, DocId::LINE);
        let body = self.document.concat([DocId::SOFT_LINE, content, comments]);
        let body = self.document.indent(body);
        let stacked =
            self.document.concat([open, body, DocId::SOFT_LINE, close]);
        let stacked = self.document.group(stacked);

        let is_commented = self.document.node(open).is_multiline()
            || self.document.node(comments).is_multiline();
        let inline = self.hug(&items).filter(|_| !is_commented);

        let arguments = match inline {
            Some(inline) => {
                let document =
                    self.document.concat([open, inline.document, close]);
                self.document.choice(
                    document,
                    inline.prefix.saturating_add(1),
                    stacked,
                )
            }
            None => stacked,
        };
        self.push(arguments);
    }
}

fn is_suffix(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Field
            | NodeKind::Method
            | NodeKind::Index
            | NodeKind::Call
            | NodeKind::Instantiate
    )
}
