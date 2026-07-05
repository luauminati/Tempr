use super::{Children, DocId, Layout, NodeKind};

impl<'s> Layout<'s> {
    pub(super) fn type_annotation(&mut self, index: usize) {
        let mut children = self.children(index);

        match self.kind(index) {
            NodeKind::TypeReference => self.type_reference(index),
            NodeKind::TypeTable => {
                self.braced(children, Self::type_table_item);
            }
            NodeKind::TypeArray => self.type_array(children),
            NodeKind::TypeCallback => self.type_callback(children),
            NodeKind::Typeof => {
                self.token();
                self.token();
                let value = self.child(&mut children);
                self.expression(value);
                self.token();
            }
            NodeKind::Union | NodeKind::Intersection => {
                self.type_members(children);
            }
            NodeKind::TypeGroup => {
                self.token();
                let content = self.child(&mut children);
                self.type_annotation(content);
                self.token();
            }
            NodeKind::TypePack => {
                self.bracketed(children, Self::type_argument);
            }
            NodeKind::BareTypePack => {
                let content = self.child(&mut children);
                self.type_annotation(content);
            }
            NodeKind::VariadicPack => {
                self.token();
                let content = self.child(&mut children);
                self.type_annotation(content);
            }
            NodeKind::GenericPack => {
                self.token();
                self.token();
            }
            NodeKind::Verbatim => self.verbatim(index),
            _ => self.token(),
        }
    }

    fn type_reference(&mut self, index: usize) {
        self.token();

        while self.take(".") {
            self.token();
        }
        if self.node(index).value != 0 {
            self.bracketed(self.children(index), Self::type_argument);
        }
    }

    pub(super) fn type_argument(&mut self, index: usize) {
        if self.peek_past(1) == ":" {
            self.token();
            self.word();
        }
        self.type_annotation(index);
    }

    fn type_table_item(&mut self, index: usize) {
        let mut children = self.children(index);

        if self.peek_past(1) != ":" {
            self.type_access();
        }

        if self.kind(index) == NodeKind::TypeIndexer {
            self.token();
            let key = self.child(&mut children);
            self.type_annotation(key);
            self.token();
        } else if self.take("[") {
            let is_bracket_string = self.peek().starts_with('[');

            if is_bracket_string {
                self.space();
            }
            self.token();
            if is_bracket_string {
                self.space();
            }
            self.token();
        } else {
            self.token();
        }

        self.word();
        let value = self.child(&mut children);
        self.type_annotation(value);
    }

    fn type_access(&mut self) {
        if matches!(self.peek(), "read" | "write") {
            self.word();
        }
    }

    fn type_array(&mut self, mut children: Children) {
        self.group(|layout| {
            layout.token();
            layout.indent(|layout| {
                layout.separate(DocId::LINE);

                if !matches!(
                    layout.peek_past(1),
                    "}" | "." | "<" | "?" | "|" | "&"
                ) {
                    layout.type_access();
                }

                let item = layout.child(&mut children);
                layout.type_annotation(item);
                layout.final_comments();
            });
            layout.push(DocId::LINE);
            layout.token();
        });
    }

    fn type_callback(&mut self, children: Children) {
        self.attributes(DocId::SPACE);
        self.type_parameters(&mut children.clone());

        let mut rest = children;
        let mut result = self.child(&mut rest);
        while let Some(next) = self.next_child(&mut rest) {
            result = next;
        }

        let parameters = Children {
            next: children.next,
            end: result,
        };
        self.bracketed(parameters, Self::type_argument);
        self.space();
        self.word();
        self.type_annotation(result);
    }

    pub(super) fn type_parameters(&mut self, children: &mut Children) {
        if self.peek() != "<" {
            return;
        }

        self.group(|layout| {
            layout.token();
            layout.indent(|layout| {
                layout.separate(DocId::SOFT_LINE);
                layout.type_parameter(children);

                while layout.take(",") {
                    layout.separate(DocId::LINE);
                    layout.type_parameter(children);
                }
                layout.final_comments();
            });
            layout.push(DocId::SOFT_LINE);
            layout.token();
        });
    }

    fn type_parameter(&mut self, children: &mut Children) {
        self.token();
        self.take("...");

        if self.peek() == "=" {
            self.space();
            self.word();
            let default = self.child(children);
            self.type_annotation(default);
        }
    }

    fn type_members(&mut self, mut children: Children) {
        if matches!(self.peek(), "|" | "&") {
            self.skip();
        }

        self.group(|layout| {
            let first = layout.child(&mut children);
            layout.type_annotation(first);

            layout.indent(|layout| {
                while let Some(member) = layout.next_child(&mut children) {
                    if layout.kind(member) != NodeKind::Optional {
                        layout.separate(DocId::LINE);
                        layout.word();
                    }
                    layout.type_annotation(member);
                }
            });
        });
    }
}
