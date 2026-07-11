use super::{Children, DocId, Layout};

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
    ) -> Vec<DocId> {
        let mut items = Vec::new();

        while let Some(child) = self.next_child(&mut children) {
            let is_last = children.next == children.end;
            let document = self.build(|layout| {
                layout_item(layout, child);

                if !is_last {
                    layout.token();
                }

                if !is_last || end == ListEnd::Bracket {
                    layout.trailing_comments();
                }
            });

            items.push(document);
        }

        items
    }

    pub(super) fn join(&mut self, items: &[DocId], separator: DocId) -> DocId {
        self.build(|layout| {
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    layout.push(separator);
                }
                layout.push(*item);
            }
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
