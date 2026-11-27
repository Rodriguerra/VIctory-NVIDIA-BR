//! Lean GPU compares for copies in the card's memory
//! (`VICTORY_CARD_COMPARE_EVERY=<D>`, ported from VI-BR-PORT bd9a382 + b817ae6):
//! a declared range is hashed/compared whole once every `D` submissions, and
//! submissions in between compare only the 64 KiB pieces found changed in the
//! last `VICTORY_CARD_COMPARE_HOT_SPAN` submissions (default 90).
//!
//! Any piece left uncompared since its last whole read that a later submission's
//! CPU->GPU send is about to rehash is compared ahead of that send
//! (`Lean::ahead`, unless `VICTORY_CARD_COMPARE_EVERY_AHEAD=0`), so no shader
//! write is ever overwritten by a rehash before reaching title memory.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// `VICTORY_CARD_COMPARE_HOT_SPAN` (90, about three frames): for how many
/// submissions after a compare found a piece changed the piece is compared
/// after every submission that declares it.
pub(super) fn hot_span() -> u64 {
    static SPAN: OnceLock<u64> = OnceLock::new();
    *SPAN.get_or_init(|| {
        std::env::var("VICTORY_CARD_COMPARE_HOT_SPAN")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(90)
    })
}

/// `VICTORY_CARD_COMPARE_EVERY=<D>` (off by default): a declared range of a
/// copy is read whole by a compare at most once in `D` submissions; the
/// compares between read only its pieces found changed in the last
/// [`hot_span`] submissions ([`Lean`]).
pub(super) fn every() -> Option<u64> {
    static EVERY: OnceLock<Option<u64>> = OnceLock::new();
    *EVERY.get_or_init(|| {
        std::env::var("VICTORY_CARD_COMPARE_EVERY")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&d| d > 0)
    })
}

/// With [`every`]: whether the pieces a compare left that a send is about to
/// hash again are compared first ([`Lean::ahead`]; on by default,
/// `VICTORY_CARD_COMPARE_EVERY_AHEAD=0` leaves them out).
pub(super) fn ahead_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_CARD_COMPARE_EVERY_AHEAD").is_none_or(|v| v != "0"))
}

/// Since the last frame-rate line ([`lean_line`]): declared ranges read
/// whole, ranges read in their hot pieces only, the pieces read of those,
/// the pieces left; pieces compared ahead of sends that hash them again
/// ([`Lean::ahead`]), of those found changed, and fetched whole for want of
/// room in the compare's results.
pub(super) static LEAN_STATS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

pub(super) mod lean_stat {
    pub(crate) const AHEAD: usize = 4;
    pub(crate) const AHEAD_FOUND: usize = 5;
    pub(crate) const AHEAD_UNCOMPARED: usize = 6;
}

/// What [`every`] goes by: for each declared range the submission whose
/// compare last read all of it, for each copy the pieces found changed and
/// when, and the ranges a compare left pieces of since their last whole read.
#[derive(Default)]
pub(super) struct Lean {
    whole: HashMap<(u64, u32, u32), u64>,
    changed: HashMap<u64, HashMap<u32, u64>>,
    cold: HashMap<u64, HashMap<(u32, u32), Cold>>,
    plans: u64,
}

struct Cold {
    from: u32,
    to: u32,
    read: HashSet<u32>,
}

