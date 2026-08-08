use super::{Children, DocId, Layout, NodeKind};

#[derive(Clone, Copy)]
pub(super) struct Item {
    pub document: DocId,
    has_comment: bool,
    is_container: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListEnd {
    Bracket,
    Open,
}

impl<'s> Layout<'s> {
    pub(super) fn items(
        &mut self,
        mut children: Children,
        end: ListEnd,
        layout_item: fn(&mut Self, usize),
    ) -> Vec<Item> {
        let mut items = Vec::new();
        let first = children.next;

        while let Some(child) = self.next_child(&mut children) {
            let is_last = children.next == children.end;
            let mut has_comment = self
                .token_at(self.position)
                .is_some_and(|token| token.is_comment());

            let document = self.build(|layout| {
                layout_item(layout, child);

                if !is_last {
                    layout.token();
                }

                let position = layout.position;
                if !is_last || end == ListEnd::Bracket {
                    layout.trailing_comments();
                }
                has_comment |= layout.position > position;
            });

            let is_only = is_last && child == first;
            let is_multiline_string = self.kind(child) == NodeKind::Atom
                && self.document.node(document).can_break;

            items.push(Item {
                document,
                has_comment,
                is_container: is_multiline_string
                    || self.is_container(child)
                    || is_only && self.breaks_inside(child),
            });
        }

        items
    }

    pub(super) fn is_container(&self, index: usize) -> bool {
        let index = self.unwrapped(index);

        match self.kind(index) {
            NodeKind::Function => true,
            NodeKind::Table => {
                self.children(index).next != self.children(index).end
            }
            _ => false,
        }
    }

    pub(super) fn breaks_inside(&self, index: usize) -> bool {
        let index = self.unwrapped(index);

        match self.kind(index) {
            NodeKind::Call => self.call_breaks_inside(index),
            NodeKind::Binary => {
                self.breaks_inside(index + 1)
                    || self.is_container(self.last_operand(index))
            }
            _ => self.is_container(index),
        }
    }

    fn call_breaks_inside(&self, index: usize) -> bool {
        let mut arguments = self.children(index);
        let callee = self.child(&mut arguments);
        let is_function_call = self.kind(callee) == NodeKind::Group
            && self.is_container(callee + 1);

        if is_function_call {
            return true;
        }

        let Some(first) = self.next_child(&mut arguments) else {
            return false;
        };
        if arguments.next == arguments.end {
            return self.breaks_inside(first);
        }

        let mut has_container = self.is_container(first);
        while let Some(argument) = self.next_child(&mut arguments) {
            has_container |= self.is_container(argument);
        }
        has_container
    }

    pub(super) fn join(&mut self, items: &[Item], separator: DocId) -> DocId {
        self.build(|layout| {
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    layout.push(separator);
                }
                layout.push(item.document);
            }
        })
    }

    pub(super) fn hug(&mut self, items: &[Item]) -> Option<Inline> {
        if items.iter().any(|item| item.has_comment) {
            return None;
        }

        let last_open = items.iter().rposition(|item| item.is_container)?;
        let first_open = items[..last_open]
            .iter()
            .rposition(|item| !item.is_container)
            .map_or(0, |index| index + 1);

        if items[last_open + 1..]
            .iter()
            .any(|item| self.document.node(item.document).can_break)
        {
            return None;
        }

        let width = |items: &[Item]| {
            items
                .iter()
                .map(|item| self.document.node(item.document).flat)
                .fold(items.len() as u32, u32::saturating_add)
        };
        let open = self.document.node(items[first_open].document);
        let before = width(&items[..first_open]).saturating_add(open.prefix);
        let after = width(&items[last_open + 1..]);

        Some(Inline {
            document: self.join(items, DocId::SPACE),
            prefix: before.max(after),
        })
    }

    pub(super) fn bracketed(
        &mut self,
        children: Children,
        layout_item: fn(&mut Self, usize),
    ) {
        self.group(|layout| {
            layout.token();
            layout.indent(|layout| {
                layout.separate(DocId::SOFT_LINE);

                let items =
                    layout.items(children, ListEnd::Bracket, layout_item);
                let items = layout.join(&items, DocId::LINE);
                layout.push(items);
                layout.final_comments();
            });
            layout.push(DocId::SOFT_LINE);
            layout.token();
        });
    }

    pub(super) fn braced(
        &mut self,
        mut children: Children,
        layout_item: fn(&mut Self, usize),
    ) {
        if children.next == children.end && self.peek_past(1) == "}" {
            self.empty_braces();
            return;
        }

        self.group(|layout| {
            layout.token();
            layout.trailing_comments();

            if layout
                .token_at(layout.position)
                .is_some_and(|token| token.starts_line)
            {
                layout.push(DocId::BREAK);
            }

            layout.indent(|layout| {
                layout.push(DocId::LINE);

                while let Some(child) = layout.next_child(&mut children) {
                    layout_item(layout, child);

                    if matches!(layout.peek(), "," | ";") {
                        layout.skip();
                    }
                    if children.next == children.end {
                        layout.push(DocId::TRAILING_COMMA);
                        layout.final_comments();
                    } else {
                        layout.insert(",");
                        layout.blank_line();
                        layout.push(DocId::LINE);
                    }
                }
            });
            layout.push(DocId::LINE);
            layout.token();
        });
    }

    fn empty_braces(&mut self) {
        self.group(|layout| {
            layout.token();
            layout.indent(Self::final_comments);
            layout.push(DocId::SOFT_LINE);
            layout.token();
        });
    }
}

#[derive(Clone, Copy)]
pub(super) struct Inline {
    pub document: DocId,
    pub prefix: u32,
}
