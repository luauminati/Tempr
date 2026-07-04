use super::{Children, DocId, Layout};

impl<'s> Layout<'s> {
    pub(super) fn type_parameters(&mut self, children: &mut Children) {
        if self.peek() != "<" {
            return;
        }

        self.group(|layout| {
            layout.token();
            layout.indent(|layout| {
                layout.separate(DocId::SOFT_LINE);
                layout.type_parameter(children);

                while layout.take(",") {
                    layout.separate(DocId::LINE);
                    layout.type_parameter(children);
                }
                layout.final_comments();
            });
            layout.push(DocId::SOFT_LINE);
            layout.token();
        });
    }

    fn type_parameter(&mut self, children: &mut Children) {
        self.token();
        self.take("...");

        if self.peek() == "=" {
            self.space();
            self.word();
            let default = self.child(children);
            self.verbatim(default);
        }
    }
}
