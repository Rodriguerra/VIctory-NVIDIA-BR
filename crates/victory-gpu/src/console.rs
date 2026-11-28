//! Which console the title runs on. Titles pick settings (resolution,
//! memory budgets) by it, so the user chooses; Series X unless told.

use std::sync::atomic::{AtomicBool, Ordering};

const GIB: usize = 1 << 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Console {
    #[default]
    SeriesX,
    SeriesS,
}

impl Console {
    /// The GPU's pipes and packers, which the addresses of the XOR swizzle
    /// modes depend on.
    pub fn pipes(self) -> victory_formats::texture::PipeConfig {
        match self {
            Console::SeriesX => victory_formats::texture::PipeConfig::Pipes32Packers8,
            Console::SeriesS => victory_formats::texture::PipeConfig::Pipes8Packers4,
        }
    }

    /// Title memory in bytes: (GPU-optimal, standard).
    /// - Series X (Advanced): 10 GiB GPU-optimal + 3.5 GiB standard.
    /// - Series S (Advanced, March 2024+ GDKX 2026.10): 8,032 MiB GPU-optimal +
    ///   540 MiB standard = 8,572 MiB total.
    pub const fn title_memory(self) -> (usize, usize) {
        match self {
            Console::SeriesX => (10 * GIB, 7 * GIB / 2),
            Console::SeriesS => (8_032 << 20, 540 << 20),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Console::SeriesX => "Xbox Series X",
            Console::SeriesS => "Xbox Series S",
        }
    }
}

static SERIES_S: AtomicBool = AtomicBool::new(false);

/// Set before the title starts.
pub fn set(console: Console) {
    SERIES_S.store(console == Console::SeriesS, Ordering::Relaxed);
}

pub fn current() -> Console {
    if SERIES_S.load(Ordering::Relaxed) {
        Console::SeriesS
    } else {
        Console::SeriesX
    }
}
