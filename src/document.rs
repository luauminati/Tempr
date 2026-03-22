const UNBOUNDED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocId(u32);

impl DocId {
    pub const LINE: Self = Self(0);
    pub const SOFT_LINE: Self = Self(1);
    pub const HARD_LINE: Self = Self(2);
    pub const INDENTED_LINE: Self = Self(3);
    pub const SPACE: Self = Self(4);
}

#[derive(Clone, Copy)]
pub enum Kind<'a> {
    Text(&'a str),
    Line { flat: &'static str },
    HardLine,
    Sequence { start: u32, end: u32 },
    Indent(DocId),
    Group(DocId),
    IfBroken { broken: DocId, flat: DocId },
}

#[derive(Clone, Copy)]
pub struct Node<'a> {
    pub kind: Kind<'a>,
    pub flat: u32,
    pub prefix: u32,
    pub can_break: bool,
}

const SHARED_NODES: [Node<'static>; 5] = [
    line(Kind::Line { flat: " " }, 1),
    line(Kind::Line { flat: "" }, 0),
    line(Kind::HardLine, UNBOUNDED),
    line(Kind::Indent(DocId::LINE), 1),
    Node {
        kind: Kind::Text(" "),
        flat: 1,
        prefix: 1,
        can_break: false,
    },
];

const fn line(kind: Kind<'static>, flat: u32) -> Node<'static> {
    Node {
        kind,
        flat,
        prefix: 0,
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
    pub fn new() -> Self {
        Self {
            nodes: SHARED_NODES.to_vec(),
            children: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.nodes.truncate(SHARED_NODES.len());
        self.children.clear();
    }

    pub fn node(&self, id: DocId) -> Node<'a> {
        self.nodes[id.0 as usize]
    }

    pub fn children(&self, start: u32, end: u32) -> &[DocId] {
        &self.children[start as usize..end as usize]
    }

    pub fn text(&mut self, text: &'a str) -> DocId {
        let newline = text.find('\n');
        let prefix = text_width(&text[..newline.unwrap_or(text.len())]);

        self.add(Node {
            kind: Kind::Text(text),
            flat: if newline.is_some() { UNBOUNDED } else { prefix },
            prefix,
            can_break: newline.is_some(),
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

    pub fn if_broken(&mut self, broken: DocId, flat: DocId) -> DocId {
        self.add(Node {
            kind: Kind::IfBroken { broken, flat },
            flat: self.node(flat).flat,
            ..self.node(broken)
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
        let mut sequence = Node {
            kind: Kind::HardLine,
            flat: 0,
            prefix: 0,
            can_break: false,
        };

        for item in self.pending.drain(start.0..) {
            let node = self.nodes[item.0 as usize];
            sequence.flat = sequence.flat.saturating_add(node.flat);

            if !sequence.can_break {
                sequence.prefix = sequence.prefix.saturating_add(node.prefix);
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
