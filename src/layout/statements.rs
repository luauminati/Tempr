use super::{
    Children, DocId, Layout, NodeKind, expressions::Hang, lists::ListEnd,
};

impl<'s> Layout<'s> {
    pub(super) fn statement(&mut self, index: usize) {
        let mut children = self.children(index);

        match self.kind(index) {
            NodeKind::Do => {
                self.token();
                let body = self.child(&mut children);
                self.block_until_keyword(body);
            }
            NodeKind::If => self.if_statement(index),
            NodeKind::While => {
                self.header(&mut children);
                let body = self.child(&mut children);
                self.block_until_keyword(body);
            }
            NodeKind::Repeat => {
                self.token();
                let body = self.child(&mut children);
                self.block_until_keyword(body);
                self.space();
                let condition = self.child(&mut children);
                self.hung_expression(condition, Hang::Indented);
            }
            NodeKind::NumericFor | NodeKind::GenericFor => {
                self.for_statement(children);
            }
            NodeKind::Return => self.return_statement(children),
            NodeKind::Local => self.local_statement(children),
            NodeKind::Assignment => self.assignment(children),
            NodeKind::CallStatement => {
                let call = self.child(&mut children);
                self.expression(call);
            }
            NodeKind::FunctionStatement | NodeKind::TypeFunction => {
                self.function_statement(children);
            }
            NodeKind::Class => self.class(children),
            NodeKind::ClassProperty => {
                self.word();
                self.binding(&mut children);
            }
            NodeKind::ClassMethod => {
                if self.peek() == "public" {
                    self.word();
                }
                self.function_statement(children);
            }
            NodeKind::TypeAlias => self.type_alias(children),
            NodeKind::Verbatim => self.verbatim(index),
            _ => self.token(),
        }

        if self.peek() == ";" {
            self.skip();

            // Without it, the parenthesis would call what precedes it.
            if self.peek() == "(" && !self.ends_with_keyword(index) {
                self.insert(";");
            }
        }
    }

    fn ends_with_keyword(&self, statement: usize) -> bool {
        matches!(
            self.kind(statement),
            NodeKind::Do
                | NodeKind::If
                | NodeKind::While
                | NodeKind::NumericFor
                | NodeKind::GenericFor
                | NodeKind::FunctionStatement
                | NodeKind::Class
        )
    }

    fn if_statement(&mut self, index: usize) {
        let mut children = self.children(index);
        self.header(&mut children);

        let body = self.child(&mut children);
        self.block(self.children(body));
        self.blank_line_before_comment();
        self.push(DocId::HARD_LINE);

        match self.next_child(&mut children) {
            Some(next) if self.kind(next) == NodeKind::If => {
                self.if_statement(next);
            }
            Some(alternative) => {
                self.token();
                self.block_until_keyword(alternative);
            }
            None => self.token(),
        }
    }

    /// Lays out a condition and the keywords around it. If it is too long,
    /// it gets its own lines:
    ///
    /// ```lua
    /// if
    ///   first
    ///   and second
    /// then
    /// ```
    fn header(&mut self, children: &mut Children) {
        self.leading_comments();
        let head = self.build(Self::token);
        let mut can_break_inside = false;
        let condition = self.build(|layout| {
            layout.trailing_comments();
            layout.condition_binding(children);
            let condition = layout.child(children);
            can_break_inside = layout.breaks_inside(condition);
            layout.hung_expression(condition, Hang::Aligned);
            layout.trailing_comments();
        });
        let tail = self.build(Self::token);

        let inline = self.document.concat([
            head,
            DocId::SPACE,
            condition,
            DocId::SPACE,
            tail,
        ]);
        let body = self.document.concat([DocId::LINE, condition]);
        let body = self.document.indent(body);
        let stacked = self.document.concat([head, body, DocId::LINE, tail]);
        let stacked = self.document.group(stacked);

        let header = if can_break_inside {
            let prefix = self.document.node(inline).prefix;
            self.document.choice(inline, prefix, stacked)
        } else {
            self.document.if_broken(stacked, inline)
        };
        let header = self.document.group(header);
        self.push(header);
    }

    pub(super) fn condition_binding(&mut self, children: &mut Children) {
        let is_binding = self.peek() == "local"
            || self.peek() == "const" && {
                let next = self.peek_past(2);
                next == "=" || next == ":"
            };

        if is_binding {
            self.word();
            self.binding(children);
            self.space();
            self.word();
        }
    }

    fn for_statement(&mut self, mut children: Children) {
        self.word();
        self.bindings(&mut children);
        self.space();
        self.word();

        while self.peek() != "do" {
            let value = self.child(&mut children);
            self.expression(value);

            if self.take(",") {
                self.space();
            }
        }

        self.space();
        self.token();
        let body = self.child(&mut children);
        self.block_until_keyword(body);
    }

    fn return_statement(&mut self, children: Children) {
        self.token();

        if children.is_empty() {
            return;
        }

        self.space();
        let items = self.items(children, ListEnd::Open, |layout, value| {
            layout.hung_expression(value, Hang::Indented);
        });
        let stacked = self.join(&items, DocId::LINE);
        let stacked = self.document.indent(stacked);
        let stacked = self.document.group(stacked);

        match &*items {
            [value] => self.push(value.document),
            _ => self.hug([DocId::EMPTY, DocId::EMPTY], &items, stacked),
        }
    }

    fn local_statement(&mut self, mut children: Children) {
        if self.peek() == "export" {
            self.word();
        }

        self.word();
        self.bindings(&mut children);

        if !children.is_empty() {
            self.values(children);
        }
    }

    fn assignment(&mut self, mut children: Children) {
        loop {
            let target = self.child(&mut children);
            self.expression(target);

            if !self.take(",") {
                break;
            }
            self.space();
        }

        self.values(children);
    }

    fn values(&mut self, children: Children) {
        self.space();
        self.token();
        self.trailing_comments();

        if let Some(value) = self.only_child(children) {
            let document = self.build(|layout| layout.expression(value));
            let prefers_own_line = self.prefers_own_line(value);
            let document = self.document.hanging(document, prefers_own_line);
            self.push(document);
            return;
        }

        let items = self.items(children, ListEnd::Open, Self::expression);
        let stacked = self.join(&items, DocId::LINE);
        let stacked = self.document.group(stacked);
        let stacked = self.document.concat([DocId::LINE, stacked]);
        let stacked = self.document.indent(stacked);
        let stacked = self.document.group(stacked);

        self.hug([DocId::SPACE, DocId::EMPTY], &items, stacked);
    }

    fn prefers_own_line(&self, value: usize) -> bool {
        !matches!(
            self.kind(self.unwrapped(value)),
            NodeKind::Table
                | NodeKind::Function
                | NodeKind::Binary
                | NodeKind::Conditional
        )
    }

    fn class(&mut self, mut children: Children) {
        while self.peek() != "class" {
            self.word();
        }
        self.word();
        self.token();

        if self.peek() == "extends" {
            self.space();
            self.word();
            let parent = self.child(&mut children);
            self.expression(parent);
        }

        self.block_until_end(children);
    }

    fn type_alias(&mut self, mut children: Children) {
        while self.peek() == "export" {
            self.word();
        }

        self.word();
        self.token();
        self.type_parameters(&mut children);
        self.space();
        self.token();
        self.trailing_comments();

        let definition = self.child(&mut children);
        self.type_definition(definition);
    }
}
