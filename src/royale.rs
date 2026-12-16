//! The battle royale: the carrier flight, the drop, the closing ring, loot,
//! the rival crews and the end of the match. Every rule here runs inside the
//! deterministic 60 Hz tick, so a match replays from its seed and inputs.
//!
//! Rivals live in a roster. Those near the player are promoted into the
//! horde's bodies, where they move, aim and shoot with full simulation.
//! The rest are simulated cheaply at 4 Hz: they loot, rotate to the ring
//! and fight each other. Every body is driven by the same rules either way,
//! so a remote session can later replace any rival with a person.
use crate::{
    enemies::{Attack, Bot, ROLE_CRITTER, ROLE_RIVAL},
    world, State,
};
use exact_game_core::{
    math::{atan2, sin_cos, sqrt},
    Data, Input, Player,
};

/// Rivals in a match. With the player that makes thirty.
pub const RIVALS: usize = 29;
/// Loot spots across the basin, plus room for what fallen players drop.
pub const LOOT: usize = 640;
/// Supply caches: clusters of loot in built-up ground. The first few are
/// rich and draw the hot drops.
pub const CACHES: usize = 24;
pub const RICH_CACHES: usize = 6;
pub const FEED: usize = 5;
/// Horde bodies reserved for nearby rivals. The rest are wildlife.
pub const RIVAL_SLOTS: usize = 16;

// Sound cues the royale raises, read by the mixer after each tick.
pub const SFX_MARK: u32 = 1;
pub const SFX_MARK_ARMOR: u32 = 1 << 1;
pub const SFX_ELIM: u32 = 1 << 2;
pub const SFX_PLATE_BREAK: u32 = 1 << 3;
pub const SFX_DISTANT: u32 = 1 << 4;
pub const SFX_VOLLEY: u32 = 1 << 5;
pub const SFX_ZONE: u32 = 1 << 6;
pub const SFX_LEAP: u32 = 1 << 7;
pub const SFX_CANOPY: u32 = 1 << 8;
pub const SFX_TAKE_GUN: u32 = 1 << 9;
pub const SFX_TAKE_AMMO: u32 = 1 << 10;
pub const SFX_TAKE_ARMOR: u32 = 1 << 11;
pub const SFX_TAKE_HEAL: u32 = 1 << 12;
pub const SFX_HEAL: u32 = 1 << 13;
pub const SFX_STRUCK: u32 = 1 << 14;
pub const SFX_STRUCK_ARMOR: u32 = 1 << 15;

pub const PHASE_FLIGHT: u8 = 1;
pub const PHASE_LIVE: u8 = 2;
pub const PHASE_OVER: u8 = 3;

pub const DROP_NONE: u8 = 0;
pub const DROP_RIDE: u8 = 1;
pub const DROP_FALL: u8 = 2;
pub const DROP_GLIDE: u8 = 3;

pub const ITEM_WEAPON: u8 = 1;
pub const ITEM_AMMO: u8 = 2;
pub const ITEM_ARMOR: u8 = 3;
pub const ITEM_KIT: u8 = 4;
pub const ITEM_CELL: u8 = 5;

/// The feed names the player and the ring with these.
pub const BY_PLAYER: u8 = 254;
pub const BY_RING: u8 = 253;

const CENTER: [f32; 2] = [0., 360.];
const START_RADIUS: f32 = 720.;
const CARRIER_SPEED: f32 = 38.;
const CARRIER_HEIGHT: f32 = 265.;
const PROMOTE: f32 = 95.;
const DEMOTE: f32 = 125.;
pub const RIVAL_HEALTH: u32 = 100;

/// Hold ticks, closing ticks, final radius and damage per second outside.
pub const PHASES: [(u32, u32, f32, u32); 7] = [
    (75 * 60, 60 * 60, 400., 2),
    (50 * 60, 45 * 60, 230., 3),
    (40 * 60, 35 * 60, 130., 5),
    (30 * 60, 30 * 60, 70., 8),
    (25 * 60, 25 * 60, 32., 12),
    (20 * 60, 20 * 60, 10., 18),
    (10 * 60, 25 * 60, 0., 25),
];

/// The playable arsenal in the royale. Fang is the blade every player keeps.
pub const GUNS: [u8; 10] = [0, 7, 4, 1, 5, 2, 3, 8, 9, 10];
/// Guns found only in the royale. Each one is carried in the slot of the arsenal
/// frame it is built on, so a player holds one of the pair at a time, but it has
/// its own handling, damage and name.
pub const EXTRA_NAMES: [&str; 3] = ["MARROW", "STAMPEDE", "BRACKEN"];
/// The arsenal slot whose frame each extra gun shares.
pub const EXTRA_BODY: [u8; 3] = [3, 4, 1];
/// What each extra gun is, for the pickup prompt.
pub const EXTRA_KINDS: [&str; 3] = ["BOLT RIFLE", "LIGHT MACHINE GUN", "BATTLE RIFLE"];
/// Magazine, ticks between shots, reload ticks, base damage and targets pierced.
pub const EXTRA_HANDLING: [(u32, u32, u32, u32, u32); 3] = [
    (5, 72, 150, 150, 2),
    (45, 5, 190, 17, 1),
    (20, 10, 110, 34, 1),
];

