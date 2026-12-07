//! Which rows of the incident table a pack keeps when it cannot hold all of them (task 0369).
//! The pack sets the number of rows and writes the note that says how they were chosen.

use super::Audience;

/// Which rows a list keeps when it cannot hold all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOrder {
    /// The longest (equal duration: the newest).
    Longest,
    /// The network-caused ones before the inconclusive ones, then the longest.
    NetworkFirst,
}

impl RowOrder {
    /// The first times a provider reads must be confirmed ones: inconclusive episodes are often
    /// long and would fill the list.
    #[must_use]
    pub fn of(audience: Audience) -> Self {
        if audience == Audience::Isp { Self::NetworkFirst } else { Self::Longest }
    }

    /// The `n` of `newest_first` that this order keeps, still newest first. `key` gives
    /// whether an item is inconclusive, and its duration in seconds.
    pub fn keep<T>(self, newest_first: &[T], n: usize, key: impl Fn(&T) -> (bool, f64)) -> Vec<&T> {
        let rank = |item: &T| {
            let (inconclusive, duration_s) = key(item);
            (inconclusive && self == Self::NetworkFirst, duration_s)
        };
        let mut picked: Vec<(usize, &T)> = newest_first.iter().enumerate().collect();
        picked.sort_by(|a, b| {
            let (a, b) = (rank(a.1), rank(b.1));
            a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)) // stable: newer stays ahead
        });
        picked.truncate(n);
        picked.sort_by_key(|(i, _)| *i);
        picked.into_iter().map(|(_, item)| item).collect()
    }
}
