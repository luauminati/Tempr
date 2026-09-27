use super::{Children, DocId, Layout, NodeKind};

impl<'s> Layout<'s> {
    pub(super) fn function_statement(&mut self, mut children: Children) {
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
        self.signature(&mut children);

        let body = self.child(&mut children);
        let has_comment = self.at_comment();

        if self.children(body).is_empty() && !has_comment {
            self.space();
            self.token();
        } else {
            self.block_until_keyword(body);
        }
    }

    fn signature(&mut self, children: &mut Children) {
        self.type_parameters(children);

        let parameters = self.build(|layout| layout.parameters(children));
        let mut has_table_result = false;
        let result = self.build(|layout| {
            if layout.take(":") {
                layout.space();
                let result = layout.child(children);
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

    pub(super) fn binding(&mut self, children: &mut Children) {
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

    pub(super) fn bindings(&mut self, children: &mut Children) {
        self.binding(children);

        while self.take(",") {
            self.space();
            self.binding(children);
        }
    }
}
