use crate::{
    IndentStyle, Options,
    document::{DocId, Document, Kind, Node, text_width},
};
use std::{iter, mem};

#[derive(Clone, Copy)]
struct Frame {
    document: DocId,
    level: u32,
    is_flat: bool,
    following: u32,
}

pub struct Printer<'a> {
    output: String,
    options: Options,
    column: u32,
    level: u32,
    is_line_empty: bool,
    has_moved_copies: bool,
    /// Comments that go behind the line, or below it after the first.
    comments: Vec<&'a str>,
    /// An explicit stack, so nesting cannot overflow the thread's.
    pending: Vec<Frame>,
}

impl<'a> Printer<'a> {
    pub fn new(options: Options, capacity: usize) -> Self {
        Self {
            output: String::with_capacity(capacity),
            options,
            column: 0,
            level: 0,
            is_line_empty: true,
            has_moved_copies: false,
            comments: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn finish(self) -> String {
        self.output
    }

    /// Whether copied lines ended up at a level other than their own, which
    /// leaves the lines after the first one in the wrong column.
    pub fn has_moved_copies(&self) -> bool {
        self.has_moved_copies
    }

    pub fn blank_line(&mut self) {
        self.output.push('\n');
    }

    pub fn print_line(&mut self, document: &Document<'a>, root: DocId) {
        self.pending.push(Frame {
            document: root,
            level: 0,
            is_flat: false,
            following: 0,
        });

        while let Some(frame) = self.pending.pop() {
            self.print(document, frame);
        }

        if !self.is_line_empty || !self.comments.is_empty() {
            self.newline(0);
        }
    }

    fn print(&mut self, document: &Document<'a>, frame: Frame) {
        let node = document.node(frame.document);

        match node.kind {
            Kind::Text(text) => self.write_text(text, node),
            Kind::Comment(text) => self.comments.push(text),
            Kind::Copied { text, indentation } => {
                self.start_line();
                self.has_moved_copies |= self.indentation() != indentation;
                self.output.push_str(text);
            }
            Kind::Line { flat } if frame.is_flat => {
                self.write_text(flat, node);
            }
            Kind::Line { .. } | Kind::HardLine => self.newline(frame.level),
            Kind::FreshLine => {
                if !self.is_line_empty || !self.comments.is_empty() {
                    self.newline(frame.level);
                }
            }
            Kind::BlankLine => {
                if !frame.is_flat {
                    self.newline(frame.level);
                    self.is_line_empty = false;
                }
            }
            Kind::Sequence { start, end } => {
                self.push_sequence(
                    document,
                    document.children(start, end),
                    frame,
                );
            }
            Kind::Indent(content) => self.pending.push(Frame {
                document: content,
                level: frame.level + 1,
                ..frame
            }),
            Kind::Group(content) => self.pending.push(Frame {
                document: content,
                is_flat: frame.is_flat || self.fits(node.flat, frame),
                ..frame
            }),
            Kind::Flat(content) => self.pending.push(Frame {
                document: content,
                is_flat: true,
                ..frame
            }),
            Kind::IfBroken { broken, flat } => self.pending.push(Frame {
                document: if frame.is_flat { flat } else { broken },
                ..frame
            }),
            Kind::Choice { inline, stacked } => {
                let is_flat = frame.is_flat || self.fits(node.flat, frame);
                let is_inline = is_flat
                    || self.column.saturating_add(node.prefix)
                        <= self.options.column_width;

                self.pending.push(Frame {
                    document: if is_inline { inline } else { stacked },
                    is_flat,
                    ..frame
                });
            }
            Kind::Hanging {
                value,
                prefers_own_line,
            } => {
                let value_node = document.node(value);
                self.hang(value, value_node, prefers_own_line, frame);
            }
        }
    }

    fn hang(
        &mut self,
        document: DocId,
        value: Node<'_>,
        prefers_own_line: bool,
        frame: Frame,
    ) {
        let own_level = frame.level + 1;
        let own_line_width = self
            .indent_width(own_level)
            .saturating_add(value.flat)
            .saturating_add(frame.following);
        let same_line_width = self
            .column
            .saturating_add(1)
            .saturating_add(value.narrow_prefix);

        let moves = !frame.is_flat
            && !self.fits(value.flat.saturating_add(1), frame)
            && (prefers_own_line
                && own_line_width <= self.options.column_width
                || same_line_width > self.options.column_width);

        let level = if moves {
            self.newline(own_level);
            own_level
        } else {
            self.output.push(' ');
            self.column += 1;
            frame.level
        };

        self.pending.push(Frame {
            document,
            level,
            ..frame
        });
    }

    fn fits(&self, flat: u32, frame: Frame) -> bool {
        self.column
            .saturating_add(flat)
            .saturating_add(frame.following)
            <= self.options.column_width
    }

    fn push_sequence(
        &mut self,
        document: &Document<'_>,
        items: &[DocId],
        frame: Frame,
    ) {
        let mut following = frame.following;

        for item in items.iter().rev() {
            self.pending.push(Frame {
                document: *item,
                following,
                ..frame
            });

            let node = document.node(*item);
            following = if frame.is_flat {
                node.flat.saturating_add(following)
            } else if node.can_break {
                node.prefix
            } else {
                node.prefix.saturating_add(following)
            };
        }
    }

    fn write_text(&mut self, text: &str, node: Node<'_>) {
        if text.is_empty() {
            return;
        }

        self.start_line();
        self.output.push_str(text);
        self.column = if node.is_multiline() {
            let last_line = text.rsplit('\n').next().unwrap_or(text);
            text_width(last_line)
        } else {
            self.column + node.flat
        };
    }

    fn start_line(&mut self) {
        if !self.is_line_empty {
            return;
        }

        self.is_line_empty = false;
        let character = match self.options.indent_style {
            IndentStyle::Tabs => '\t',
            IndentStyle::Spaces => ' ',
        };
        let count = self.indentation() as usize;
        self.output.extend(iter::repeat_n(character, count));
    }

    /// The characters before the current line.
    fn indentation(&self) -> u32 {
        match self.options.indent_style {
            IndentStyle::Tabs => self.level,
            IndentStyle::Spaces => self.indent_width(self.level),
        }
    }

    fn newline(&mut self, level: u32) {
        // Only separators end in a space: a comment may have moved one to
        // the end of the line.
        while self.output.ends_with(' ') {
            self.output.pop();
        }

        let comment_level = self.level.max(level);

        for (index, comment) in
            mem::take(&mut self.comments).into_iter().enumerate()
        {
            if index > 0 {
                self.output.push('\n');
                self.level = comment_level;
                self.is_line_empty = true;
            } else if !self.is_line_empty {
                self.output.push(' ');
            }
            self.start_line();
            self.output.push_str(comment);
        }

        self.output.push('\n');
        self.level = level;
        self.column = self.indent_width(level);
        self.is_line_empty = true;
    }

    fn indent_width(&self, level: u32) -> u32 {
        level * self.options.indent_width
    }
}