/// The arsenal slot a royale gun is carried in.
pub fn body(gun: u8) -> usize {
    match gun {
        8..=10 => EXTRA_BODY[gun as usize - 8] as usize,
        _ => gun.min(7) as usize,
    }
}
/// The name shown for a royale gun.
pub fn gun_name(gun: u8) -> &'static str {
    match gun {
        8..=10 => EXTRA_NAMES[gun as usize - 8],
        _ => crate::arsenal::NAMES[gun.min(7) as usize],
    }
}
pub const RARITY_NAMES: [&str; 6] = ["", "COMMON", "UNCOMMON", "RARE", "EPIC", "PRIZED"];
pub const RARITY_COLORS: [u32; 6] = [0xFFFFFF, 0xB8C0C6, 0x6FD48C, 0x4AA8FF, 0xB57BFF, 0xFFB43C];
/// Armour points by level.
pub const ARMOR: [u32; 4] = [0, 50, 75, 100];

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Rival {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub hp: u32,
    pub armor: u32,
    pub armor_level: u8,
    pub kind: u8,
    pub gun: u8,
    pub rarity: u8,
    pub kills: u32,
    pub alive: bool,
    pub landed: bool,
    /// Horde body index plus one. Zero while simulated in the roster.
    pub slot: u8,
    pub goal: [f32; 2],
    pub drop_at: [f32; 2],
    pub skill: u8,
    pub busy: u32,
    pub looted: u8,
    pub seed: u32,
    /// The rival this crew is trading fire with, plus one.
    pub foe: u8,
    /// Kits and cells carried, used between fights.
    pub heals: u8,
    /// Ticks left running from the player to patch up.
    pub fleeing: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Loot {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub kind: u8,
    pub value: u8,
    pub rarity: u8,
    pub taken: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Line {
    pub killer: u8,
    pub victim: u8,
    pub gun: u8,
    pub age: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Data)]
pub struct Ring {
    /// Zero before the first circle is announced, then 1..=7.
    pub phase: u8,
    pub clock: u32,
    pub from: [f32; 3],
    pub to: [f32; 3],
}

impl Ring {
    pub fn closing(&self) -> bool {
        self.phase > 0 && self.clock >= PHASES[self.phase as usize - 1].0
    }
    /// The circle now: centre and radius.
    pub fn now(&self) -> [f32; 3] {
        if self.phase == 0 {
            return self.from;
        }
        let (hold, shrink, ..) = PHASES[self.phase as usize - 1];
        let t = if self.clock <= hold {
            0.
        } else {
            ((self.clock - hold) as f32 / shrink as f32).min(1.)
        };
        let mix = |a: f32, b: f32| a + (b - a) * t;
        [
            mix(self.from[0], self.to[0]),
            mix(self.from[1], self.to[1]),
            mix(self.from[2], self.to[2]),
        ]
    }
    /// Seconds until the circle starts or finishes closing.
    pub fn countdown(&self) -> u32 {
        if self.phase == 0 {
            return 0;
        }
        let (hold, shrink, ..) = PHASES[self.phase as usize - 1];
        let end = if self.clock < hold {
            hold
        } else {
            hold + shrink
        };
        end.saturating_sub(self.clock).div_ceil(60)
    }
    pub fn damage(&self) -> u32 {
        if self.phase == 0 {
            0
        } else {
            PHASES[self.phase as usize - 1].3
        }
    }
    pub fn outside(&self, x: f32, y: f32) -> bool {
        let [cx, cy, r] = self.now();
        let (dx, dy) = (x - cx, y - cy);
        dx * dx + dy * dy > r * r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Data)]
pub struct Royale {
    pub on: bool,
    pub phase: u8,
    pub clock: u32,
    /// Ticks since boarding. The carrier keeps flying after the player jumps.
    pub flight: u32,
    pub ring: Ring,
    pub rivals: [Rival; RIVALS],
    pub loot: [Loot; LOOT],
    /// Cache centres on the basin; the first `RICH_CACHES` are rich.
    pub caches: [[f32; 2]; CACHES],
    pub feed: [Line; FEED],
    /// The carrier's start and end over the basin.
    pub path: [f32; 4],
    pub drop: u8,
    pub armor: u32,
    pub armor_level: u8,
    pub reserve: u32,
    pub kits: u32,
    pub cells: u32,
    /// Ticks left on a heal in use, and which one.
    pub healing: u32,
    pub heal_kind: u8,
    pub rarity: [u8; 8],
    /// One bit per arsenal slot that holds the royale's extra gun on that frame.
    pub alt: u8,
    /// The loot index under the reticle, plus one.
    pub focus: u16,
    pub placement: u8,
    pub victory: bool,
    pub damage_dealt: u32,
    pub last_hit_by: u8,
    pub ring_hurt: u32,
    pub banner: u32,
    pub seed: u32,
    /// Royale sound cues raised this tick, one bit per `SFX_*`.
    pub sfx: u32,
    /// Loudness of this tick's far gunfire, 0 to 255.
    pub far: u8,
    /// Ticks until far gunfire may be heard again.
    pub far_quiet: u8,
}

impl Default for Royale {
    fn default() -> Self {
        Self {
            on: false,
            phase: 0,
            clock: 0,
            flight: 0,
            ring: Ring::default(),
            rivals: [Rival::default(); RIVALS],
            loot: [Loot::default(); LOOT],
            caches: [[0.; 2]; CACHES],
            feed: [Line {
                age: 9999,
                ..Line::default()
            }; FEED],
            path: [0.; 4],
            drop: DROP_NONE,
            armor: 0,
            armor_level: 0,
            reserve: 0,
            kits: 0,
            cells: 0,
            healing: 0,
            heal_kind: 0,
            rarity: [0; 8],
            alt: 0,
            focus: 0,
            placement: 0,
            victory: false,
            damage_dealt: 0,
            last_hit_by: BY_RING,
            ring_hurt: 0,
            banner: 0,
            seed: 0,
            sfx: 0,
            far: 0,
            far_quiet: 0,
        }
    }
}

/// A small, fast, deterministic hash for every random choice in a match.
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}
fn unit(seed: u32) -> f32 {
    (hash(seed) >> 8) as f32 / 16_777_216.
}

/// What a rival's weapon does in the horde's attack model.
pub(crate) fn rival_attack(gun: u8, rarity: u8) -> Attack {
    // Speed, reach, windup, recovery, radius, damage.
    let (speed, reach, windup, recovery, radius, damage) = match gun {
        0 => (5.4, 24., 30, 34, 1.25, 9),   // machine pistol
        7 => (5.6, 10., 26, 58, 1.8, 26),   // scattergun
        4 => (5.2, 34., 32, 44, 1.2, 12),   // burst carbine
        1 => (5.0, 40., 34, 46, 1.25, 13),  // arc rifle
        5 => (5.0, 14., 30, 62, 1.9, 18),   // flame projector
        2 => (4.8, 38., 44, 90, 2.4, 30),   // launcher
        3 => (4.6, 70., 52, 110, 1.0, 38),  // lance
        8 => (4.6, 90., 70, 140, 0.9, 55),  // bolt rifle
        9 => (4.9, 36., 28, 22, 1.4, 8),    // light machine gun
        10 => (5.0, 48., 32, 38, 1.15, 14), // battle rifle
        _ => (5.6, 3.2, 26, 50, 1.6, 14),   // blade
    };
    let scale = 90 + 10 * u32::from(rarity.max(1));
    Attack {
        speed,
        reach,
        windup,
        recovery,
        radius,
        damage: damage * scale / 100,
    }
}

/// Damage a rival deals per second in a remote exchange.
fn remote_dps(gun: u8, rarity: u8, skill: u8) -> f32 {
    let base = match gun {
        0 => 15.,
        7 => 20.,
        4 => 17.,
        1 => 18.,
        5 => 16.,
        2 => 19.,
        3 => 16.,
        8 => 15.,
        9 => 21.,
        10 => 18.,
        _ => 8.,
    };
    base * (0.9 + 0.1 * f32::from(rarity.max(1))) * (0.55 + 0.15 * f32::from(skill))
}

fn reach(gun: u8) -> f32 {
    rival_attack(gun, 1).reach
}

fn inside_map(x: f32, y: f32, margin: f32) -> bool {
    x.abs() < 500. - margin && (y - 360.).abs() < 500. - margin && !world::reserved(x, y, margin)
}

/// The highest surface under a point that a falling body can stand on.
pub fn landing(x: f32, y: f32, z: f32) -> f32 {
    let mut top = world::floor(x, y);
    for b in world::nearby(x, y, 0.) {
        if (x - b.x).abs() <= b.hx && (y - b.y).abs() <= b.hy && b.top <= z + 0.5 {
            top = top.max(b.top);
        }
    }
    if let Some(span) = world::span_support(x, y, z + 0.5) {
        top = top.max(span);
    }
    top
}

/// Is this a good spot for an item: dry, open, reachable, near cover.
fn loot_spot(x: f32, y: f32) -> Option<f32> {
    if !inside_map(x, y, 6.) || world::water(x, y).is_some() {
        return None;
    }
    if world::overlaps_stall(x, y, 0.6) || world::shells::wall_at(x, y, 0.6) {
        return None;
    }
    let ground = world::floor(x, y);
    // Inside a block's footprint: use its roof if it is low enough to reach.
    for b in world::nearby(x, y, 0.) {
        if (x - b.x).abs() <= b.hx && (y - b.y).abs() <= b.hy {
            return (b.top - ground < 9.).then_some(b.top);
        }
    }
    let near = world::nearby(x, y, 9.).count();
    (near > 0).then_some(ground)
}

