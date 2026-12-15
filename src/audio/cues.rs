//! One ordering for the offline packer and the runtime mixer.
pub const SHOT: &str = "shot";
pub const HIT: &str = "hit";
pub const AMBIENT: &str = "ambient";

// Entries follow the event bits from least to most significant.
pub const CUES: [&str; 32] = [
    "jump",
    "dodge",
    "land",
    "splash",
    "grapple",
    "slide",
    "loot",
    "level",
    "break",
    "hurt",
    "relay",
    "deploy",
    "win",
    "enemy",
    "step",
    "arc",
    "solar",
    "void",
    "gate",
    "cast",
    "implosion",
    "eruption",
    "thunder",
    "vortex",
    "overslop",
    "sidewinder",
    "wildfire",
    "fang",
    "breacher",
    "goliath",
    "breaker",
    "incoming",
];

// Royale cues follow the `royale::SFX_*` bits from least to most significant.
pub const ROYALE: [&str; 16] = [
    "mark",
    "mark-armor",
    "elim",
    "plate-break",
    "distant",
    "volley",
    "zone",
    "leap",
    "canopy",
    "take-gun",
    "take-ammo",
    "take-armor",
    "take-heal",
    "heal",
    "struck",
    "struck-armor",
];

/// Royale reports for the arsenal, by weapon id. The blade keeps its own.
pub const GUNS: [&str; 8] = [
    "gun-0", "gun-1", "gun-2", "gun-3", "gun-4", "gun-5", "", "gun-7",
];
/// The event bit each weapon's original shot rides on.
pub const SHOT_BITS: [u32; 8] = [0, 1 << 15, 1 << 16, 1 << 17, 1 << 25, 1 << 26, 0, 1 << 28];

/// Royale beds: the carrier ride, the fall, and the storm outside the ring.
pub const CARRIER: &str = "carrier";
pub const FREEFALL: &str = "freefall";
pub const BURN: &str = "burn";

const TITANS: [&str; 12] = [
    "pistons", "seismic", "grind", "rift", "reentry", "starfall", "vacuum", "crush", "choir",
    "sweep", "verdict", "decree",
];

macro_rules! parts {
    ($prefix:literal) => {
        &[
            concat!($prefix, "out"),
            concat!($prefix, "in"),
            concat!($prefix, "ready"),
        ]
    };
}

pub const RELOADS: [&[&str]; 8] = [
    parts!(""),
    parts!("arc-"),
    parts!("solar-"),
    parts!("void-"),
    parts!("sidewinder-"),
    parts!("wildfire-"),
    &[], // Fang
    parts!("breacher-"),
];

pub fn names() -> impl Iterator<Item = &'static str> {
    [
        SHOT, HIT, "fall", "blackout", "updraft", "sleeve", "knock", "bell", AMBIENT,
    ]
    .into_iter()
    .chain(CUES)
    .chain(TITANS)
    .chain(RELOADS.into_iter().flatten().copied())
    .chain(ROYALE)
    .chain(GUNS.into_iter().filter(|g| !g.is_empty()))
    .chain([CARRIER, FREEFALL, BURN])
}
