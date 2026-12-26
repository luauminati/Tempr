const UNBOUNDED: u32 = u32::MAX;

const NODES_PER_TOKEN: usize = 2;
const CHILDREN_PER_TOKEN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocId(u32);

impl DocId {
    pub const EMPTY: Self = Self(0);
    pub const SPACE: Self = Self(1);
    /// A space, or a newline if its group is broken.
    pub const LINE: Self = Self(2);
    /// Nothing, or a newline if its group is broken.
    pub const SOFT_LINE: Self = Self(3);
    pub const HARD_LINE: Self = Self(4);
    /// A newline, unless the line is still empty.
    pub const FRESH_LINE: Self = Self(5);
    /// An empty line if its group is broken. A newline must follow it.
    pub const BLANK_LINE: Self = Self(6);
    pub const BREAK: Self = Self(7);
    pub const TRAILING_COMMA: Self = Self(8);
    const COMMA: Self = Self(9);
}

#[derive(Clone, Copy)]
pub enum Kind<'a> {
    Text(&'a str),
    Comment(&'a str),
    Copied {
        text: &'a str,
        indentation: u32,
    },
    Line {
        flat: &'static str,
    },
    HardLine,
    FreshLine,
    BlankLine,
    Sequence {
        start: u32,
        end: u32,
    },
    Indent(DocId),
    Group(DocId),
    Flat(DocId),
    IfBroken {
        broken: DocId,
        flat: DocId,
    },
    Choice {
        inline: DocId,
        stacked: DocId,
    },
    Hanging {
        value: DocId,
        prefers_own_line: bool,
    },
}

#[derive(Clone, Copy)]
pub struct Node<'a> {
    pub kind: Kind<'a>,
    pub flat: u32,
    pub prefix: u32,
    pub narrow_prefix: u32,
    pub can_break: bool,
}

impl Node<'_> {
    pub fn is_multiline(&self) -> bool {
        self.flat == UNBOUNDED
    }
}

const SHARED_NODES: [Node<'static>; 10] = [
    text(""),
    text(" "),
    line(Kind::Line { flat: " " }, 1),
    line(Kind::Line { flat: "" }, 0),
    line(Kind::HardLine, UNBOUNDED),
    line(Kind::FreshLine, UNBOUNDED),
    line(Kind::BlankLine, 0),
    Node {
        flat: UNBOUNDED,
        ..text("")
    },
    Node {
        kind: Kind::IfBroken {
            broken: DocId::COMMA,
            flat: DocId::EMPTY,
        },
        ..text("")
    },
    text(","),
];

const fn text(text: &str) -> Node<'_> {
    let width = text.len() as u32;

    Node {
        kind: Kind::Text(text),
        flat: width,
        prefix: width,
        narrow_prefix: width,
        can_break: false,
    }
}

const fn line(kind: Kind<'static>, flat: u32) -> Node<'static> {
    Node {
        kind,
        flat,
        prefix: 0,
        narrow_prefix: 0,
        can_break: true,
    }
}

pub struct Document<'a> {
    nodes: Vec<Node<'a>>,
    children: Vec<DocId>,
    pending: Vec<DocId>,
}

pub struct SequenceStart(usize);

impl<'a> Document<'a> {
    pub fn with_capacity(tokens: usize) -> Self {
        let mut document = Self {
            nodes: Vec::with_capacity(tokens * NODES_PER_TOKEN),
            children: Vec::with_capacity(tokens * CHILDREN_PER_TOKEN),
            pending: Vec::new(),
        };
        document.clear();
        document
    }

    pub fn clear(&mut self) {
        self.children.clear();
        self.nodes.clear();
        self.nodes.extend(SHARED_NODES);
    }