impl Royale {
    pub fn new(seed: u32) -> Self {
        let mut r = Self {
            on: true,
            phase: PHASE_FLIGHT,
            seed,
            drop: DROP_RIDE,
            ..Self::default()
        };
        r.ring.from = [CENTER[0], CENTER[1], START_RADIUS];
        r.ring.to = r.ring.from;
        // The carrier crosses on a random chord through the middle third.
        let angle = unit(seed ^ 0xa11) * std::f32::consts::TAU;
        let (s, c) = sin_cos(angle);
        let off = (unit(seed ^ 0xb22) - 0.5) * 260.;
        let mid = [CENTER[0] + c * off, CENTER[1] - s * off];
        // Trim the chord to the basin so the ride starts over land.
        let inside = |t: f32| inside_map(mid[0] + s * t, mid[1] + c * t, 20.);
        let mut a = 0.;
        while a > -900. && inside(a - 5.) {
            a -= 5.;
        }
        let mut b = 0.;
        while b < 900. && inside(b + 5.) {
            b += 5.;
        }
        r.path = [
            mid[0] + s * a,
            mid[1] + c * a,
            mid[0] + s * b,
            mid[1] + c * b,
        ];
        r.scatter_loot();
        for i in 0..RIVALS {
            let h = hash(seed.wrapping_add(0x51 * i as u32 + 7));
            let kind = [2u8, 3, 2, 3, 8][(h % 5) as usize];
            // Most crews jump near the flight path, a few go far.
            let along = 0.08 + unit(h ^ 1) * 0.84;
            let side = (unit(h ^ 2) - 0.5) * if h % 4 == 0 { 520. } else { 220. };
            let [sx, sy, ex, ey] = r.path;
            let len = r.path_length();
            let (dx, dy) = ((ex - sx) / len, (ey - sy) / len);
            let mut x = sx + (ex - sx) * along + dy * side;
            let mut y = sy + (ey - sy) * along - dx * side;
            x = x.clamp(-470., 470.);
            y = y.clamp(-110., 830.);
            // Most crews head for the closest cache to their spot; rich ones
            // pull from further away.
            if h % 10 < 7 {
                let mut best = f32::MAX;
                let mut aim = None;
                for (c, at) in r.caches.iter().enumerate() {
                    let pull = if c < RICH_CACHES { 0.6 } else { 1. };
                    let d = sqrt((at[0] - x) * (at[0] - x) + (at[1] - y) * (at[1] - y)) * pull;
                    if d < best && d < 180. {
                        best = d;
                        aim = Some(*at);
                    }
                }
                if let Some([cx, cy]) = aim {
                    x = cx + (unit(h ^ 5) - 0.5) * 50.;
                    y = cy + (unit(h ^ 6) - 0.5) * 50.;
                }
            }
            if world::reserved(x, y, 6.) {
                x += 140.;
            }
            r.rivals[i] = Rival {
                x,
                y,
                z: CARRIER_HEIGHT,
                hp: RIVAL_HEALTH,
                kind,
                gun: 6,
                rarity: 1,
                alive: true,
                goal: [x, y],
                drop_at: [x, y],
                skill: (h >> 8) as u8 % 3 + 1,
                seed: h,
                ..Rival::default()
            };
        }
        r
    }

    fn scatter_loot(&mut self) {
        // Caches sit where buildings crowd together. Score candidates by the
        // blocks around them and keep the best, well apart.
        let mut picks: [([f32; 2], usize); CACHES] = [([0.; 2], 0); CACHES];
        let mut count = 0;
        let mut candidates = [([0f32; 2], 0usize); 160];
        let mut found = 0;
        let mut attempt = 0u32;
        while found < candidates.len() && attempt < 4000 {
            attempt += 1;
            let h = hash(self.seed ^ 0xCA_C4E5 ^ attempt.wrapping_mul(0x85eb_ca6b));
            let x = -470. + unit(h) * 940.;
            let y = -110. + unit(h ^ 0x33) * 940.;
            if loot_spot(x, y).is_none() {
                continue;
            }
            candidates[found] = ([x, y], world::nearby(x, y, 30.).count());
            found += 1;
        }
        let candidates = &mut candidates[..found];
        candidates.sort_by(|a, b| b.1.cmp(&a.1));
        for &(at, score) in candidates.iter() {
            if count == CACHES {
                break;
            }
            let apart = picks[..count].iter().all(|(p, _)| {
                let (dx, dy) = (p[0] - at[0], p[1] - at[1]);
                dx * dx + dy * dy > 120. * 120.
            });
            if apart {
                picks[count] = (at, score);
                count += 1;
            }
        }
        let mut n = 0;
        for (c, &(centre, _)) in picks[..count].iter().enumerate() {
            self.caches[c] = centre;
            let rich = c < RICH_CACHES;
            let (want, spread) = if rich { (22, 40.) } else { (13, 32.) };
            let mut placed = 0;
            let mut attempt = 0u32;
            while placed < want && attempt < 400 && n < LOOT - 120 {
                attempt += 1;
                let h = hash(
                    self.seed
                        ^ (c as u32 + 1).wrapping_mul(0x9e37_79b9)
                        ^ attempt.wrapping_mul(0x27d4_eb2d),
                );
                let x = centre[0] + (unit(h) * 2. - 1.) * spread;
                let y = centre[1] + (unit(h ^ 0x77) * 2. - 1.) * spread;
                let Some(z) = loot_spot(x, y) else { continue };
                if self.loot[..n]
                    .iter()
                    .any(|l| (l.x - x).abs() < 4.5 && (l.y - y).abs() < 4.5)
                {
                    continue;
                }
                // The first two finds in every cache are guns, so nobody who
                // lands on one is left with only the blade.
                let mut item = roll_item(x, y, z, h);
                if placed < 2 {
                    item = roll_item(x, y, z, h - h % 100);
                }
                if rich && item.kind == ITEM_WEAPON {
                    item.rarity = (item.rarity + 1).min(5);
                }
                self.loot[n] = item;
                n += 1;
                placed += 1;
            }
        }
        // Then a thin scatter over the rest of the basin.
        let mut attempt = 0u32;
        while n < LOOT - 120 && attempt < 20000 {
            attempt += 1;
            let h = hash(self.seed ^ attempt.wrapping_mul(0x9e37_79b9));
            let x = -490. + unit(h) * 980.;
            let y = -130. + unit(h ^ 0x55) * 980.;
            let Some(z) = loot_spot(x, y) else { continue };
            // Keep items apart so each spot reads as its own find.
            if self.loot[..n]
                .iter()
                .any(|l| (l.x - x).abs() < 7. && (l.y - y).abs() < 7.)
            {
                continue;
            }
            self.loot[n] = roll_item(x, y, z, h);
            n += 1;
        }
        // Every shelter holds one find against a wall, a gun in every other
        // room. They take the first of the slots kept back for drops, so the
        // rest of the spread stays as it was.
        for (k, shell) in world::shells::shells().iter().enumerate() {
            {
                let h = hash(self.seed ^ 0x5E17_E45 ^ (k as u32 * 2).wrapping_mul(0x9e37_79b9));
                let (rx, ry) = (
                    shell.hx - world::shells::THICK - 0.9,
                    shell.hy - world::shells::THICK - 0.9,
                );
                let side = if k % 2 == 0 { -1. } else { 1. };
                let (x, y) = if shell.hx >= shell.hy {
                    (
                        shell.x + side * rx * (0.3 + 0.7 * unit(h)),
                        shell.y + (unit(h ^ 0x77) * 2. - 1.) * ry,
                    )
                } else {
                    (
                        shell.x + (unit(h ^ 0x77) * 2. - 1.) * rx,
                        shell.y + side * ry * (0.3 + 0.7 * unit(h)),
                    )
                };
                if !inside_map(x, y, 6.) || world::water(x, y).is_some() {
                    continue;
                }
                let z = world::floor(x, y);
                self.loot[n] = if k % 2 == 0 {
                    roll_item(x, y, z, h - h % 100)
                } else {
                    roll_item(x, y, z, h)
                };
                n += 1;
            }
        }
        for l in &mut self.loot[n..] {
            l.taken = true;
        }
    }

    fn free_loot(&mut self) -> Option<usize> {
        // Reuse the oldest emptied slot.
        self.loot.iter().position(|l| l.taken)
    }

