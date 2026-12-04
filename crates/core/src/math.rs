//! The transcendental functions layout and routing use, the same on every platform.
//!
//! `f64::sin` and friends call the platform's maths library: glibc on Linux, which picks an
//! implementation by CPU, and a port of musl on WASM. They can differ in the last bit, and a
//! layout makes discrete choices (which start wins, whether a move is accepted), so one bit
//! can move a node. Sine, cosine and atan2 come from the `libm` crate, the same Rust code
//! everywhere. `sqrt` and the arithmetic operators need nothing: IEEE 754 rounds them
//! exactly.

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// Built on `sqrt`, which is exact, so it needs no library. Diagram coordinates are far
/// from where squaring would overflow.
pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}
