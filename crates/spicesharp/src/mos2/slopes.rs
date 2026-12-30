//! Forward derivatives in the three oriented gate, drain and bulk voltages.
//! Keep the Newton matrix, AC gains and charge slopes on the same branches
//! of the channel equations, including when a process correction is active.
use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Default)]
pub(super) struct Value {
    pub v: f64,
    pub d: [f64; 3],
}

impl Value {
    pub const fn fixed(v: f64) -> Self {
        Self { v, d: [0.; 3] }
    }

    pub const fn input(v: f64, axis: usize) -> Self {
        let mut value = Self::fixed(v);
        value.d[axis] = 1.;
        value
    }

    fn chain(self, v: f64, slope: f64) -> Self {
        Self {
            v,
            d: self.d.map(|x| slope * x),
        }
    }

    pub fn sqrt(self) -> Self {
        let root = self.v.sqrt();
        self.chain(root, 0.5 / root)
    }

    pub fn exp(self) -> Self {
        let v = self.v.exp();
        self.chain(v, v)
    }

    pub fn pow(self, exponent: f64) -> Self {
        let v = self.v.powf(exponent);
        self.chain(v, exponent * v / self.v)
    }

    pub fn positive(self) -> Self {
        if self.v <= 0. { Self::default() } else { self }
    }
}

impl Neg for Value {
    type Output = Self;
    fn neg(self) -> Self {
        self.chain(-self.v, -1.)
    }
}

impl Add for Value {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self {
            v: self.v + b.v,
            d: std::array::from_fn(|i| self.d[i] + b.d[i]),
        }
    }
}

impl Sub for Value {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self {
            v: self.v - b.v,
            d: std::array::from_fn(|i| self.d[i] - b.d[i]),
        }
    }
}

impl Mul for Value {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self {
            v: self.v * b.v,
            d: std::array::from_fn(|i| self.v.mul_add(b.d[i], b.v * self.d[i])),
        }
    }
}

impl Div for Value {
    type Output = Self;
    fn div(self, b: Self) -> Self {
        let v = self.v / b.v;
        Self {
            v,
            d: std::array::from_fn(|i| (-v).mul_add(b.d[i], self.d[i]) / b.v),
        }
    }
}

macro_rules! scalar {
    ($trait:ident, $op:ident) => {
        impl $trait<f64> for Value {
            type Output = Self;
            fn $op(self, b: f64) -> Self {
                self.$op(Self::fixed(b))
            }
        }
        impl $trait<Value> for f64 {
            type Output = Value;
            fn $op(self, b: Value) -> Value {
                Value::fixed(self).$op(b)
            }
        }
    };
}

scalar!(Add, add);
scalar!(Sub, sub);
scalar!(Mul, mul);
scalar!(Div, div);