    pub fn place_item(&mut self, x: f32, y: f32, z: f32, kind: u8, value: u8, rarity: u8) {
        if let Some(i) = self.free_loot() {
            self.loot[i] = Loot {
                x,
                y,
                z,
                kind,
                value,
                rarity,
                taken: false,
            };
        }
    }

    pub fn path_length(&self) -> f32 {
        let [sx, sy, ex, ey] = self.path;
        sqrt((ex - sx) * (ex - sx) + (ey - sy) * (ey - sy)).max(1.)
    }
    /// How far along its line the carrier is, 0 to 1.
    pub fn progress(&self) -> f32 {
        (self.flight as f32 * CARRIER_SPEED / 60. / self.path_length()).min(1.)
    }
    /// Where along the line a point lies, 0 to 1.
    fn along(&self, [x, y]: [f32; 2]) -> f32 {
        let [sx, sy, ex, ey] = self.path;
        let len = self.path_length();
        ((x - sx) * (ex - sx) + (y - sy) * (ey - sy)) / (len * len)
    }
    pub fn alive(&self) -> u32 {
        self.rivals.iter().filter(|r| r.alive).count() as u32
    }

    fn push_feed(&mut self, killer: u8, victim: u8, gun: u8) {
        self.feed.rotate_right(1);
        self.feed[0] = Line {
            killer,
            victim,
            gun,
            age: 0,
        };
    }

    fn next_ring(&mut self) {
        let now = self.ring.now();
        self.ring.phase += 1;
        self.ring.clock = 0;
        self.ring.from = now;
        let (_, _, radius, _) = PHASES[self.ring.phase as usize - 1];
        let slack = (now[2] - radius).max(0.);
        let mut best = [now[0], now[1]];
        for attempt in 0..24u32 {
            let h = hash(self.seed ^ (u32::from(self.ring.phase) << 12) ^ attempt);
            let (s, c) = sin_cos(unit(h) * std::f32::consts::TAU);
            let d = sqrt(unit(h ^ 9)) * slack;
            let (x, y) = (now[0] + s * d, now[1] + c * d);
            let edge = radius.min(120.);
            if x.abs() < 500. - edge * 0.6
                && (y - 360.).abs() < 500. - edge * 0.6
                && !world::reserved(x, y, radius.min(40.))
                && world::water(x, y).is_none()
            {
                best = [x, y];
                break;
            }
        }
        self.ring.to = [best[0], best[1], radius];
    }

    fn tick_ring(&mut self) {
        if self.phase != PHASE_LIVE {
            return;
        }
        if self.ring.phase == 0 {
            // The first circle is called shortly after the drop.
            if self.clock >= 20 * 60 {
                self.next_ring();
            }
            return;
        }
        self.ring.clock += 1;
        let (hold, shrink, ..) = PHASES[self.ring.phase as usize - 1];
        if self.ring.clock >= hold + shrink && (self.ring.phase as usize) < PHASES.len() {
            self.next_ring();
            self.banner = 240;
        } else if self.ring.clock == hold {
            self.banner = 240;
            self.sfx |= SFX_ZONE;
        }
    }
}

fn roll_item(x: f32, y: f32, z: f32, h: u32) -> Loot {
    let roll = h % 100;
    let rarity = match (h >> 8) % 100 {
        0..=44 => 1,
        45..=71 => 2,
        72..=88 => 3,
        89..=97 => 4,
        _ => 5,
    };
    let (kind, value, rarity) = match roll {
        0..=33 => (ITEM_WEAPON, GUNS[(h >> 16) as usize % GUNS.len()], rarity),
        34..=55 => (ITEM_AMMO, 40 + ((h >> 16) % 3) as u8 * 20, 1),
        56..=71 => (
            ITEM_ARMOR,
            1 + u8::from(rarity >= 3) + u8::from(rarity >= 5),
            rarity.min(5),
        ),
        72..=82 => (ITEM_KIT, 1, 3),
        _ => (ITEM_CELL, 2, 2),
    };
    Loot {
        x,
        y,
        z,
        kind,
        value,
        rarity,
        taken: false,
    }
}

impl State {
    /// A fresh match: thirty crews, one carrier, one closing ring.
    pub fn royale(seed: u32) -> Self {
        let mut s = Self::run(seed, 0);
        s.royale = Royale::new(seed);
        s.wait = 0;
        s.credits = 0;
        s.inventory = 1 << crate::arsenal::FANG;
        s.tier = [0; 8];
        s.tier[crate::arsenal::FANG] = 1;
        s.royale.rarity[crate::arsenal::FANG] = 1;
        s.equip(crate::arsenal::FANG);
        s.notice = 0;
        let [x, y, ..] = s.royale.path;
        s.place_at(x, y, CARRIER_HEIGHT);
        let [sx, sy, ex, ey] = s.royale.path;
        s.yaw = atan2(ex - sx, ey - sy);
        s
    }

    /// The royale gun in an arsenal slot: the slot's own, or its extra.
    pub fn held_gun(&self, slot: usize) -> u8 {
        if self.royale.alt & (1 << slot) != 0 {
            if let Some(k) = EXTRA_BODY.iter().position(|&b| b as usize == slot) {
                return 8 + k as u8;
            }
        }
        slot as u8
    }

    pub fn carrier(&self) -> [f32; 3] {
        let [sx, sy, ex, ey] = self.royale.path;
        let t = self.royale.progress();
        [sx + (ex - sx) * t, sy + (ey - sy) * t, CARRIER_HEIGHT]
    }

    /// The royale's part of a tick. Returns true while the body is not on
    /// foot, so the regular movement step is skipped.
    pub(crate) fn royale_tick(&mut self, input: &Input) {
        let c = input.player(Player(0));
        let r = &mut self.royale;
        r.clock = r.clock.wrapping_add(1);
        r.flight = r.flight.saturating_add(1);
        r.banner = r.banner.saturating_sub(1);
        r.far_quiet = r.far_quiet.saturating_sub(1);
        for line in &mut r.feed {
            line.age = line.age.saturating_add(1);
        }
        if self.royale.phase == PHASE_OVER {
            return;
        }
        self.royale.tick_ring();
        self.drop_rivals();
        self.roster();
        self.promote();
        self.ring_damage();
        self.healing(c.pressed("gloves"));
        self.pick_up(c.pressed("inspect"));
        self.critters();
        if self.royale.alive() == 0 && self.health > 0 && self.royale.phase == PHASE_LIVE {
            self.royale.phase = PHASE_OVER;
            self.royale.victory = true;
            self.royale.placement = 1;
        }
    }

    /// Mark the player's own hits on rivals as they land: armour or flesh.
    pub(crate) fn royale_marks(&mut self, before: &[u32; RIVAL_SLOTS]) {
        for (k, &was) in before.iter().enumerate() {
            let now = self.horde.bots[k].hp;
            if now >= was {
                continue;
            }
            let armored = self
                .royale
                .rivals
                .iter()
                .any(|r| r.alive && r.slot as usize == k + 1 && r.armor > 0);
            self.royale.sfx |= if armored { SFX_MARK_ARMOR } else { SFX_MARK };
        }
        if self.royale.sfx & (SFX_MARK | SFX_MARK_ARMOR) == 0 {
            // Wildlife and anything else answers with the plain tick.
            self.royale.sfx |= SFX_MARK;
        }
    }

