use super::{Children, DocId, Layout, Pass, Printer, Token};

impl<'s> Layout<'s> {
    pub(super) fn root(&mut self, printer: &mut Printer<'s>) {
        let mut statements = self.children(0);
        let mut is_first = true;

        while let Some(token) = self.next_token() {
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
                    layout.block_statement(statement);
                } else {
                    layout.token();
                }
                layout.trailing_comments();
            });

            printer.print_line(&self.document, line);
            self.document.clear();
        }
    }

    fn block_statement(&mut self, statement: usize) {
        if self.pass != Pass::Again || !self.copy(statement) {
            self.statement(statement);
        }
    }

    /// Copies a statement, unless a comment is in or beside it.
    fn copy(&mut self, statement: usize) -> bool {
        let end = self.node(statement).offset as usize;
        let tokens = &self.syntax.tokens[self.position..];
        let count = tokens
            .iter()
            .position(|token| token.start >= end || token.is_comment())
            .unwrap_or(tokens.len());
        let is_whole = tokens
            .get(count)
            .is_none_or(|next| next.start >= end && next.starts_line);

        if count == 0 || !is_whole {
            return false;
        }

        let text = &self.syntax.source[tokens[0].start..end];
        let indentation = self.syntax.indentation(&tokens[0]).len();
        let copied = self.document.copied(text, indentation as u32);
        self.push(copied);
        self.position += count;
        true
    }

    pub(super) fn block(&mut self, mut statements: Children) {
        self.indent(|layout| {
            let mut is_first = true;

            loop {
                layout.trailing_comments();

                let Some(token) = layout.next_token() else {
                    return;
                };

                if statements.is_empty() && layout.starts_next_branch() {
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
                    layout.block_statement(statement);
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

    pub(super) fn blank_line_before_comment(&mut self) {
        if self.at_comment() {
            self.blank_line();
        }
    }

    pub(super) fn block_until_end(&mut self, statements: Children) {
        if statements.is_empty() && !self.at_comment() {
            self.space();
        } else {
            self.block(statements);
            self.push(DocId::HARD_LINE);
        }
        self.token();
    }

    pub(super) fn block_until_keyword(&mut self, block: usize) {
        self.block(self.children(block));
        self.push(DocId::HARD_LINE);
        self.token();
    }
}
