//! Lists of words grouped by their first byte, so that a scan tries at each
//! offset only the words that can start there instead of every word.

/// A list of at most 32 words and, for each byte, which of them start with
/// it (bit `i` of entry `b` is set when word `i` starts with byte `b`).
pub(super) struct FirstByteIndex {
    words: &'static [&'static str],
    starts: [u32; 256],
}

impl FirstByteIndex {
    /// The index of `words`. Built in a `const`, where more than 32 words
    /// fail to compile.
    #[cfg_attr(mutants, mutants::skip)]
    pub(super) const fn of(words: &'static [&'static str]) -> Self {
        let mut starts = [0_u32; 256];
        let mut word = 0;
        while word < words.len() {
            if let [first, ..] = words[word].as_bytes() {
                starts[*first as usize] |= 1 << word;
            }
            word += 1;
        }
        Self { words, starts }
    }

    /// The words that start with `byte`, in list order.
    pub(super) fn starting_with(&self, byte: u8) -> impl Iterator<Item = &'static str> {
        let words = self.words;
        let mut pending = self.starts[usize::from(byte)];
        std::iter::from_fn(move || {
            if pending == 0 {
                return None;
            }
            let word = pending.trailing_zeros();
            pending &= pending - 1;
            words.get(usize::try_from(word).ok()?).copied()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FirstByteIndex;

    const WORDS: FirstByteIndex = FirstByteIndex::of(&["sh", "cat", "", "sleep(", "s", "curl"]);

    fn starting_with(byte: u8) -> Vec<&'static str> {
        WORDS.starting_with(byte).collect()
    }

    #[test]
    fn each_byte_yields_exactly_the_words_it_starts() {
        assert_eq!(starting_with(b's'), ["sh", "sleep(", "s"]);
        assert_eq!(starting_with(b'c'), ["cat", "curl"]);
        assert!(starting_with(b'x').is_empty());
        assert!(starting_with(0).is_empty());
        assert!(starting_with(0xff).is_empty());
    }

    #[test]
    fn thirty_two_words_fit() {
        const ALL: &[&str] = &[
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q",
            "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "zz",
        ];
        const INDEX: FirstByteIndex = FirstByteIndex::of(ALL);
        assert_eq!(INDEX.starting_with(b'z').collect::<Vec<_>>(), ["z", "zz"]);
        assert_eq!(INDEX.starting_with(b'a').collect::<Vec<_>>(), ["a"]);
    }
}