    /// Ride the carrier, fall, then glide. Returns true while airborne in the drop.
    pub(crate) fn drop_step(&mut self, input: &Input) -> bool {
        let c = input.player(Player(0));
        match self.royale.drop {
            DROP_RIDE => {
                let at = self.carrier();
                let [_, _, ex, ey] = self.royale.path;
                let done = (at[0] - ex).abs() < 1. && (at[1] - ey).abs() < 1.;
                self.body.x = at[0];
                self.body.y = at[1] - 0.;
                self.body.z = at[2];
                self.body.vx = 0.;
                self.body.vy = 0.;
                self.body.vz = 0.;
                if (self.royale.clock > 90 && c.pressed("jump")) || done {
                    self.royale.drop = DROP_FALL;
                    self.royale.phase = PHASE_LIVE;
                    self.royale.clock = 0;
                    self.royale.sfx |= SFX_LEAP;
                }
                true
            }
            DROP_FALL | DROP_GLIDE => {
                let [side, forward] = c.axis("move");
                let (sy, cy) = sin_cos(self.yaw);
                let gliding = self.royale.drop == DROP_GLIDE;
                let top = if gliding { 13. } else { 22. };
                let want = [
                    (sy * forward + cy * side) * top,
                    (cy * forward - sy * side) * top,
                ];
                let ease = if gliding { 0.05 } else { 0.035 };
                self.body.vx += (want[0] - self.body.vx) * ease;
                self.body.vy += (want[1] - self.body.vy) * ease;
                let dive = (-self.pitch).clamp(0., 1.2) / 1.2;
                let sink = if gliding {
                    6.5
                } else {
                    24. + 26. * dive * forward.max(0.)
                };
                self.body.vz += (-sink - self.body.vz) * 0.06;
                let x = (self.body.x + self.body.vx / 60.).clamp(-495., 495.);
                let y = (self.body.y + self.body.vy / 60.).clamp(-135., 855.);
                let (x, y) = if world::reserved(x, y, 1.) {
                    (self.body.x, self.body.y)
                } else {
                    (x, y)
                };
                let z = self.body.z + self.body.vz / 60.;
                let ground = landing(x, y, self.body.z);
                if !gliding && z - ground < 55. {
                    self.royale.drop = DROP_GLIDE;
                    self.royale.sfx |= SFX_CANOPY;
                }
                if z <= ground + 0.05 {
                    let (yaw, pitch) = (self.yaw, self.pitch);
                    self.place_at(x, y, ground);
                    self.yaw = yaw;
                    self.pitch = pitch.clamp(-0.6, 0.6);
                    self.royale.drop = DROP_NONE;
                    self.events |= 4;
                    return false;
                }
                self.body.x = x;
                self.body.y = y;
                self.body.z = z;
                self.body.grounded = false;
                true
            }
            _ => false,
        }
    }

    fn drop_rivals(&mut self) {
        let carrier = self.carrier();
        let progress = self.royale.progress();
        for i in 0..RIVALS {
            let r = self.royale.rivals[i];
            if !r.alive || r.landed {
                continue;
            }
            // A rival leaves the carrier as it passes their spot.
            let leave = self.royale.along(r.drop_at).clamp(0., 1.) - 0.02;
            let mut r = r;
            if r.z >= CARRIER_HEIGHT && progress < leave && progress < 1. {
                r.x = carrier[0];
                r.y = carrier[1];
                r.z = CARRIER_HEIGHT;
                self.royale.rivals[i] = r;
                continue;
            }
            // Fall at the player's dive rate, steering to arrive on the spot.
            let ground = landing(r.drop_at[0], r.drop_at[1], r.z + 1.);
            let left = ((r.z - ground) / 30.).max(0.25);
            let (dx, dy) = (r.drop_at[0] - r.x, r.drop_at[1] - r.y);
            let d = sqrt(dx * dx + dy * dy);
            let speed = (d / left).clamp(6., 40.) / 60.;
            if d > speed {
                r.x += dx / d * speed;
                r.y += dy / d * speed;
            }
            r.z -= 30. / 60.;
            let ground = landing(r.x, r.y, r.z + 1.);
            if r.z <= ground {
                r.z = ground;
                r.landed = true;
                r.goal = [r.x, r.y];
            }
            self.royale.rivals[i] = r;
        }
    }

    /// The 4 Hz roster: rivals loot, rotate and fight wherever they are.
    fn roster(&mut self) {
        if self.royale.phase != PHASE_LIVE {
            return;
        }
        let clock = self.royale.clock;
        let player = [self.body.x, self.body.y];
        let next = self.royale.ring.to;
        let late = self.royale.ring.phase >= 5;
        let early = self.royale.ring.phase < 2;
        for i in 0..RIVALS {
            if (clock + i as u32) % 15 != 0 {
                continue;
            }
            let r = self.royale.rivals[i];
            if !r.alive || !r.landed {
                continue;
            }
            let mut r = r;
            r.busy = r.busy.saturating_sub(15);
            // Pick a goal: nearby loot first, then safety, then the hunt.
            let safe = {
                let (dx, dy) = (r.x - next[0], r.y - next[1]);
                dx * dx + dy * dy < (next[2] * 0.8) * (next[2] * 0.8)
            };
            let want_loot =
                r.looted < 3 + r.skill * 2 && !self.royale.ring.closing() || r.looted < 2;
            let mut goal = None;
            if want_loot {
                let mut best = 70. * 70.;
                for (j, l) in self.royale.loot.iter().enumerate() {
                    if l.taken {
                        continue;
                    }
                    let (dx, dy) = (l.x - r.x, l.y - r.y);
                    let d = dx * dx + dy * dy;
                    if d < best {
                        best = d;
                        goal = Some(j);
                    }
                }
            }
            if let Some(j) = goal {
                let l = self.royale.loot[j];
                r.goal = [l.x, l.y];
                let (dx, dy) = (l.x - r.x, l.y - r.y);
                if dx * dx + dy * dy < 2.5 * 2.5 && r.busy == 0 {
                    self.royale.loot[j].taken = true;
                    equip_rival(&mut r, l);
                    r.busy = 60;
                }
            } else if !safe || self.royale.ring.phase == 0 {
                let h = hash(r.seed ^ u32::from(self.royale.ring.phase) * 77);
                let (s, c) = sin_cos(unit(h) * std::f32::consts::TAU);
                let d = sqrt(unit(h ^ 3)) * next[2] * 0.55;
                r.goal = [next[0] + s * d, next[1] + c * d];
            } else if late || r.skill == 3 && !early {
                // Push the nearest opponent.
                let mut best = f32::MAX;
                let mut at = r.goal;
                for (j, o) in self.royale.rivals.iter().enumerate() {
                    if j == i || !o.alive || !o.landed {
                        continue;
                    }
                    let d = (o.x - r.x) * (o.x - r.x) + (o.y - r.y) * (o.y - r.y);
                    if d < best {
                        best = d;
                        at = [o.x, o.y];
                    }
                }
                let d =
                    (player[0] - r.x) * (player[0] - r.x) + (player[1] - r.y) * (player[1] - r.y);
                if d < best && self.health > 0 {
                    at = player;
                }
                r.goal = at;
            }
            // Bodies in the horde move themselves.
            if r.slot == 0 {
                let speed: f32 = if r.busy > 0 { 0. } else { 5.2 * 0.25 };
                let (dx, dy) = (r.goal[0] - r.x, r.goal[1] - r.y);
                let d = sqrt(dx * dx + dy * dy);
                if d > 0.5 {
                    let step = speed.min(d);
                    let (x, y) = (r.x + dx / d * step, r.y + dy / d * step);
                    if inside_map(x, y, 2.) {
                        r.x = x;
                        r.y = y;
                        r.z = landing(x, y, r.z + 2.);
                    }
                }
            }
            self.royale.rivals[i] = r;
            self.exchange(i);
        }
    }

