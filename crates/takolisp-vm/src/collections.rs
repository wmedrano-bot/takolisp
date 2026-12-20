/// Compact bitset-backed set of `u32` values.
pub mod int_set;
/// Generational arena slab and typed handles.
pub mod slab;

pub use int_set::{IntSet, OutOfBounds};
pub use slab::{Handle, InvalidHandle, Slab, SlabOverflow};
