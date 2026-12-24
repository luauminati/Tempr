use super::{Children, DocId, Layout, NodeKind};

const NEVER_INLINE: u32 = u32::MAX;

struct Member {
    comments: DocId,
    document: DocId,
    has_comment: bool,
}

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
                self.type_members(index);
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
                // Without the operator, a function type here would take the
                // members after it for its own result.
                if self.at_type_operator() && self.peek_past(1) == "(" {
                    self.word();
                }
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
        } else if self.peek() == "[" {
            self.string_key();
        } else {
            self.token();
        }

        self.word();
        let value = self.child(&mut children);
        self.type_annotation(value);
    }

    fn string_key(&mut self) {
        self.token();
        let is_bracket_string = self.peek().starts_with('[');

        if is_bracket_string {
            self.space();
        }
        self.token();
        if is_bracket_string {
            self.space();
        }
        self.token();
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

    /// Lays out the type after an equals sign. The members of a union or
    /// intersection that is too long get a line each:
    ///
    /// ```lua
    /// type Shape =
    ///   | Circle
    ///   | Square
    /// ```
    pub(super) fn type_definition(&mut self, index: usize) {
        let operator = self.type_operator(index);
        let is_long = operator.is_some() && self.has_several_members(index);

        let (Some(operator), true) = (operator, is_long) else {
            self.space();
            self.type_annotation(index);
            return;
        };

        let members = self.members(index);
        let stacked = self.stacked_members(&members, operator);
        let inline = self.inline_members(&members, operator);
        let inline = self.document.concat([DocId::SPACE, inline]);
        self.choose_members(&members, inline, stacked);
    }

    /// Lays out a union or intersection within a line:
    ///
    /// ```lua
    /// local shape: Circle
    ///   | Square
    /// ```
    fn type_members(&mut self, index: usize) {
        let operator = self.type_operator(index).unwrap_or_default();

        // A single member is only a union because of the operator before it.
        if self.only_child(self.children(index)).is_some()
            && self.at_type_operator()
        {
            self.word();
        }

        let members = self.members(index);
        let (first, rest) = members
            .split_first()
            .expect("the shim emits at least one member");

        let rest = self.stacked_members(rest, operator);
        let stacked =
            self.document.concat([first.comments, first.document, rest]);
        let inline = self.inline_members(&members, operator);
        self.choose_members(&members, inline, stacked);
    }

    fn type_operator(&self, index: usize) -> Option<&'static str> {
        match self.kind(index) {
            NodeKind::Union => Some("|"),
            NodeKind::Intersection => Some("&"),
            _ => None,
        }
    }

    fn at_type_operator(&self) -> bool {
        matches!(self.peek(), "|" | "&")
    }

    fn has_several_members(&self, index: usize) -> bool {
        let mut children = self.children(index);
        self.next_child(&mut children);

        while let Some(child) = self.next_child(&mut children) {
            if self.kind(child) != NodeKind::Optional {
                return true;
            }
        }
        false
    }

    fn members(&mut self, index: usize) -> Vec<Member> {
        let mut children = self.children(index);
        let mut members = Vec::new();

        while let Some(child) = self.next_child(&mut children) {
            let comments = self.build(|layout| {
                if layout.at_type_operator() {
                    layout.skip();
                }
                layout.leading_comments();
            });
            let mut has_comment = self.document.node(comments).is_multiline();

            let document = self.build(|layout| {
                layout.type_annotation(child);

                while layout.next_kind(children) == Some(NodeKind::Optional) {
                    layout.next_child(&mut children);
                    layout.token();
                }

                let end = layout.position;
                layout.trailing_comments();
                has_comment |= layout.position > end;
            });
            members.push(Member {
                comments,
                document,
                has_comment,
            });
        }

        members
    }

    fn stacked_members(
        &mut self,
        members: &[Member],
        operator: &'static str,
    ) -> DocId {
        self.build(|layout| {
            layout.indent(|layout| {
                for member in members {
                    layout.push(DocId::HARD_LINE);
                    layout.push(member.comments);
                    layout.insert(operator);
                    layout.push(DocId::SPACE);
                    layout.push(member.document);
                }
            });
        })
    }

    fn inline_members(
        &mut self,
        members: &[Member],
        operator: &'static str,
    ) -> DocId {
        self.build(|layout| {
            for (position, member) in members.iter().enumerate() {
                if position > 0 {
                    layout.push(DocId::SPACE);
                    layout.insert(operator);
                    layout.push(DocId::SPACE);
                }
                layout.push(member.comments);
                layout.push(member.document);
            }
        })
    }

    fn choose_members(
        &mut self,
        members: &[Member],
        inline: DocId,
        stacked: DocId,
    ) {
        let (last, before) = members
            .split_last()
            .expect("the shim emits at least one member");
        let can_break_last = before
            .iter()
            .all(|member| !self.document.node(member.document).can_break);
        let has_comment = members.iter().any(|member| member.has_comment);
        let inline_node = self.document.node(inline);

        let prefix = if has_comment {
            NEVER_INLINE
        } else if can_break_last && self.document.node(last.document).can_break
        {
            inline_node.prefix
        } else {
            inline_node.flat
        };

        let members = self.document.choice(inline, prefix, stacked);
        self.push(members);
    }
}