    /// One rival trades fire with one opponent. Fights start by sighting
    /// (a roll each update), last until someone dies or breaks range, and
    /// a crew with only a blade never starts one at range.
    fn exchange(&mut self, i: usize) {
        let r = self.royale.rivals[i];
        let range = if r.gun == 6 {
            4.
        } else {
            reach(r.gun).max(18.) * 1.2
        };
        let current = r.foe.checked_sub(1).map(usize::from).filter(|&j| {
            let o = self.royale.rivals[j];
            let d = (o.x - r.x) * (o.x - r.x) + (o.y - r.y) * (o.y - r.y);
            o.alive && o.landed && d < (range * 1.3) * (range * 1.3)
        });
        let h = hash(r.seed ^ self.royale.clock.wrapping_mul(31));
        let target = current.or_else(|| {
            // Notice someone: likelier close up and for the sharper crews.
            let mut best = range * range;
            let mut found = None;
            for (j, o) in self.royale.rivals.iter().enumerate() {
                if j == i || !o.alive || !o.landed {
                    continue;
                }
                let d = (o.x - r.x) * (o.x - r.x) + (o.y - r.y) * (o.y - r.y);
                if d < best {
                    best = d;
                    found = Some(j);
                }
            }
            // Rolled four times a second: a few percent a second at range,
            // much likelier face to face.
            let notice = 2 + 2 * u32::from(r.skill) + if best < 15. * 15. { 10 } else { 0 };
            found.filter(|_| h % 1000 < notice)
        });
        let Some(j) = target else {
            let me = &mut self.royale.rivals[i];
            me.foe = 0;
            // Out of a fight, a crew patches up with what it carries.
            if me.busy == 0 && me.hp < 60 && me.heals > 0 && me.slot == 0 {
                me.heals -= 1;
                me.hp = (me.hp + 40).min(RIVAL_HEALTH);
                me.busy = 60;
            }
            return;
        };
        // A losing crew may break off and run toward the next circle.
        {
            let (mine, theirs) = (self.royale.rivals[i], self.royale.rivals[j]);
            if mine.hp + mine.armor < 35 && theirs.hp + theirs.armor > 60 && (h >> 16) % 100 < 6 {
                let next = self.royale.ring.to;
                let me = &mut self.royale.rivals[i];
                me.foe = 0;
                me.goal = [next[0], next[1]];
                self.royale.rivals[j].foe = 0;
                return;
            }
        }
        self.royale.rivals[i].foe = j as u8 + 1;
        if self.royale.rivals[j].foe == 0 {
            self.royale.rivals[j].foe = i as u8 + 1;
        }
        self.far_fire(i, h);
        // Accuracy at range: about half the shots land.
        if (h >> 8) % 100 >= 45 {
            return;
        }
        let dps = remote_dps(r.gun, r.rarity, r.skill);
        let amount = (dps * 0.25 * 0.5) as u32;
        self.hurt_rival(j, amount.max(1), i as u8, r.gun);
    }

    /// A fight away from the player is heard as far gunfire: a single burst,
    /// or a longer exchange, quieter with distance and never back to back.
    fn far_fire(&mut self, i: usize, h: u32) {
        let r = self.royale.rivals[i];
        if r.slot > 0 || r.gun == 6 || self.royale.far_quiet > 0 || self.royale.drop == DROP_RIDE {
            return;
        }
        let d = self.distance([r.x, r.y]);
        if !(60. ..600.).contains(&d) || (h >> 4) % 100 >= 55 {
            return;
        }
        let near = 1. - (d - 60.) / 540.;
        self.royale.far = (40. + 215. * near * near) as u8;
        self.royale.sfx |= if (h >> 12) % 3 == 0 {
            SFX_VOLLEY
        } else {
            SFX_DISTANT
        };
        self.royale.far_quiet = 70 + ((h >> 20) % 110) as u8;
    }

    /// Apply damage to a rival wherever it is simulated.
    pub(crate) fn hurt_rival(&mut self, j: usize, amount: u32, by: u8, gun: u8) {
        let o = &mut self.royale.rivals[j];
        if !o.alive || amount == 0 {
            return;
        }
        let soak = o.armor.min(amount);
        o.armor -= soak;
        o.hp = o.hp.saturating_sub(amount - soak);
        if o.slot > 0 {
            let b = &mut self.horde.bots[o.slot as usize - 1];
            b.hp = o.hp + o.armor;
            b.flash = 4;
            if b.hp == 0 {
                // Keep the body's death on the same tick.
                b.hp = 0;
            }
        }
        if o.hp == 0 {
            self.eliminate(j, by, gun);
        }
    }

    fn eliminate(&mut self, j: usize, by: u8, gun: u8) {
        let o = self.royale.rivals[j];
        self.royale.rivals[j].alive = false;
        if o.slot > 0 {
            self.horde.bots[o.slot as usize - 1].hp = 0;
            self.royale.rivals[j].slot = 0;
        }
        if (by as usize) < RIVALS {
            self.royale.rivals[by as usize].kills += 1;
            self.royale.rivals[by as usize].alert_heal();
        }
        self.royale.push_feed(by, j as u8, gun);
        // A fallen crew leaves what it carried.
        let z = landing(o.x, o.y, o.z + 1.);
        if o.gun != 6 {
            self.royale
                .place_item(o.x, o.y, z, ITEM_WEAPON, o.gun, o.rarity);
        }
        if o.armor_level > 0 {
            self.royale.place_item(
                o.x + 1.2,
                o.y,
                z,
                ITEM_ARMOR,
                o.armor_level,
                o.armor_level + 1,
            );
        }
        self.royale.place_item(o.x, o.y + 1.2, z, ITEM_AMMO, 40, 1);
        self.royale.place_item(o.x - 1.2, o.y, z, ITEM_CELL, 2, 2);
    }