impl Lean {
    /// What submission `number`'s compare reads of the declared range
    /// (`copy`, from piece `first`, `pieces` of them, offsets `bytes` of the
    /// copy): `None` for all of it, else each piece's yes or no. Called
    /// after [`Lean::ahead`] for the same submission's sends.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan(
        &mut self,
        number: u64,
        every: u64,
        span: u64,
        copy: u64,
        first: u32,
        pieces: u32,
        bytes: (u32, u32),
    ) -> Option<Vec<bool>> {
        self.plans += 1;
        if self.plans.is_multiple_of(1024) {
            self.prune(number, every);
        }
        let whole = self.whole.entry((copy, first, pieces)).or_insert(0);
        if *whole == 0 || *whole + every <= number {
            *whole = number;
            if let Some(changed) = self.changed.get_mut(&copy) {
                changed.retain(|_, n| *n + 4 * span >= number);
            }
            self.settled(copy, first, pieces);
            LEAN_STATS[0].fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let mut chosen = vec![false; pieces as usize];
        let mut hot = 0u64;
        if let Some(changed) = self.changed.get(&copy) {
            for (&p, &n) in changed {
                if n + span >= number && p >= first && p - first < pieces {
                    chosen[(p - first) as usize] = true;
                    hot += 1;
                }
            }
        }
        if hot < u64::from(pieces) {
            let cold = self.cold.entry(copy).or_default();
            let c = cold
                .entry((first, pieces))
                .or_insert_with(|| Cold { from: bytes.0, to: bytes.1, read: HashSet::new() });
            (c.from, c.to) = bytes;
            c.read.clear();
        } else {
            self.settled(copy, first, pieces);
        }
        LEAN_STATS[1].fetch_add(1, Ordering::Relaxed);
        LEAN_STATS[2].fetch_add(hot, Ordering::Relaxed);
        LEAN_STATS[3].fetch_add(u64::from(pieces) - hot, Ordering::Relaxed);
        Some(chosen)
    }

    fn settled(&mut self, copy: u64, first: u32, pieces: u32) {
        if let Some(cold) = self.cold.get_mut(&copy) {
            cold.remove(&(first, pieces));
            if cold.is_empty() {
                self.cold.remove(&copy);
            }
        }
    }

    /// Ahead of a submission's sends to `copy`, which hash its pieces in
    /// `runs` again (`[a, b)` of pieces; `None`: all of them): those of them
    /// that lie in a range a compare left in part since its last whole read,
    /// and that no compare ahead of a send has read since the range was last
    /// declared.
    pub(super) fn ahead(&mut self, copy: u64, runs: Option<&[(u32, u32)]>) -> Vec<(u32, u32, u32)> {
        let Some(cold) = self.cold.get_mut(&copy) else {
            return Vec::new();
        };
        let mut out: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for (&(first, pieces), c) in cold.iter_mut() {
            let (lo, hi) = (first, first + pieces);
            let mut take = |p: u32| {
                if c.read.insert(p) {
                    let at = out.entry(p).or_insert((c.from, c.to));
                    *at = (at.0.min(c.from), at.1.max(c.to));
                }
            };
            match runs {
                None => (lo..hi).for_each(&mut take),
                Some(runs) => {
                    for &(a, b) in runs {
                        (a.max(lo)..b.min(hi)).for_each(&mut take);
                    }
                }
            }
        }
        let out: Vec<(u32, u32, u32)> = out.into_iter().map(|(p, (from, to))| (p, from, to)).collect();
        LEAN_STATS[lean_stat::AHEAD].fetch_add(out.len() as u64, Ordering::Relaxed);
        out
    }

    fn prune(&mut self, number: u64, every: u64) {
        let cold = &self.cold;
        self.whole.retain(|&(copy, first, pieces), n| {
            *n + 64 * every >= number || cold.get(&copy).is_some_and(|c| c.contains_key(&(first, pieces)))
        });
        self.changed.retain(|_, c| !c.is_empty());
    }

    /// Submission `number`'s compare found `piece` of `copy` changed.
    pub(super) fn found(&mut self, copy: u64, piece: u32, number: u64) {
        let at = self.changed.entry(copy).or_default().entry(piece).or_insert(number);
        *at = (*at).max(number);
    }
}

/// The frame-rate line's part ([`LEAN_STATS`]), if the switch is on.
pub(super) fn lean_line(frames: f64) {
    let Some(every) = every() else {
        return;
    };
    let s: Vec<f64> = LEAN_STATS.iter().map(|n| n.swap(0, Ordering::Relaxed) as f64 / frames).collect();
    tracing::info!(
        "declared ranges read whole once in {every} submissions (VICTORY_CARD_COMPARE_EVERY, hot for {} submissions) per frame: {:.1} read whole, \
         {:.1} read in their hot pieces only, {:.0} pieces read of those, {:.0} left; {:.1} pieces left so compared ahead of \
         sends that hash them again, {:.1} of them found changed, {:.1} fetched whole for want of room",
        hot_span(),
        s[0],
        s[1],
        s[2],
        s[3],
        s[lean_stat::AHEAD],
        s[lean_stat::AHEAD_FOUND],
        s[lean_stat::AHEAD_UNCOMPARED],
    );
}

#[cfg(test)]
mod tests {
    use super::Lean;

    #[test]
    fn lean_ahead_catches_cold_piece_before_rehash() {
        let mut lean = Lean::default();
        // Submission 1: whole compare of pieces 0..10.
        assert!(lean.plan(1, 30, 90, 1, 0, 10, (0, 10 * 65536)).is_none());
        // Piece 2 was found changed.
        lean.found(1, 2, 1);
        // Submission 2: only piece 2 is hot; pieces 0..10 are left in part (cold).
        let chosen = lean.plan(2, 30, 90, 1, 0, 10, (0, 10 * 65536)).expect("partial");
        assert!(chosen[2]);
        assert!(!chosen[5]);
        // Submission 3 sends title bytes to piece 5: `ahead` must flag piece 5 once.
        let pre = lean.ahead(1, Some(&[(5, 6)]));
        assert_eq!(pre, vec![(5, 0, 10 * 65536)]);
        // A second send before re-declaration does not duplicate piece 5.
        assert!(lean.ahead(1, Some(&[(5, 6)])).is_empty());
        // Once submission 31 runs a whole compare, cold state is cleared.
        assert!(lean.plan(31, 30, 90, 1, 0, 10, (0, 10 * 65536)).is_none());
        assert!(lean.ahead(1, Some(&[(5, 6)])).is_empty());
    }
}
