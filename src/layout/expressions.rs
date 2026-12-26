use super::{Children, DocId, Layout, NodeKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hang {
    Indented,
    Aligned,
}

impl<'s> Layout<'s> {
    pub(super) fn expression(&mut self, index: usize) {
        self.hung_expression(index, Hang::Indented);
    }

    pub(super) fn hung_expression(&mut self, index: usize, hang: Hang) {
        let mut children = self.children(index);

        match self.kind(index) {
            NodeKind::Group => self.enclosed(index + 1),
            NodeKind::RedundantGroup => {
                self.skip();
                let content = self.child(&mut children);
                self.hung_expression(content, hang);
                self.skip();
            }
            NodeKind::Field
            | NodeKind::Method
            | NodeKind::Index
            | NodeKind::Call
            | NodeKind::Instantiate => self.chain(index),
            NodeKind::Function => {
                self.attributes(DocId::SPACE);
                self.token();
                self.function_body(index);
            }
            NodeKind::Table => self.braced(children, Self::table_item),
            NodeKind::Unary => self.unary(children),
            NodeKind::Binary => self.binary(index, hang),
            NodeKind::Cast => {
                let value = self.child(&mut children);
                self.expression(value);
                self.space();
                self.word();
                let target = self.child(&mut children);
                self.type_annotation(target);
            }
            NodeKind::Conditional => self.conditional(index),
            NodeKind::InterpolatedString => {
                self.interpolated_string(children);
            }
            _ => self.token(),
        }
    }

    fn enclosed(&mut self, content: usize) {
        let is_compound = matches!(
            self.kind(self.unwrapped(content)),
            NodeKind::Binary | NodeKind::Conditional
        );

        if !is_compound {
            self.token();
            self.expression(content);
            self.token();
            return;
        }

        self.group(|layout| {
            layout.token();
            layout.indent(|layout| {
                layout.separate(DocId::SOFT_LINE);
                layout.hung_expression(content, Hang::Aligned);
                layout.trailing_comments();
            });
            layout.push(DocId::SOFT_LINE);
            layout.token();
        });
    }

    fn table_item(&mut self, index: usize) {
        let mut children = self.children(index);

        match self.kind(index) {
            NodeKind::NamedItem => self.token(),
            NodeKind::KeyedItem => {
                let key = self.child(&mut children);
                self.index_brackets(key);
            }
            _ => {
                self.expression(index);
                return;
            }
        }

        self.space();
        self.word();
        let value = self.child(&mut children);
        self.expression(value);
    }

    pub(super) fn index_brackets(&mut self, content: usize) {
        let is_bracket_string = self.syntax.tokens[self.position..]
            .iter()
            .filter(|token| !token.is_comment())
            .skip(1)
            .find(|token| token.text != "(")
            .is_some_and(|token| token.text.starts_with('['));

        if !is_bracket_string {
            self.enclosed(content);
            return;
        }

        self.token();
        self.push(DocId::SPACE);
        self.expression(content);
        self.push(DocId::SPACE);
        self.token();
    }

    fn unary(&mut self, mut children: Children) {
        let operator = self.peek();
        self.token();

        let operand = self.child(&mut children);
        // Two minus signs would start a comment.
        let starts_comment =
            operator == "-" && self.first_printed(operand).starts_with('-');

        if operator == "not" || starts_comment {
            self.space();
        }
        self.expression(operand);
    }

    /// Lays out operators of the same precedence, each on its own line if
    /// they do not fit on one:
    ///
    /// ```lua
    /// local value = first
    ///   and second
    ///   and third
    /// ```
    fn binary(&mut self, index: usize, hang: Hang) {
        let mut operands = Vec::new();
        let precedence = self.node(index).value;
        self.operands(index, precedence, true, &mut operands);

        let first = operands[0];
        let rest = self.build(|layout| {
            for operand in &operands[1..] {
                layout.push(DocId::LINE);
                layout.push(*operand);
            }
        });
        let rest = match hang {
            Hang::Indented => self.document.indent(rest),
            Hang::Aligned => rest,
        };
        let stacked = self.document.concat([first, rest]);
        let stacked = self.document.group(stacked);

        if !self.breaks_inside(index) {
            self.push(stacked);
            return;
        }

        let inline = self.build(|layout| {
            layout.push(first);
            for operand in &operands[1..] {
                layout.push(DocId::SPACE);
                layout.push(*operand);
            }
        });

        let [_, last] = self.operand_pair(index);
        let prefix = if self.breaks_inside(last) {
            self.document.node(inline).prefix
        } else {
            let rest = self.document.node(rest).flat;
            self.document.node(first).prefix.max(rest)
        };
        let choice = self.document.choice(inline, prefix, stacked);
        self.push(choice);
    }

    fn operands(
        &mut self,
        index: usize,
        precedence: i32,
        is_last: bool,
        operands: &mut Vec<DocId>,
    ) {
        let node = self.node(index);

        if node.kind != NodeKind::Binary || node.value != precedence {
            let operand = self.build(|layout| {
                if !operands.is_empty() {
                    layout.leading_comments();
                    layout.word();
                }
                layout.expression(index);

                if !is_last {
                    layout.trailing_comments();
                }
            });
            operands.push(operand);
            return;
        }

        let [left, right] = self.operand_pair(index);
        self.operands(left, precedence, false, operands);
        self.operands(right, precedence, is_last, operands);
    }

    pub(super) fn operand_pair(&self, index: usize) -> [usize; 2] {
        let mut children = self.children(index);
        let left = self.child(&mut children);
        [left, self.child(&mut children)]
    }

    /// Lays out an if expression that is too long with a line per branch:
    ///
    /// ```lua
    /// if condition
    ///   then consequence
    ///   elseif condition then consequence
    ///   else alternative
    /// ```
    fn conditional(&mut self, index: usize) {
        self.group(|layout| {
            let mut children = layout.children(index);
            layout.condition(&mut children);

            layout.indent(|layout| {
                layout.separate(DocId::LINE);
                let mut alternative = layout.branch(&mut children);

                while layout.peek() == "elseif" {
                    children = layout.children(alternative);
                    layout.separate(DocId::LINE);
                    layout.condition(&mut children);
                    layout.space();
                    alternative = layout.branch(&mut children);
                }

                layout.separate(DocId::LINE);
                layout.word();
                layout.expression(alternative);
            });
        });
    }

    fn condition(&mut self, children: &mut Children) {
        self.word();
        self.condition_binding(children);
        let condition = self.child(children);
        self.expression(condition);
    }

    fn branch(&mut self, children: &mut Children) -> usize {
        self.word();
        let consequence = self.child(children);
        self.expression(consequence);
        self.child(children)
    }

    fn interpolated_string(&mut self, mut children: Children) {
        self.token();

        while let Some(value) = self.next_child(&mut children) {
            // Two braces would be an error.
            if self.first_printed(value) == "{" {
                self.space();
            }
            self.expression(value);
            self.token();
        }
    }

    /// The first token of an expression without its redundant parentheses.
    fn first_printed(&self, mut index: usize) -> &'s str {
        let mut parentheses = 0;

        loop {
            match self.kind(index) {
                NodeKind::RedundantGroup => parentheses += 1,
                NodeKind::Binary | NodeKind::Cast => {}
                _ => break,
            }
            index += 1;
        }

        // Comments at the end of a line move behind everything else on it.
        let tokens = &self.syntax.tokens;
        (self.position..tokens.len())
            .filter(|position| !self.ends_line(*position))
            .map(|position| &tokens[position])
            .take(parentheses + 1)
            .find(|token| token.text != "(")
            .map_or("(", |token| &token.text)
    }
}
