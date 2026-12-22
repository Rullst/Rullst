//! Terminal lines that never panic. `println!` and `eprintln!` do when the
//! stream fails, as when the program that read it has exited, and would stop a
//! query, or a migration before its record is written.

use std::fmt::Arguments;
use std::io::Write;

/// Writes one line to standard output, or drops it when the stream fails.
pub fn __stdout_line(line: Arguments<'_>) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// [`__stdout_line`] with the arguments of `println!`.
macro_rules! stdout_line {
    ($($argument:tt)*) => {
        $crate::__stdout_line(::std::format_args!($($argument)*))
    };
}
pub(crate) use stdout_line;
