use super::{Binary, Unary};

/// `xz` marks unknown bits. Where marked, a set data bit means Z instead of X.
/// Unused high bits are always clear in both planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    data: u64,
    xz: u64,
    width: usize,
}

const fn mask(width: usize) -> u64 {
    u64::MAX >> (64 - width)
}

impl Value {
    pub(super) const fn new(data: u64, xz: u64, width: usize) -> Self {
        let width = match width {
            0 => 1,
            65.. => 64,
            _ => width,
        };
        Self {
            data: data & mask(width),
            xz: xz & mask(width),
            width,
        }
    }

    pub const fn unknown(width: usize) -> Self {
        Self::new(0, u64::MAX, width)
    }

    pub const fn high_z(width: usize) -> Self {
        Self::new(u64::MAX, u64::MAX, width)
    }

    pub(super) const fn fill(width: usize, digit: char) -> Self {
        match digit {
            '0' => Self::new(0, 0, width),
            '1' => Self::new(u64::MAX, 0, width),
            'z' | 'Z' => Self::high_z(width),
            _ => Self::unknown(width),
        }
    }

    pub const fn width(self) -> usize {
        self.width
    }

    pub const fn bit(self, index: usize) -> char {
        if index >= self.width {
            return 'X';
        }
        let bit = 1 << index;
        match (self.xz & bit != 0, self.data & bit != 0) {
            (false, false) => '0',
            (false, true) => '1',
            (true, false) => 'X',
            (true, true) => 'Z',
        }
    }

    pub const fn resize(self, width: usize) -> Self {
        Self::new(self.data, self.xz, width)
    }

    pub const fn truth(self) -> Option<bool> {
        if self.data & !self.xz != 0 {
            Some(true)
        } else if self.xz == 0 {
            Some(false)
        } else {
            None
        }
    }

    pub(super) const fn append(self, lower: Self) -> Self {
        // The width pass ensures the combined width never exceeds 64.
        Self::new(
            (self.data << lower.width) | lower.data,
            (self.xz << lower.width) | lower.xz,
            self.width + lower.width,
        )
    }

    pub(super) const fn select(self, index: Self) -> Self {
        if index.xz != 0 || index.data >= self.width as u64 {
            return Self::unknown(1);
        }
        Self::new(self.data >> index.data, self.xz >> index.data, 1)
    }

    pub(super) const fn slice(self, high: usize, low: usize) -> Self {
        // Out-of-bounds bits in a part-select read as X.
        let extended = self.xz | !mask(self.width);
        Self::new(self.data >> low, extended >> low, high - low + 1)
    }

    pub(super) const fn merge(self, other: Self) -> Self {
        let different = (self.data ^ other.data) | (self.xz ^ other.xz);
        Self::new(self.data & !different, self.xz | different, self.width)
    }

    const fn unknown_digit(self) -> char {
        match (self.xz == mask(self.width), self.xz & !self.data == 0) {
            (true, true) => 'z',
            (true, false) if self.data == 0 => 'x',
            (_, true) => 'Z',
            (_, false) => 'X',
        }
    }

    pub fn format(self, radix: char) -> String {
        let size = match radix.to_ascii_lowercase() {
            'b' => 1,
            'o' => 3,
            'h' => 4,
            _ if self.xz != 0 => return self.unknown_digit().to_string(),
            _ => return self.data.to_string(),
        };
        (0..self.width)
            .step_by(size)
            .rev()
            .map(|low| {
                let digit = self.slice(self.width.min(low + size) - 1, low);
                if digit.xz == 0 {
                    char::from(b"0123456789abcdef"[usize::from(digit.data.to_le_bytes()[0])])
                } else {
                    digit.unknown_digit()
                }
            })
            .collect()
    }

    const fn logic(v: Option<bool>) -> Self {
        match v {
            Some(true) => Self::new(1, 0, 1),
            Some(false) => Self::new(0, 0, 1),
            None => Self::unknown(1),
        }
    }

    const fn invert(self) -> Self {
        Self::new(!self.data & !self.xz, self.xz, self.width)
    }

    pub(super) fn unary(self, op: Unary) -> Self {
        use Unary as U;
        match op {
            U::Plus => self,
            U::Minus if self.xz == 0 => Self::new(self.data.wrapping_neg(), 0, self.width),
            U::Minus => Self::unknown(self.width),
            U::Invert => self.invert(),
            U::Or => Self::logic(self.truth()),
            U::Nor | U::Not => Self::logic(self.truth()).invert(),
            U::And => Self::logic(self.invert().truth()).invert(),
            U::Nand => Self::logic(self.invert().truth()),
            U::Xor | U::Xnor => {
                let parity = !self.data.count_ones().is_multiple_of(2);
                Self::logic((self.xz == 0).then_some(parity ^ matches!(op, U::Xnor)))
            }
        }
    }

    const fn and(self, other: Self) -> Self {
        let possible = (self.data | self.xz) & (other.data | other.xz);
        let xz = self.xz | other.xz;
        Self::new(possible & !xz, possible & xz, self.width)
    }

    const fn shift(self, count: Self, left: bool) -> Self {
        if count.xz != 0 {
            return Self::unknown(self.width);
        }
        if count.data >= 64 {
            return Self::new(0, 0, self.width);
        }
        if left {
            Self::new(self.data << count.data, self.xz << count.data, self.width)
        } else {
            Self::new(self.data >> count.data, self.xz >> count.data, self.width)
        }
    }

    pub(super) fn binary(self, op: Binary, rhs: Self) -> Self {
        use Binary as B;
        let (a, b) = (self.data, rhs.data);
        let xz = self.xz | rhs.xz;
        let number = |n| Self::new(n, 0, self.width);
        match op {
            B::LogicalAnd => Self::logic(self.truth()).and(Self::logic(rhs.truth())),
            B::LogicalOr => Self::logic(self.truth())
                .invert()
                .and(Self::logic(rhs.truth()).invert())
                .invert(),
            B::And => self.and(rhs),
            B::Or => self.invert().and(rhs.invert()).invert(),
            B::Xor | B::Xnor => {
                let xor = Self::new((a ^ b) & !xz, xz, self.width);
                if matches!(op, B::Xnor) {
                    xor.invert()
                } else {
                    xor
                }
            }
            B::ShiftLeft | B::ShiftRight => self.shift(rhs, matches!(op, B::ShiftLeft)),
            B::CaseEq => Self::logic(Some(self == rhs)),
            B::CaseNe => Self::logic(Some(self != rhs)),
            B::Eq | B::Ne => {
                let mismatch = (a ^ b) & !xz != 0;
                Self::logic((mismatch || xz == 0).then_some(mismatch == matches!(op, B::Ne)))
            }
            B::Less | B::LessEq | B::Greater | B::GreaterEq if xz != 0 => Self::unknown(1),
            B::Less => Self::logic(Some(a < b)),
            B::LessEq => Self::logic(Some(a <= b)),
            B::Greater => Self::logic(Some(a > b)),
            B::GreaterEq => Self::logic(Some(a >= b)),
            _ if xz != 0 => Self::unknown(self.width),
            B::Add => number(a.wrapping_add(b)),
            B::Subtract => number(a.wrapping_sub(b)),
            B::Multiply => number(a.wrapping_mul(b)),
            B::Divide => a
                .checked_div(b)
                .map_or_else(|| Self::unknown(self.width), number),
            B::Modulo => a
                .checked_rem(b)
                .map_or_else(|| Self::unknown(self.width), number),
        }
    }
}
