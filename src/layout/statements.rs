use super::{
    Children, DocId, Layout, NodeKind, Printer, Token, lists::ListEnd,
};
use crate::layout::expressions::Hang;

impl<'s> Layout<'s> {
    pub(super) fn root(&mut self, printer: &mut Printer<'s>) {
        let mut statements = self.children(0);
        let mut is_first = true;

        while let Some(token) = self.token_at(self.position) {
            if token.follows_blank_line && !is_first {
                printer.blank_line();
            }
            is_first = false;

            let line = self.build(|layout| {
                if token.is_comment() {
                    layout.own_line_comment();
                } else if let Some(statement) =
                    layout.next_child(&mut statements)
                {
                    layout.statement(statement);
                } else {
                    layout.token();
                }
                layout.trailing_comments();
            });

            printer.print_line(&self.document, line);
            self.document.clear();
        }
    }

    fn block(&mut self, mut statements: Children) {
        self.indent(|layout| {
            let mut is_first = true;

            loop {
                layout.trailing_comments();

                let Some(token) = layout.token_at(layout.position) else {
                    return;
                };
                let is_done = statements.next == statements.end;

                if is_done && layout.starts_next_branch() {
                    return;
                }
                if token.follows_blank_line && !is_first {
                    layout.push(DocId::BLANK_LINE);
                }
                is_first = false;

                if token.is_comment() {
                    layout.own_line_comment();
                } else if let Some(statement) =
                    layout.next_child(&mut statements)
                {
                    layout.push(DocId::HARD_LINE);
                    layout.statement(statement);
                }
            }
        });
    }

    fn starts_next_branch(&self) -> bool {
        let tokens = &self.syntax.tokens[self.position..];
        let Some(keyword) = tokens.iter().find(|token| !token.is_comment())
        else {
            return false;
        };

        if !tokens[0].is_comment() {
            return true;
        }

        matches!(&*keyword.text, "else" | "elseif")
            && keyword.starts_line
            && tokens[0].starts_line
            && self.source_column(&tokens[0]) <= self.source_column(keyword)
    }

    fn source_column(&self, token: &Token<'_>) -> usize {
        let before = &self.syntax.source[..token.start];
        before.len() - before.rfind('\n').map_or(0, |newline| newline + 1)
    }

    fn blank_line_before_comment(&mut self) {
        if self.token_at(self.position).is_some_and(Token::is_comment) {
            self.blank_line();
        }
    }

    fn block_until_keyword(&mut self, block: usize) {
        self.block(self.children(block));
        self.push(DocId::HARD_LINE);
        self.token();
    }

    fn statement(&mut self, index: usize) {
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

    fn binding(&mut self, children: &mut Children) {
        self.token();

        if self.take("<") {
            self.token();
            self.token();
        }
        if self.take(":") {
            self.space();
            let annotation = self.child(children);
            self.type_annotation(annotation);
        }
    }

    fn bindings(&mut self, children: &mut Children) {
        self.binding(children);

        while self.take(",") {
            self.space();
            self.binding(children);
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

        if children.next == children.end {
            return;
        }

        self.space();
        let items = self.items(children, ListEnd::Open, |layout, value| {
            layout.hung_expression(value, Hang::Indented);
        });
        let stacked = self.join(&items, DocId::LINE);
        let stacked = self.document.indent(stacked);
        let stacked = self.document.group(stacked);

        let values = match (&*items, self.hug(&items)) {
            ([value], _) => value.document,
            (_, Some(inline)) => {
                self.document
                    .choice(inline.document, inline.prefix, stacked)
            }
            (_, None) => stacked,
        };
        self.push(values);
    }

    fn local_statement(&mut self, mut children: Children) {
        if self.peek() == "export" {
            self.word();
        }

        self.word();
        self.bindings(&mut children);

        if children.next != children.end {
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

        let first = children.next;
        let is_single = self.node(first).end as usize == children.end;

        if is_single {
            let value = self.build(|layout| layout.expression(first));
            let value =
                self.document.hanging(value, self.prefers_own_line(first));
            self.push(value);
            return;
        }

        let items = self.items(children, ListEnd::Open, Self::expression);
        let stacked = self.join(&items, DocId::LINE);
        let stacked = self.document.group(stacked);
        let stacked = self.document.concat([DocId::LINE, stacked]);
        let stacked = self.document.indent(stacked);
        let stacked = self.document.group(stacked);

        let values = match self.hug(&items) {
            Some(inline) => {
                let document =
                    self.document.concat([DocId::SPACE, inline.document]);
                self.document.choice(
                    document,
                    inline.prefix.saturating_add(1),
                    stacked,
                )
            }
            None => stacked,
        };
        self.push(values);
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

    fn function_statement(&mut self, mut children: Children) {
        self.attributes(DocId::HARD_LINE);

        while matches!(self.peek(), "export" | "local" | "const" | "type") {
            self.word();
        }
        self.word();

        let first = self.child(&mut children);
        if self.kind(first) == NodeKind::Function {
            self.token();
            self.function_body(first);
        } else {
            self.expression(first);
            let function = self.child(&mut children);
            self.function_body(function);
        }
    }

    pub(super) fn attributes(&mut self, separator: DocId) {
        while self.peek().starts_with('@') {
            let is_list = self.peek() == "@[";
            self.token();

            while is_list && !self.take("]") && !self.peek().is_empty() {
                let is_comma = self.peek() == ",";
                self.token();
                if is_comma || self.peek() == "=" || self.peek() == "{" {
                    self.space();
                }
            }
            self.separate(separator);
        }
    }

    pub(super) fn function_body(&mut self, index: usize) {
        let mut children = self.children(index);
        self.type_parameters(&mut children);

        let parameters = self.build(|layout| layout.parameters(&mut children));
        let mut has_table_result = false;
        let result = self.build(|layout| {
            if layout.take(":") {
                layout.space();
                let result = layout.child(&mut children);
                has_table_result = layout.kind(result) == NodeKind::TypeTable;
                layout.type_annotation(result);
            }
        });

        let signature = if has_table_result {
            let parameters = self.document.group(parameters);
            self.document.concat([parameters, result])
        } else {
            let signature = self.document.concat([parameters, result]);
            self.document.group(signature)
        };
        self.push(signature);

        let body = self.child(&mut children);
        let is_empty = self.children(body).next == self.children(body).end
            && self
                .token_at(self.position)
                .is_some_and(|token| !token.is_comment());

        if is_empty {
            self.space();
            self.token();
        } else {
            self.block_until_keyword(body);
        }
    }

    fn parameters(&mut self, children: &mut Children) {
        self.token();

        if !matches!(self.peek(), ")" | "") {
            self.indent(|layout| {
                layout.separate(DocId::SOFT_LINE);
                layout.binding(children);

                while layout.take(",") {
                    layout.separate(DocId::LINE);
                    layout.binding(children);
                }
                layout.final_comments();
            });
            self.push(DocId::SOFT_LINE);
        }
        self.token();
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