    /// Move nearby rivals into horde bodies and far ones back to the roster.
    fn promote(&mut self) {
        let (px, py, pz) = (self.body.x, self.body.y, self.body.z);
        let live = self.royale.phase == PHASE_LIVE && self.royale.drop == DROP_NONE;
        let shot = self.flash == 0;
        for i in 0..RIVALS {
            let r = self.royale.rivals[i];
            if !r.alive {
                continue;
            }
            let d = sqrt((r.x - px) * (r.x - px) + (r.y - py) * (r.y - py));
            if r.slot > 0 {
                let k = r.slot as usize - 1;
                let b = self.horde.bots[k];
                if b.hp == 0 {
                    // The player's shot or blast finished this crew.
                    self.royale.rivals[i].slot = 0;
                    self.royale.rivals[i].hp = 0;
                    self.royale.damage_dealt += r.hp + r.armor;
                    self.eliminate(i, BY_PLAYER, self.held_gun(self.weapon as usize));
                    continue;
                }
                // Read the body back.
                let total = r.hp + r.armor;
                if b.hp < total {
                    let lost = total - b.hp;
                    self.royale.damage_dealt += lost;
                    let o = &mut self.royale.rivals[i];
                    let soak = o.armor.min(lost);
                    o.armor -= soak;
                    o.hp = o.hp.saturating_sub(lost - soak);
                    // Being hit always makes a crew turn on the player.
                    self.horde.bots[k].alert = 300;
                }
                let o = &mut self.royale.rivals[i];
                o.x = b.x;
                o.y = b.y;
                o.z = b.z;
                // A badly hurt crew with something to heal with breaks
                // contact, runs, and patches up once out of sight.
                if o.fleeing > 0 {
                    o.fleeing -= 1;
                    if o.fleeing == 0 {
                        if o.heals > 0 {
                            o.heals -= 1;
                            o.hp = (o.hp + 40).min(RIVAL_HEALTH);
                        }
                        let total = o.hp + o.armor;
                        self.horde.bots[k].hp = total;
                    } else if self.horde.bots[k].alert > 0 && o.fleeing < 200 {
                        // Cornered: shot while running, so turn and fight.
                        o.fleeing = 0;
                    }
                } else if self.horde.bots[k].alert > 0
                    && o.heals > 0
                    && o.hp < 35
                    && hash(o.seed ^ self.royale.clock) % 100 < 2
                {
                    o.fleeing = 240;
                    let (dx, dy) = (o.x - px, o.y - py);
                    let away = sqrt(dx * dx + dy * dy).max(0.1);
                    let mut g = [o.x + dx / away * 30., o.y + dy / away * 30.];
                    if !inside_map(g[0], g[1], 4.) {
                        g = [o.x - dy / away * 30., o.y + dx / away * 30.];
                    }
                    o.goal = g;
                    self.horde.bots[k].alert = 0;
                }
                let o = &mut self.royale.rivals[i];
                let fleeing = o.fleeing > 0;
                let (goal, gun, skill, seed) = (o.goal, o.gun, o.skill, o.seed);
                let eye = self.body_eye();
                let clock = self.royale.clock;
                let bot = &mut self.horde.bots[k];
                bot.goal = goal;
                // Notice the player in range and in sight, or a shot nearby.
                // An unarmed crew is busy looting unless the player is close.
                // Noticing is a roll, so a quiet player can slip past.
                let sight = if gun == 6 { 8. } else { reach(gun) * 1.5 + 10. };
                let notice = hash(seed ^ clock) % 100 < 20 + 15 * u32::from(skill);
                if (clock_tick(clock, i) && d < sight && notice && !fleeing)
                    && self.health > 0
                    && world::clear(bot.center(), eye)
                    || shot && d < 55. && !fleeing
                {
                    bot.alert = bot.alert.max(240);
                }
                if d > DEMOTE || !live && self.health > 0 && self.royale.drop != DROP_NONE {
                    self.horde.bots[k] = Bot::default();
                    self.royale.rivals[i].slot = 0;
                }
            } else if live && r.landed && d < PROMOTE {
                let Some(k) = (0..RIVAL_SLOTS).find(|&k| self.horde.bots[k].hp == 0) else {
                    continue;
                };
                self.horde.bots[k] = Bot::recruit(
                    r.kind,
                    [r.x, r.y, landing(r.x, r.y, r.z + 1.)],
                    r.hp + r.armor,
                    RIVAL_HEALTH + ARMOR[r.armor_level as usize],
                    ROLE_RIVAL,
                    r.goal,
                    r.gun,
                    r.rarity,
                    atan2(px - r.x, py - r.y),
                );
                self.royale.rivals[i].slot = k as u8 + 1;
            }
        }
        let _ = pz;
    }

    fn body_eye(&self) -> [f32; 3] {
        self.eye()
    }

    fn ring_damage(&mut self) {
        if self.royale.phase != PHASE_LIVE || self.royale.ring.phase == 0 {
            return;
        }
        self.royale.ring_hurt = self.royale.ring_hurt.saturating_sub(1);
        if !self.royale.clock.is_multiple_of(60) {
            return;
        }
        let dps = self.royale.ring.damage();
        if self.royale.drop == DROP_NONE
            && self.health > 0
            && self.royale.ring.outside(self.body.x, self.body.y)
        {
            self.health = self.health.saturating_sub(dps);
            self.royale.ring_hurt = 30;
            self.hurt = 0;
            self.royale.sfx |= SFX_STRUCK;
            if self.health == 0 {
                self.royale.last_hit_by = BY_RING;
            }
        }
        for j in 0..RIVALS {
            let o = self.royale.rivals[j];
            if o.alive && o.landed && self.royale.ring.outside(o.x, o.y) {
                let o = &mut self.royale.rivals[j];
                o.hp = o.hp.saturating_sub(dps);
                if o.slot > 0 {
                    self.horde.bots[o.slot as usize - 1].hp = o.hp + o.armor;
                }
                if o.hp == 0 {
                    self.eliminate(j, BY_RING, 0);
                }
            }
        }
    }

    /// Armour soaks a rival's hit before health does.
    pub(crate) fn royale_absorb(&mut self, damage: u32) -> u32 {
        if !self.royale.on || damage == 0 {
            return damage;
        }
        let soak = self.royale.armor.min(damage);
        self.royale.armor -= soak;
        self.royale.sfx |= if soak > 0 && self.royale.armor == 0 {
            SFX_PLATE_BREAK
        } else if soak > 0 {
            SFX_STRUCK_ARMOR
        } else {
            SFX_STRUCK
        };
        // Remember the closest alert crew as the attacker.
        let mut best = f32::MAX;
        for (i, r) in self.royale.rivals.iter().enumerate() {
            if r.slot > 0 && self.horde.bots[r.slot as usize - 1].alert > 0 {
                let d = self.distance([r.x, r.y]);
                if d < best {
                    best = d;
                    self.royale.last_hit_by = i as u8;
                }
            }
        }
        damage - soak
    }

    fn healing(&mut self, pressed: bool) {
        let top = self.max_health();
        let r = &mut self.royale;
        if r.healing > 0 {
            r.healing -= 1;
            if r.healing == 0 {
                let amount = if r.heal_kind == ITEM_KIT { 75 } else { 25 };
                self.health = (self.health + amount).min(top);
            }
            return;
        }
        if !pressed || self.health >= top {
            return;
        }
        if r.kits > 0 && (self.health <= 50 || r.cells == 0) {
            r.kits -= 1;
            r.heal_kind = ITEM_KIT;
            r.healing = 300;
            r.sfx |= SFX_HEAL;
        } else if r.cells > 0 {
            r.cells -= 1;
            r.heal_kind = ITEM_CELL;
            r.healing = 120;
            r.sfx |= SFX_HEAL;
        }
    }

    /// The item the player is looking at within reach.
    pub fn loot_in_reach(&self) -> Option<usize> {
        let eye = self.eye();
        let dir = self.direction();
        let mut best = None;
        let mut score = f32::MAX;
        for (i, l) in self.royale.loot.iter().enumerate() {
            if l.taken {
                continue;
            }
            let (dx, dy, dz) = (l.x - eye[0], l.y - eye[1], l.z + 0.4 - eye[2]);
            let d = sqrt(dx * dx + dy * dy + dz * dz);
            if d > 3.2 {
                continue;
            }
            let along = (dx * dir[0] + dy * dir[1] + dz * dir[2]) / d.max(0.01);
            let s = d * (1.6 - along);
            if s < score {
                score = s;
                best = Some(i);
            }
        }
        best
    }

