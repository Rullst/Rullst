//! What reading a text further under [`Ruleset::V13_1`](super::Ruleset::V13_1)
//! may cost.
//!
//! The scan of the detector is one pass, but the statements, calls and word
//! pairs of the 13.1 rules are read on from where they start, and a crafted
//! text makes many of them read the same bytes: line comments that hide a `;`
//! each, one long name behind them all. So one budget is granted per screened
//! text (a JSON body has one for all its strings), in proportion to its
//! length, and all that reads on takes from it. A text that spends it is
//! refused: in 440 MiB of source code, documentation and web pages, line by
//! line, none took more than a fifth.

use std::cell::Cell;

/// The steps granted for each byte of a text, and for a text of any length.
/// A step is one byte read, or work that takes about as long.
const PER_BYTE: usize = 40;
const PER_TEXT: usize = 8 * 1024;

/// The steps of finding the end of the separators at an offset, or of judging
/// how a value reads.
pub(super) const LOOKUP: usize = 48;

pub(super) struct Budget {
    left: Cell<usize>,
}

impl Budget {
    /// For a text of `length` bytes.
    pub(super) fn of(length: usize) -> Self {
        let granted = length.saturating_mul(PER_BYTE).saturating_add(PER_TEXT);
        Self {
            left: Cell::new(granted),
        }
    }

    /// One that no text spends, to count the steps with [`Self::taken`].
    #[cfg(test)]
    pub(super) fn endless() -> Self {
        Self {
            left: Cell::new(usize::MAX),
        }
    }

    /// The steps taken from an [`endless`](Self::endless) budget.
    #[cfg(test)]
    pub(super) fn taken(&self) -> usize {
        usize::MAX - self.left.get()
    }

    /// Takes `steps`; `false` when none are left after them. What reads on
    /// then goes to the end of the text, so that it stops.
    pub(super) fn charge(&self, steps: usize) -> bool {
        let left = self.left.get().saturating_sub(steps);
        self.left.set(left);
        left > 0
    }

    pub(super) fn is_spent(&self) -> bool {
        self.left.get() == 0
    }

    pub(super) fn left(&self) -> usize {
        self.left.get()
    }

    /// The length of the run of `bytes` that `include` accepts, or of as much
    /// of it as can be paid for.
    pub(super) fn run_length(&self, bytes: &[u8], include: impl Fn(u8) -> bool) -> usize {
        let length = bytes
            .iter()
            .take(self.left.get())
            .take_while(|byte| include(**byte))
            .count();
        self.charge(length);
        length
    }
}

/// Whether the 13.1 rules refuse `text` for what it says, not for its budget.
#[cfg(test)]
pub(super) fn refused_as_read(text: &str) -> bool {
    let budget = Budget::of(text.len());
    super::text::inspect(text, super::Ruleset::V13_1, &budget) && !budget.is_spent()
}

#[cfg(test)]
#[path = "budget_tests.rs"]
mod tests;
