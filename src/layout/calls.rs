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

        self.bracketed(children, Self::expression);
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
