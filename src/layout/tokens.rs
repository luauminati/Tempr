use super::{DocId, Layout, Token, TokenKind};

impl<'s> Layout<'s> {
    pub(super) fn next_token(&self) -> Option<&'s Token<'s>> {
        self.syntax.tokens.get(self.position)
    }

    pub(super) fn at_comment(&self) -> bool {
        self.next_token().is_some_and(Token::is_comment)
    }

    pub(super) fn peek(&self) -> &'s str {
        self.peek_past(0)
    }

    pub(super) fn peek_past(&self, count: usize) -> &'s str {
        self.syntax.tokens[self.position..]
            .iter()
            .filter(|token| !token.is_comment())
            .nth(count)
            .map_or("", |token| &token.text)
    }

    pub(super) fn token(&mut self) {
        self.leading_comments();

        if let Some(token) = self.next_token() {
            let text = self.document.text(&token.text);
            self.push(text);
            self.position += 1;
        }
    }

    pub(super) fn word(&mut self) {
        self.token();
        self.space();
    }

    pub(super) fn skip(&mut self) {
        self.leading_comments();
        self.position += 1;
    }

    pub(super) fn take(&mut self, text: &str) -> bool {
        let is_next = self.peek() == text;

        if is_next {
            self.token();
        }
        is_next
    }

    pub(super) fn trailing_comments(&mut self) {
        while let Some(token) = self.next_token()
            && !token.starts_line
            && self.ends_line(self.position)
        {
            let comment = self.document.comment(&token.text);
            self.push(comment);
            self.position += 1;
        }
    }

    pub(super) fn ends_line(&self, position: usize) -> bool {
        self.syntax.tokens[position..]
            .iter()
            .enumerate()
            .take_while(|(index, token)| *index == 0 || !token.starts_line)
            .all(|(_, token)| token.is_comment())
    }

    pub(super) fn leading_comments(&mut self) {
        self.trailing_comments();

        while let Some(token) = self.next_token()
            && token.is_comment()
        {
            if self.has_own_line(self.position) {
                self.own_line_comment();
                self.push(DocId::FRESH_LINE);
            } else if self.ends_line(self.position) {
                self.trailing_comments();
            } else {
                self.inline_comment();
            }
        }
    }

    pub(super) fn has_own_line(&self, position: usize) -> bool {
        self.syntax.tokens[position].starts_line && self.ends_line(position)
    }

    pub(super) fn own_line_comment(&mut self) {
        let comment = &self.syntax.tokens[self.position];
        self.push(DocId::FRESH_LINE);

        if comment.kind == TokenKind::LineComment {
            self.push(DocId::BREAK);
        }

        let comment = self.document.text(&comment.text);
        self.push(comment);
        self.position += 1;
    }

    pub(super) fn inline_comment(&mut self) {
        let comment = &self.syntax.tokens[self.position];
        let comment = self.document.text(&comment.text);
        let is_before_operand = !self.peek().starts_with('}')
            && !matches!(self.peek(), ")" | "]" | "," | ";" | "." | ":" | "?");

        if is_before_operand {
            self.push(comment);
            self.push(DocId::SPACE);
        } else {
            self.push(DocId::SPACE);
            self.push(comment);
        }
        self.position += 1;
    }

    pub(super) fn final_comments(&mut self) {
        self.trailing_comments();

        while let Some(token) = self.next_token()
            && token.is_comment()
            && self.has_own_line(self.position)
        {
            self.blank_line();
            self.own_line_comment();
        }
    }

    pub(super) fn blank_line(&mut self) {
        self.trailing_comments();

        if self
            .next_token()
            .is_some_and(|token| token.follows_blank_line)
        {
            self.push(DocId::BLANK_LINE);
        }
    }

    pub(super) fn verbatim(&mut self, index: usize) {
        self.leading_comments();

        let Some(first) = self.next_token() else {
            return;
        };
        let end = self.node(index).offset as usize;
        let text = self.document.text(&self.syntax.source[first.start..end]);
        self.push(text);

        self.position = self
            .syntax
            .tokens
            .partition_point(|token| token.start < end);
    }
}
