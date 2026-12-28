use super::{
    BinaryOp, Chunk, Expr, ExprKind, Function, Local, LocalId, Location,
    Position, Stat, StatKind, TableItem, UnaryOp,
};

const UNARY_OPERATORS: [UnaryOp; 3] =
    [UnaryOp::Not, UnaryOp::Minus, UnaryOp::Len];
const BINARY_OPERATORS: [BinaryOp; 16] = [
    BinaryOp::Add,
    BinaryOp::Sub,
    BinaryOp::Mul,
    BinaryOp::Div,
    BinaryOp::FloorDiv,
    BinaryOp::Mod,
    BinaryOp::Pow,
    BinaryOp::Concat,
    BinaryOp::CompareEq,
    BinaryOp::CompareNe,
    BinaryOp::CompareLt,
    BinaryOp::CompareLe,
    BinaryOp::CompareGt,
    BinaryOp::CompareGe,
    BinaryOp::And,
    BinaryOp::Or,
];

mod expr {
    pub const NIL: u8 = 0;
    pub const BOOLEAN: u8 = 1;
    pub const NUMBER: u8 = 2;
    pub const INTEGER: u8 = 3;
    pub const STRING: u8 = 4;
    pub const LOCAL: u8 = 5;
    pub const GLOBAL: u8 = 6;
    pub const VARARGS: u8 = 7;
    pub const GROUP: u8 = 8;
    pub const UNARY: u8 = 9;
    pub const BINARY: u8 = 10;
    pub const INDEX_NAME: u8 = 11;
    pub const INDEX_EXPR: u8 = 12;
    pub const CALL: u8 = 13;
    pub const FUNCTION: u8 = 14;
    pub const TABLE: u8 = 15;
    pub const IF_ELSE: u8 = 16;
    pub const TYPE_ASSERTION: u8 = 17;
    pub const INTERPOLATED_STRING: u8 = 18;
    pub const INSTANTIATE: u8 = 19;
    pub const OTHER: u8 = 20;
}

mod stat {
    pub const BLOCK: u8 = 0;
    pub const LOCAL: u8 = 1;
    pub const ASSIGN: u8 = 2;
    pub const COMPOUND_ASSIGN: u8 = 3;
    pub const EXPRESSION: u8 = 4;
    pub const RETURN: u8 = 5;
    pub const IF: u8 = 6;
    pub const WHILE: u8 = 7;
    pub const REPEAT: u8 = 8;
    pub const NUMERIC_FOR: u8 = 9;
    pub const GENERIC_FOR: u8 = 10;
    pub const LOCAL_FUNCTION: u8 = 11;
    pub const FUNCTION: u8 = 12;
    pub const BREAK: u8 = 13;
    pub const CONTINUE: u8 = 14;
    pub const TYPE_DECLARATION: u8 = 15;
    pub const OTHER: u8 = 16;
}

/// Returns None if the stream is malformed.
pub fn decode(bytes: &[u8]) -> Option<Chunk> {
    let mut reader = Reader {
        bytes,
        offset: 0,
        locals: Vec::new(),
    };
    let root = reader.statement()?;

    (reader.offset == bytes.len()).then_some(Chunk {
        root,
        locals: reader.locals,
    })
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    locals: Vec<Local>,
}

