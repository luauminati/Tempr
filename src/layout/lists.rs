use super::{Children, DocId, Layout, NodeKind};
use crate::document::Node;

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
        let only_child = self.only_child(children);

        while let Some(child) = self.next_child(&mut children) {
            let is_last = children.is_empty();
            let mut has_comment = self.at_comment();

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

            let is_multiline_literal =
                matches!(
                    self.kind(self.unwrapped(child)),
                    NodeKind::String | NodeKind::Table
                ) && self.document.node(document).is_multiline();

            items.push(Item {
                document,
                has_comment,
                is_container: is_multiline_literal
                    || self.is_container(child)
                    || only_child == Some(child) && self.breaks_inside(child),
            });
        }

        items
    }

    /// Pushes items between two documents on one line that breaks only inside
    /// neighboring containers, such as function arguments:
    ///
    /// ```lua
    /// call(first, function()
    ///   body()
    /// end)
    /// ```
    pub(super) fn hug(
        &mut self,
        [open, close]: [DocId; 2],
        items: &[Item],
        stacked: DocId,
    ) {
        let Some(prefix) = self.hugged_prefix(items) else {
            self.push(stacked);
            return;
        };

        let prefix = prefix.saturating_add(self.document.node(open).flat);
        let items = self.join(items, DocId::SPACE);
        let inline = self.document.concat([open, items, close]);
        let layout = self.document.choice(inline, prefix, stacked);
        self.push(layout);
    }

    fn hugged_prefix(&self, items: &[Item]) -> Option<u32> {
        if items.iter().any(|item| item.has_comment) {
            return None;
        }

        let last_open = items.iter().rposition(|item| item.is_container)?;
        let first_open = items[..last_open]
            .iter()
            .rposition(|item| !item.is_container)
            .map_or(0, |index| index + 1);
        let (before, open) = items.split_at(first_open);
        let after = &items[last_open + 1..];

        if after.iter().any(|item| self.item_node(item).can_break) {
            return None;
        }

        let before = self
            .separated_width(before)
            .saturating_add(self.item_node(&open[0]).prefix);
        Some(before.max(self.separated_width(after)))
    }

    fn separated_width(&self, items: &[Item]) -> u32 {
        items
            .iter()
            .map(|item| self.item_node(item).flat)
            .fold(items.len() as u32, u32::saturating_add)
    }

    fn item_node(&self, item: &Item) -> Node<'s> {
        self.document.node(item.document)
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

    pub(super) fn bracketed(
        &mut self,
        children: Children,
        layout_item: fn(&mut Self, usize),
    ) {
        if children.is_empty() {
            self.token();
            self.token();
            return;
        }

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
        children: Children,
        layout_item: fn(&mut Self, usize),
    ) {
        if children.is_empty() && self.peek_past(1) == "}" {
            self.empty_braces();
            return;
        }

        self.group(|layout| {
            layout.token();
            layout.trailing_comments();

            if layout.next_token().is_some_and(|token| token.starts_line) {
                layout.push(DocId::BREAK);
            }

            layout.indent(|layout| {
                layout.push(DocId::LINE);
                layout.braced_items(children, layout_item);
            });
            layout.push(DocId::LINE);
            layout.token();
        });
    }

    fn braced_items(
        &mut self,
        mut children: Children,
        layout_item: fn(&mut Self, usize),
    ) {
        while let Some(child) = self.next_child(&mut children) {
            layout_item(self, child);

            if matches!(self.peek(), "," | ";") {
                self.skip();
            }
            if children.is_empty() {
                self.push(DocId::TRAILING_COMMA);
                self.final_comments();
            } else {
                self.insert(",");
                self.blank_line();
                self.push(DocId::LINE);
            }
        }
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