    fn pick_up(&mut self, pressed: bool) {
        if self.royale.drop != DROP_NONE {
            self.royale.focus = 0;
            return;
        }
        let Some(i) = self.loot_in_reach() else {
            self.royale.focus = 0;
            return;
        };
        self.royale.focus = i as u16 + 1;
        if !pressed {
            return;
        }
        let l = self.royale.loot[i];
        self.royale.loot[i].taken = true;
        self.royale.sfx |= match l.kind {
            ITEM_WEAPON => SFX_TAKE_GUN,
            ITEM_AMMO => SFX_TAKE_AMMO,
            ITEM_ARMOR => SFX_TAKE_ARMOR,
            _ => SFX_TAKE_HEAL,
        };
        match l.kind {
            ITEM_WEAPON => {
                let gun = l.value;
                let id = body(gun);
                let bit = 1u8 << id;
                let extra = gun >= 8;
                let owned = self.inventory & (1 << id) != 0;
                let same = owned && (self.royale.alt & bit != 0) == extra;
                let guns = (self.inventory & !(1 << crate::arsenal::FANG)).count_ones();
                let (x, y, z) = (self.body.x, self.body.y, self.body.z);
                if owned && !same {
                    // The other gun built on this frame goes down at the player's feet.
                    let old = self.held_gun(id);
                    let rarity = self.royale.rarity[id];
                    self.royale.place_item(x, y, z, ITEM_WEAPON, old, rarity);
                } else if !owned && guns >= 2 {
                    // Swap out the held gun, or the first one if holding the blade.
                    let out = if self.weapon as usize != crate::arsenal::FANG {
                        self.weapon as usize
                    } else {
                        (0..8)
                            .find(|&g| g != crate::arsenal::FANG && self.inventory & (1 << g) != 0)
                            .unwrap()
                    };
                    let old = self.held_gun(out);
                    self.inventory &= !(1 << out);
                    self.royale.alt &= !(1 << out);
                    let rarity = self.royale.rarity[out];
                    self.royale.place_item(x, y, z, ITEM_WEAPON, old, rarity);
                }
                if extra {
                    self.royale.alt |= bit;
                } else {
                    self.royale.alt &= !bit;
                }
                if !same || l.rarity > self.royale.rarity[id] {
                    self.royale.rarity[id] = l.rarity;
                    self.tier[id] = [1, 1, 1, 2, 2, 3][l.rarity as usize];
                }
                self.inventory |= 1 << id;
                let full = self.capacity_of(id);
                self.set_stock(id, full);
                self.equip(id);
                self.royale.reserve += 20;
            }
            ITEM_AMMO => self.royale.reserve += u32::from(l.value),
            ITEM_ARMOR => {
                if l.value >= self.royale.armor_level {
                    self.royale.armor_level = l.value;
                }
                self.royale.armor = ARMOR[self.royale.armor_level as usize];
            }
            ITEM_KIT => self.royale.kits += u32::from(l.value),
            ITEM_CELL => self.royale.cells += u32::from(l.value),
            _ => {}
        }
    }

    /// Wildlife wanders near the player and scatters from gunfire.
    fn critters(&mut self) {
        let clock = self.royale.clock;
        if self.royale.drop != DROP_NONE || !clock.is_multiple_of(30) {
            return;
        }
        let (px, py) = (self.body.x, self.body.y);
        let shot = self.flash < 30;
        for k in RIVAL_SLOTS..crate::enemies::CAPACITY {
            let b = self.horde.bots[k];
            if b.hp > 0 {
                let d = sqrt((b.x - px) * (b.x - px) + (b.y - py) * (b.y - py));
                if d > 110. {
                    self.horde.bots[k] = Bot::default();
                    continue;
                }
                let h = hash(clock ^ (k as u32 * 131));
                let bot = &mut self.horde.bots[k];
                if shot && d < 40. {
                    // Run directly away from the noise.
                    let (dx, dy) = ((b.x - px) / d.max(0.1), (b.y - py) / d.max(0.1));
                    bot.goal = [b.x + dx * 25., b.y + dy * 25.];
                } else if h % 6 == 0 {
                    let (s, c) = sin_cos(unit(h) * std::f32::consts::TAU);
                    bot.goal = [b.x + s * 9., b.y + c * 9.];
                }
                continue;
            }
            // Spawn a creature out of sight range, now and then.
            let h = hash(clock ^ 0xc0de ^ k as u32);
            if h % 8 != 0 {
                continue;
            }
            let (s, c) = sin_cos(unit(h) * std::f32::consts::TAU);
            let (x, y) = (px + s * 70., py + c * 70.);
            if !inside_map(x, y, 4.) || world::water(x, y).is_some() {
                continue;
            }
            let kind = [0u8, 1, 4, 5, 6, 10][(h >> 8) as usize % 6];
            let z = world::floor(x, y) + if matches!(kind, 0 | 1) { 2.3 } else { 0. };
            self.horde.bots[k] = Bot::recruit(
                kind,
                [x, y, z],
                20,
                20,
                ROLE_CRITTER,
                [x, y],
                0,
                1,
                unit(h) * 6.2,
            );
        }
    }
}

fn clock_tick(clock: u32, i: usize) -> bool {
    (clock + i as u32).is_multiple_of(15)
}

impl Rival {
    fn alert_heal(&mut self) {
        // A crew that wins a fight patches up before moving on.
        self.hp = (self.hp + 30).min(RIVAL_HEALTH);
        self.busy = 120;
    }
}

fn equip_rival(r: &mut Rival, l: Loot) {
    r.looted += 1;
    match l.kind {
        ITEM_WEAPON if r.gun == 6 || l.rarity > r.rarity => {
            r.gun = l.value;
            r.rarity = l.rarity;
        }
        ITEM_ARMOR if l.value > r.armor_level => {
            r.armor_level = l.value;
            r.armor = ARMOR[l.value as usize];
        }
        ITEM_KIT | ITEM_CELL => r.heals = (r.heals + 1).min(3),
        _ => {}
    }
}

/// Callsigns for the other twenty-nine crews.
pub const CALLSIGNS: [&str; RIVALS] = [
    "MARLOW",
    "KESTREL",
    "OKAFOR",
    "VANTA",
    "BRISK",
    "HOLLIS",
    "TERN",
    "QUILL",
    "SABLE",
    "ROOK",
    "DELACROIX",
    "PIKE",
    "ANSEL",
    "MOTH",
    "CIRRUS",
    "BAKU",
    "FENWICK",
    "LARK",
    "IDRIS",
    "NOVAK",
    "WREN",
    "TALLOW",
    "ORSO",
    "GRAYLING",
    "PELL",
    "SIRIN",
    "HAKE",
    "ASHBY",
    "CORVO",
];

pub fn name_of(who: u8) -> &'static str {
    match who {
        BY_PLAYER => "YOU",
        BY_RING => "THE STORM-WATER",
        i if (i as usize) < RIVALS => CALLSIGNS[i as usize],
        _ => "UNKNOWN",
    }
}

#[cfg(test)]
mod pacing {
    use super::*;

    /// Thirty crews without the player: the ring and the fights finish the
    /// match within its full length, and people do not all die at once.
    #[test]
    fn rivals_alone_finish_a_match_at_a_believable_pace() {
        for seed in [1u32, 7, 99, 1234, 4321] {
            let mut s = State::royale(hash(seed));
            // Ride to the end of the line, then stand somewhere harmless.
            while s.royale.progress() < 1. {
                s.royale.flight += 1;
                s.royale.clock += 1;
                s.drop_rivals();
            }
            for _ in 0..60 * 20 {
                s.drop_rivals();
            }
            s.royale.phase = PHASE_LIVE;
            s.royale.drop = DROP_NONE;
            s.royale.clock = 0;
            s.health = u32::MAX / 2;
            s.body.x = 0.;
            s.body.y = 752.;
            let mut alive_at = Vec::new();
            let mut minute = 0;
            while s.royale.alive() > 1 && minute < 14 * 60 * 60 {
                s.royale.clock += 1;
                s.royale.tick_ring();
                s.drop_rivals();
                s.roster();
                s.ring_damage();
                minute += 1;
                if minute % (60 * 60) == 0 {
                    alive_at.push(s.royale.alive());
                }
                for line in &mut s.royale.feed {
                    line.age = line.age.saturating_add(1);
                }
            }
            eprintln!(
                "seed {seed}: alive by minute {alive_at:?}, ring {} at {}s",
                s.royale.ring.phase,
                minute / 60
            );
            assert!(s.royale.alive() <= 1, "seed {seed}: someone wins");
            assert!(
                alive_at.first().copied().unwrap_or(0) >= 18,
                "seed {seed}: no early massacre"
            );
            // Across 40 seeds the match lasts 5.4 to 8.4 minutes, both with
            // and without the shelters' loot, so hold the floor at five.
            assert!(
                minute >= 5 * 60 * 60,
                "seed {seed}: the match lasts several minutes"
            );
            assert!(
                alive_at.get(4).copied().unwrap_or(0) <= 14,
                "seed {seed}: crews thin out by minute five"
            );
        }
    }
}
