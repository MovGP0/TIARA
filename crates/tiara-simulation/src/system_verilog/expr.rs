//! Unsigned packed `SystemVerilog` expressions. Nodes are in postorder, with one
//! parent each: determine natural widths upwards, propagate context downwards,
//! then evaluate once. Neither evaluation nor destruction recurses.
mod parse;
#[cfg(test)]
mod tests;
mod value;

pub(super) use value::Value;

#[derive(Clone, Debug)]
pub(super) struct Expr(Vec<Node>);

#[derive(Clone, Debug)]
enum Node {
    Constant(Value),
    Fill(char),
    Name(String),
    Unary(Unary, usize),
    Binary(Binary, usize, usize),
    Conditional(usize, usize, usize),
    Concat(Vec<usize>),
    Index(usize, usize),
    Slice(usize, usize, usize),
}

#[derive(Clone, Copy, Debug)]
enum Unary {
    Plus,
    Minus,
    Not,
    Invert,
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
}

#[derive(Clone, Copy, Debug)]
enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    ShiftLeft,
    ShiftRight,
    Less,
    Greater,
    LessEq,
    GreaterEq,
    Eq,
    Ne,
    CaseEq,
    CaseNe,
    And,
    Or,
    Xor,
    Xnor,
    LogicalAnd,
    LogicalOr,
}

fn check_width(width: usize) -> Result<usize, String> {
    if (1..=64).contains(&width) {
        Ok(width)
    } else {
        Err("SystemVerilog vectors must be 1 to 64 bits wide".into())
    }
}

impl Node {
    fn width(&self, widths: &[usize], value: Option<Value>) -> Result<usize, String> {
        use Binary as B;
        let width = match *self {
            Self::Name(_) => value.ok_or("Missing signal")?.width(),
            Self::Constant(v) => v.width(),
            Self::Unary(Unary::Plus | Unary::Minus | Unary::Invert, a)
            | Self::Binary(B::ShiftLeft | B::ShiftRight, a, _) => widths[a],
            Self::Conditional(_, a, b)
            | Self::Binary(
                B::Add
                | B::Subtract
                | B::Multiply
                | B::Divide
                | B::Modulo
                | B::And
                | B::Or
                | B::Xor
                | B::Xnor,
                a,
                b,
            ) => widths[a].max(widths[b]),
            Self::Concat(ref parts) => parts.iter().map(|&i| widths[i]).sum(),
            Self::Slice(_, high, low) => high - low + 1,
            Self::Fill(_) | Self::Index(..) | Self::Unary(..) | Self::Binary(..) => 1,
        };
        check_width(width)
    }

    fn propagate(&self, width: usize, widths: &mut [usize]) {
        use Binary as B;
        match *self {
            Self::Unary(Unary::Plus | Unary::Minus | Unary::Invert, a)
            | Self::Binary(B::ShiftLeft | B::ShiftRight, a, _) => widths[a] = width,
            Self::Conditional(_, a, b)
            | Self::Binary(
                B::Add
                | B::Subtract
                | B::Multiply
                | B::Divide
                | B::Modulo
                | B::And
                | B::Or
                | B::Xor
                | B::Xnor,
                a,
                b,
            ) => {
                widths[a] = width;
                widths[b] = width;
            }
            Self::Binary(
                B::Less
                | B::Greater
                | B::LessEq
                | B::GreaterEq
                | B::Eq
                | B::Ne
                | B::CaseEq
                | B::CaseNe,
                a,
                b,
            ) => {
                widths[a] = widths[a].max(widths[b]);
                widths[b] = widths[a];
            }
            _ => {}
        }
    }

    fn evaluate(&self, width: usize, values: &[Value], current: Value) -> Value {
        let value = match *self {
            Self::Name(_) => current,
            Self::Constant(v) => v,
            Self::Fill(c) => Value::fill(width, c),
            Self::Unary(op, a) => values[a].unary(op),
            Self::Binary(op, a, b) => values[a].binary(op, values[b]),
            Self::Conditional(c, a, b) => match values[c].truth() {
                Some(true) => values[a],
                Some(false) => values[b],
                None => values[a].merge(values[b]),
            },
            Self::Concat(ref parts) => {
                let mut out = values[parts[0]];
                for &i in &parts[1..] {
                    out = out.append(values[i]);
                }
                out
            }
            Self::Index(a, b) => values[a].select(values[b]),
            Self::Slice(a, high, low) => values[a].slice(high, low),
        };
        value.resize(width)
    }
}

impl Expr {
    pub(super) const fn cost(&self) -> usize {
        self.0.len()
    }

    pub(super) fn names(&self) -> Vec<&str> {
        self.0
            .iter()
            .filter_map(|node| match node {
                Node::Name(name) => Some(name.as_str()),
                _ => None,
            })
            .collect()
    }

    pub(super) fn eval(
        &self,
        lookup: &impl Fn(&str) -> Option<Value>,
        width: Option<usize>,
    ) -> Result<Value, String> {
        let mut widths = Vec::with_capacity(self.0.len());
        let mut values = Vec::with_capacity(self.0.len());
        for node in &self.0 {
            let value = if let Node::Name(name) = node {
                Some(lookup(name).ok_or_else(|| format!("Unknown SystemVerilog signal {name}"))?)
            } else {
                None
            };
            widths.push(node.width(&widths, value)?);
            values.push(value.unwrap_or_else(|| Value::unknown(1)));
        }
        let root = self.0.len() - 1;
        let target = check_width(width.unwrap_or(widths[root]))?;
        widths[root] = target.max(widths[root]);
        for (i, node) in self.0.iter().enumerate().rev() {
            node.propagate(widths[i], &mut widths);
        }
        for (i, node) in self.0.iter().enumerate() {
            values[i] = node.evaluate(widths[i], &values, values[i]);
        }
        Ok(values[root].resize(target))
    }
}