impl Reader<'_> {
    fn statement(&mut self) -> Option<Stat> {
        let tag = self.u8()?;
        let location = self.location()?;
        let kind = self.statement_kind(tag)?;

        Some(Stat { location, kind })
    }

    fn statement_kind(&mut self, tag: u8) -> Option<StatKind> {
        Some(match tag {
            stat::BLOCK => StatKind::Block(self.sequence(Self::statement)?),
            stat::LOCAL => StatKind::Local {
                variables: self.sequence(Self::local)?,
                values: self.expressions()?,
            },
            stat::ASSIGN => StatKind::Assign {
                targets: self.expressions()?,
                values: self.expressions()?,
            },
            stat::COMPOUND_ASSIGN => StatKind::CompoundAssign {
                op: self.binary_operator()?,
                target: self.expression()?,
                value: self.expression()?,
            },
            stat::EXPRESSION => StatKind::Expression(self.expression()?),
            stat::RETURN => StatKind::Return(self.expressions()?),
            stat::IF => StatKind::If {
                binding: self.optional(Self::local)?,
                condition: self.expression()?,
                then_body: Box::new(self.statement()?),
                else_body: self.optional(Self::statement)?.map(Box::new),
            },
            stat::WHILE => StatKind::While {
                condition: self.expression()?,
                body: Box::new(self.statement()?),
            },
            stat::REPEAT => StatKind::Repeat {
                body: Box::new(self.statement()?),
                condition: self.expression()?,
            },
            stat::NUMERIC_FOR => StatKind::NumericFor {
                variable: self.local()?,
                from: self.expression()?,
                to: self.expression()?,
                step: self.optional(Self::expression)?,
                body: Box::new(self.statement()?),
            },
            stat::GENERIC_FOR => StatKind::GenericFor {
                variables: self.sequence(Self::local)?,
                values: self.expressions()?,
                body: Box::new(self.statement()?),
            },
            stat::LOCAL_FUNCTION => StatKind::LocalFunction {
                name: self.local()?,
                function: self.expression()?,
            },
            stat::FUNCTION => StatKind::Function {
                name: self.expression()?,
                function: self.expression()?,
            },
            stat::BREAK => StatKind::Break,
            stat::CONTINUE => StatKind::Continue,
            stat::TYPE_DECLARATION => StatKind::TypeDeclaration,
            stat::OTHER => StatKind::Other,
            _ => return None,
        })
    }

    fn expression(&mut self) -> Option<Expr> {
        let tag = self.u8()?;
        let location = self.location()?;
        let kind = self.expression_kind(tag)?;

        Some(Expr { location, kind })
    }

    fn expression_kind(&mut self, tag: u8) -> Option<ExprKind> {
        Some(match tag {
            expr::NIL => ExprKind::Nil,
            expr::BOOLEAN => ExprKind::Boolean(self.flag()?),
            expr::NUMBER => ExprKind::Number(f64::from_bits(self.u64()?)),
            expr::INTEGER => ExprKind::Integer(self.u64()?.cast_signed()),
            expr::STRING => ExprKind::String(self.bytes()?.to_vec()),
            expr::LOCAL => ExprKind::Local(self.local()?),
            expr::GLOBAL => ExprKind::Global(self.name()?),
            expr::VARARGS => ExprKind::Varargs,
            expr::GROUP => ExprKind::Group(self.boxed()?),
            expr::UNARY => ExprKind::Unary {
                op: self.unary_operator()?,
                value: self.boxed()?,
            },
            expr::BINARY => ExprKind::Binary {
                op: self.binary_operator()?,
                left: self.boxed()?,
                right: self.boxed()?,
            },
            expr::INDEX_NAME => ExprKind::IndexName {
                table: self.boxed()?,
                name: self.bytes()?.to_vec(),
                name_location: self.location()?,
                method: self.flag()?,
            },
            expr::INDEX_EXPR => ExprKind::IndexExpr {
                table: self.boxed()?,
                key: self.boxed()?,
            },
            expr::CALL => ExprKind::Call {
                function: self.boxed()?,
                args: self.expressions()?,
                self_call: self.flag()?,
            },
            expr::FUNCTION => ExprKind::Function(Box::new(self.function()?)),
            expr::TABLE => ExprKind::Table(self.sequence(|reader| {
                Some(TableItem {
                    key: reader.optional(Self::expression)?,
                    value: reader.expression()?,
                })
            })?),
            expr::IF_ELSE => ExprKind::IfElse {
                condition: self.boxed()?,
                then_value: self.boxed()?,
                else_value: self.boxed()?,
            },
            expr::TYPE_ASSERTION => ExprKind::TypeAssertion(self.boxed()?),
            expr::INTERPOLATED_STRING => ExprKind::InterpolatedString {
                texts: self
                    .sequence(|reader| Some(reader.bytes()?.to_vec()))?,
                values: self.expressions()?,
            },
            expr::INSTANTIATE => ExprKind::Instantiate(self.boxed()?),
            expr::OTHER => ExprKind::Other,
            _ => return None,
        })
    }

    fn function(&mut self) -> Option<Function> {
        Some(Function {
            receiver: self.optional(Self::local)?,
            parameters: self.sequence(Self::local)?,
            variadic: self.flag()?,
            body: self.statement()?,
            debug_name: self.name()?,
        })
    }

    fn boxed(&mut self) -> Option<Box<Expr>> {
        self.expression().map(Box::new)
    }

    fn expressions(&mut self) -> Option<Vec<Expr>> {
        self.sequence(Self::expression)
    }

    fn local(&mut self) -> Option<LocalId> {
        let index = self.u32()?;
        let known = self.locals.len();

        if index as usize == known {
            let name = self.name()?;
            let location = self.location()?;
            self.locals.push(Local { name, location });
        } else if index as usize > known {
            return None;
        }

        Some(LocalId(index))
    }

    fn unary_operator(&mut self) -> Option<UnaryOp> {
        let code = self.u8()?;

        UNARY_OPERATORS.get(usize::from(code)).copied()
    }

    fn binary_operator(&mut self) -> Option<BinaryOp> {
        let code = self.u8()?;

        BINARY_OPERATORS.get(usize::from(code)).copied()
    }

    fn sequence<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let count = self.u32()? as usize;
        if count > self.bytes.len() - self.offset {
            return None;
        }

        (0..count).map(|_| item(self)).collect()
    }

    fn optional<T>(
        &mut self,
        item: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<Option<T>> {
        if self.flag()? {
            item(self).map(Some)
        } else {
            Some(None)
        }
    }

    fn location(&mut self) -> Option<Location> {
        Some(Location {
            begin: self.position()?,
            end: self.position()?,
        })
    }

    fn position(&mut self) -> Option<Position> {
        Some(Position {
            line: self.u32()?,
            column: self.u32()?,
        })
    }

    fn name(&mut self) -> Option<String> {
        let bytes = self.bytes()?;

        String::from_utf8(bytes.to_vec()).ok()
    }

    fn bytes(&mut self) -> Option<&[u8]> {
        let length = self.u32()? as usize;

        self.take(length)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn u32(&mut self) -> Option<u32> {
        let bytes = self.take(4)?;

        Some(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    }

    fn u64(&mut self) -> Option<u64> {
        let bytes = self.take(8)?;

        Some(u64::from_le_bytes(bytes.try_into().expect("eight bytes")))
    }

    fn take(&mut self, length: usize) -> Option<&[u8]> {
        let end = self
            .offset
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())?;
        let bytes = &self.bytes[self.offset..end];
        self.offset = end;

        Some(bytes)
    }
}
