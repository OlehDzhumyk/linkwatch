//! The clocks of the host live in the crate `lw-clock` (task 0583); this keeps their old path.

pub use lw_clock::{boot_id, boot_ns, mono_ns};
