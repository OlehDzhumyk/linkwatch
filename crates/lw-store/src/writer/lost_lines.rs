//! Which lines of a failed day file are lost (task 0598): only the ones that are not in the file.

use std::io::{BufWriter, Write};

/// Closes `w` without a flush and counts the lines that did not reach the file. `BufWriter` keeps
/// exactly the bytes that were not written, and each line ends in a newline, so each newline left
/// in the buffer is one line that is not complete in the file. One exception: when only the
/// newline of a line is left, the line is in the file, and the next open puts its newline back
/// (`recover::repair_tail`).
///
/// A line is "in the file" when the OS took it. After a failed fsync the OS can still lose it; that
/// cannot be counted, and the lines are readable in the file until then.
pub(super) fn unwritten_lines<W: Write>(w: BufWriter<W>) -> u64 {
    let (_, rest) = w.into_parts();
    let rest = rest.unwrap_or_else(|panicked| panicked.into_inner());
    let ends = rest.iter().filter(|b| **b == b'\n').count() as u64;
    ends - u64::from(rest.first() == Some(&b'\n'))
}

#[cfg(test)]
#[path = "lost_lines_tests.rs"]
mod tests;
