use super::{Layout, NodeKind};

impl Layout<'_> {
    pub(super) fn is_container(&self, index: usize) -> bool {
        let index = self.unwrapped(index);

        match self.kind(index) {
            NodeKind::Function => true,
            NodeKind::Table => !self.children(index).is_empty(),
            _ => false,
        }
    }

    pub(super) fn breaks_inside(&self, index: usize) -> bool {
        let index = self.unwrapped(index);

        match self.kind(index) {
            NodeKind::Call => self.call_breaks_inside(index),
            NodeKind::Binary => {
                let [first, last] = self.operand_pair(index);
                self.breaks_inside(first) || self.is_container(last)
            }
            _ => self.is_container(index),
        }
    }

    fn call_breaks_inside(&self, index: usize) -> bool {
        let mut arguments = self.children(index);
        let callee = self.child(&mut arguments);
        let is_function_call = self.kind(callee) == NodeKind::Group
            && self.is_container(callee + 1);

        if is_function_call {
            return true;
        }
        if let Some(argument) = self.only_child(arguments) {
            return self.breaks_inside(argument);
        }

        while let Some(argument) = self.next_child(&mut arguments) {
            if self.is_container(argument) {
                return true;
            }
        }
        false
    }
}
