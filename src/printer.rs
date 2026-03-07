use crate::{
    Options,
    document::{DocId, Document, Kind, text_width},
};

#[derive(Clone, Copy)]
struct Frame {
    document: DocId,
    indent: u32,
    is_flat: bool,
    following: u32,
}

pub struct Printer {
    output: String,
    column: u32,
    options: Options,
    /// An explicit stack, so nesting cannot overflow the thread's.
    pending: Vec<Frame>,
}

impl Printer {
    pub fn new(options: Options, capacity: usize) -> Self {
        Self {
            output: String::with_capacity(capacity),
            column: 0,
            options,
            pending: Vec::new(),
        }
    }

    pub fn finish(self) -> String {
        self.output
    }

    pub fn print_line(
        &mut self,
        document: &Document<'_>,
        root: DocId,
        depth: u32,
    ) {
        let indent = depth * self.options.indent_width;
        self.write_indent(indent);
        self.pending.push(Frame {
            document: root,
            indent,
            is_flat: false,
            following: 0,
        });

        while let Some(frame) = self.pending.pop() {
            self.print(document, frame);
        }

        self.output.push('\n');
    }

    fn print(&mut self, document: &Document<'_>, frame: Frame) {
        let node = document.node(frame.document);

        match node.kind {
            Kind::Text(text) => self.write_text(text, node.flat),
            Kind::Line { flat } if frame.is_flat => {
                self.write_text(flat, node.flat);
            }
            Kind::Line { .. } | Kind::HardLine => {
                self.output.push('\n');
                self.write_indent(frame.indent);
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
                indent: frame.indent + self.options.indent_width,
                ..frame
            }),
            Kind::Group(content) => {
                let width = self
                    .column
                    .saturating_add(node.flat)
                    .saturating_add(frame.following);

                self.pending.push(Frame {
                    document: content,
                    is_flat: frame.is_flat
                        || width <= self.options.column_width,
                    ..frame
                });
            }
            Kind::IfBroken { broken, flat } => self.pending.push(Frame {
                document: if frame.is_flat { flat } else { broken },
                ..frame
            }),
        }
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

    fn write_text(&mut self, text: &str, flat_width: u32) {
        self.output.push_str(text);
        self.column = match text.rfind('\n') {
            Some(newline) => text_width(&text[newline + 1..]),
            None => self.column + flat_width,
        };
    }

    fn write_indent(&mut self, indent: u32) {
        self.output
            .extend(std::iter::repeat_n(' ', indent as usize));
        self.column = indent;
    }
}