    pub fn node(&self, id: DocId) -> Node<'a> {
        self.nodes[id.0 as usize]
    }

    pub fn children(&self, start: u32, end: u32) -> &[DocId] {
        &self.children[start as usize..end as usize]
    }

    pub fn text(&mut self, text: &'a str) -> DocId {
        // Nearly all text is short, where one plain loop beats two searches.
        if text.bytes().all(|byte| byte.is_ascii() && byte != b'\n') {
            return self.add(self::text(text));
        }

        let newline = text.find('\n');
        let prefix = text_width(&text[..newline.unwrap_or(text.len())]);

        self.add(Node {
            kind: Kind::Text(text),
            flat: if newline.is_some() { UNBOUNDED } else { prefix },
            prefix,
            narrow_prefix: prefix,
            can_break: newline.is_some(),
        })
    }

    pub fn comment(&mut self, text: &'a str) -> DocId {
        self.add(Node {
            kind: Kind::Comment(text),
            ..self.node(DocId::HARD_LINE)
        })
    }

    /// Lines that are laid out already and must be followed by a newline.
    pub fn copied(&mut self, text: &'a str, indentation: u32) -> DocId {
        self.add(Node {
            kind: Kind::Copied { text, indentation },
            ..self.node(DocId::HARD_LINE)
        })
    }

    pub fn indent(&mut self, content: DocId) -> DocId {
        self.add(Node {
            kind: Kind::Indent(content),
            ..self.node(content)
        })
    }

    pub fn group(&mut self, content: DocId) -> DocId {
        self.add(Node {
            kind: Kind::Group(content),
            ..self.node(content)
        })
    }

    /// A group that stays on one line even if it does not fit.
    pub fn flat(&mut self, content: DocId) -> DocId {
        let width = self.node(content).flat;

        self.add(Node {
            kind: Kind::Flat(content),
            flat: width,
            prefix: width,
            narrow_prefix: width,
            can_break: false,
        })
    }

    pub fn if_broken(&mut self, broken: DocId, flat: DocId) -> DocId {
        self.add(Node {
            kind: Kind::IfBroken { broken, flat },
            flat: self.node(flat).flat,
            ..self.node(broken)
        })
    }

    pub fn choice(
        &mut self,
        inline: DocId,
        inline_prefix: u32,
        stacked: DocId,
    ) -> DocId {
        self.add(Node {
            kind: Kind::Choice { inline, stacked },
            flat: self.node(inline).flat,
            prefix: inline_prefix,
            narrow_prefix: self.node(stacked).narrow_prefix.min(inline_prefix),
            can_break: true,
        })
    }

    pub fn hanging(&mut self, value: DocId, prefers_own_line: bool) -> DocId {
        self.add(Node {
            kind: Kind::Hanging {
                value,
                prefers_own_line,
            },
            flat: self.node(value).flat.saturating_add(1),
            prefix: 0,
            narrow_prefix: 0,
            can_break: true,
        })
    }

    pub fn concat<const N: usize>(&mut self, items: [DocId; N]) -> DocId {
        let start = self.start_sequence();
        self.pending.extend(items);
        self.finish_sequence(start)
    }

    pub fn start_sequence(&self) -> SequenceStart {
        SequenceStart(self.pending.len())
    }

    pub fn push(&mut self, item: DocId) {
        self.pending.push(item);
    }

    pub fn finish_sequence(&mut self, start: SequenceStart) -> DocId {
        if let [item] = self.pending[start.0..] {
            self.pending.pop();
            return item;
        }

        let first_child = self.children.len() as u32;
        let mut sequence = self.nodes[DocId::EMPTY.0 as usize];

        for item in self.pending.drain(start.0..) {
            let node = &self.nodes[item.0 as usize];
            sequence.flat = sequence.flat.saturating_add(node.flat);

            if !sequence.can_break {
                sequence.prefix = sequence.prefix.saturating_add(node.prefix);
                sequence.narrow_prefix =
                    sequence.narrow_prefix.saturating_add(node.narrow_prefix);
                sequence.can_break = node.can_break;
            }
            self.children.push(item);
        }

        sequence.kind = Kind::Sequence {
            start: first_child,
            end: self.children.len() as u32,
        };
        self.add(sequence)
    }

    fn add(&mut self, node: Node<'a>) -> DocId {
        let id = DocId(self.nodes.len() as u32);
        self.nodes.push(node);
        id
    }
}

/// Counts UTF-16 units, the columns most editors report.
pub fn text_width(text: &str) -> u32 {
    if text.is_ascii() {
        text.len() as u32
    } else {
        text.encode_utf16().count() as u32
    }
}
