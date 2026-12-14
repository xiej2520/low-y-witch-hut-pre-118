//! Which 1.13–1.17 release the model follows. Each generation difference between them is a branch on this.

use crate::cubiomes;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Version {
    V1_13,
    V1_14,
    V1_15,
    V1_16,
    V1_17,
}

/// Where `applyCarvers` takes the list of carvers (and so the ocean cave chance) for each source chunk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarverBiome {
    /// 1.13.2: each source chunk's biome at its block origin (1:1).
    SourceBlock,
    /// 1.14.4: the carved chunk's biome array at index 0 (its block origin, 2D 1:1 voronoi).
    TargetBlock,
    /// 1.15.2: the carved chunk's biome at its block origin, through the 1:1 zoom.
    TargetZoom,
    /// 1.16.5: the carved chunk's 1:4 biome at its origin.
    TargetQuart,
    /// 1.17.1: each source chunk's 1:4 biome at its origin.
    SourceQuart,
}

impl Version {
    pub const ALL: [Version; 5] = [Version::V1_13, Version::V1_14, Version::V1_15, Version::V1_16, Version::V1_17];

    pub fn parse(s: &str) -> Option<Version> {
        Version::ALL.into_iter().find(|v| s == v.name() || s == &v.name()[..4])
    }

    pub fn name(self) -> &'static str {
        match self {
            Version::V1_13 => "1.13.2",
            Version::V1_14 => "1.14.4",
            Version::V1_15 => "1.15.2",
            Version::V1_16 => "1.16.5",
            Version::V1_17 => "1.17.1",
        }
    }

    /// Ported and checked against the real game so far.
    pub fn supported(self) -> bool {
        true
    }

    /// cubiomes' `MCVersion` for this release.
    pub fn cubiomes(self) -> i32 {
        cubiomes::mc_version(match self {
            Version::V1_13 => 13,
            Version::V1_14 => 14,
            Version::V1_15 => 15,
            Version::V1_16 => 16,
            Version::V1_17 => 17,
        })
    }

    pub fn carver_biome(self) -> CarverBiome {
        match self {
            Version::V1_13 => CarverBiome::SourceBlock,
            Version::V1_14 => CarverBiome::TargetBlock,
            Version::V1_15 => CarverBiome::TargetZoom,
            Version::V1_16 => CarverBiome::TargetQuart,
            Version::V1_17 => CarverBiome::SourceQuart,
        }
    }
}
