//! Shelters: open-roofed rooms that only stand in the royale.
//!
//! Each shelter is four thin walls on open, level ground, with a doorway in
//! each long wall and a low window in each short one. There is no roof, so
//! a rider can drop straight in. The walls block bodies, shots and sight,
//! and a window sill is low enough to vault. The classic run never sees
//! them: they join the collision index only while a royale step runs.
use super::{ground, pads, path, posts, reserved, span_below, water, Block, STEEL};
use crate::landscape;
use exact_game_core::math::Vec2;
use std::cell::Cell;
use std::sync::OnceLock;

/// Wall height above the floor, wall thickness, and a vaultable sill.
pub const WALL: f32 = 3.;
pub const THICK: f32 = 0.3;
pub const SILL: f32 = 1.05;
const DOOR: f32 = 2.;
const WINDOW: f32 = 1.6;
const COUNT: usize = 40;
const APART: f32 = 34.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub x: f32,
    pub y: f32,
    /// Outer half extents, measured to the outside of the walls.
    pub hx: f32,
    pub hy: f32,
    /// Interior floor: the highest ground inside the footprint.
    pub floor: f32,
    /// Which long wall has the front door offset: 0 or 1.
    pub front: u8,
}

impl Shell {
    /// The two doorways along the long axis, as offsets from the centre:
    /// the front one off centre, the back one opposite it.
    fn door_offsets(&self) -> [f32; 2] {
        let long = self.hx.max(self.hy);
        let offset = 0.35 * (long - THICK - DOOR * 0.5);
        if self.front == 0 {
            [offset, -offset]
        } else {
            [-offset, offset]
        }
    }

    /// Doorway centres in the world, on the front then the back wall.
    pub fn doors(&self) -> [[f32; 2]; 2] {
        let along_x = self.hx >= self.hy;
        let short = self.hx.min(self.hy) - THICK * 0.5;
        let [a, b] = self.door_offsets();
        if along_x {
            [[self.x + a, self.y - short], [self.x + b, self.y + short]]
        } else {
            [[self.x - short, self.y + a], [self.x + short, self.y + b]]
        }
    }

    /// Is the point inside the room, between the walls?
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (x - self.x).abs() < self.hx - THICK && (y - self.y).abs() < self.hy - THICK
    }
}

thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

fn active() -> bool {
    ACTIVE.with(Cell::get)
}

/// Turns the shelters on for this thread until the guard drops.
pub struct Scope(bool);
impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.with(|a| a.set(self.0));
    }
}

/// The world's lazy surveys must be finished with the shelters off, so a
/// royale step never bakes them into scenery the classic run also uses.
pub fn scope(on: bool) -> Scope {
    let before = active();
    if on && !before {
        super::warm();
        walls();
    }
    ACTIVE.with(|a| a.set(on));
    Scope(before)
}

pub fn shells() -> &'static [Shell] {
    static DATA: OnceLock<Vec<Shell>> = OnceLock::new();
    DATA.get_or_init(survey)
}

pub fn walls() -> &'static [Block] {
    static DATA: OnceLock<Vec<Block>> = OnceLock::new();
    DATA.get_or_init(|| shells().iter().flat_map(|s| raise(s)).collect())
}

/// Walls near a point, while a royale step is running.
pub(crate) fn near(x: f32, y: f32, r: f32) -> impl Iterator<Item = &'static Block> {
    let walls: &'static [Block] = if active() { walls() } else { &[] };
    walls
        .iter()
        .filter(move |b| (x - b.x).abs() <= r + b.hx && (y - b.y).abs() <= r + b.hy)
}

/// Does a wall stand within `pad` of the point? Ignores the scope.
pub fn wall_at(x: f32, y: f32, pad: f32) -> bool {
    walls()
        .iter()
        .any(|b| (x - b.x).abs() <= pad + b.hx && (y - b.y).abs() <= pad + b.hy)
}

/// The shelter whose room holds the point, if any.
pub fn room(x: f32, y: f32) -> Option<&'static Shell> {
    shells().iter().find(|s| s.contains(x, y))
}

fn survey() -> Vec<Shell> {
    // Plants and street furniture: a shelter may not swallow one. Their
    // cull radius is generous, so cap it near a real footprint.
    let decor: Vec<[f32; 3]> = landscape::scenery()
        .iter()
        .filter_map(|d| {
            let (_, [x, y, _], _, _) = d.item.placement();
            (x.abs() < 520. && y > -160. && y < 880.).then_some([x, y, d.radius.min(1.2)])
        })
        .collect();
    let mut seed = 0x51e1_7e45u32;
    let mut roll = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    let mut candidates = Vec::new();
    for j in 0..40 {
        for i in 0..40 {
            // A few tries per cell: the first plot that fits is the cell's.
            for _ in 0..5 {
                let large = roll() < 0.35;
                let (long, short) = if large { (5.6, 3.9) } else { (3.8, 2.9) };
                let (hx, hy) = if roll() < 0.5 {
                    (long, short)
                } else {
                    (short, long)
                };
                let x = -480. + i as f32 * 24.5 + 22. * (roll() - 0.5);
                let y = -120. + j as f32 * 24.5 + 22. * (roll() - 0.5);
                let front = u8::from(roll() < 0.5);
                let noise = roll();
                let Some(floor) = site(x, y, hx, hy, &decor) else {
                    continue;
                };
                // Prefer open ground near the built-up districts, where the
                // fights already gather, with a little noise so towns mix.
                let crowd = super::static_nearby(x, y, 45.).count() as f32;
                candidates.push((
                    crowd + 6. * noise,
                    Shell {
                        x,
                        y,
                        hx,
                        hy,
                        floor,
                        front,
                    },
                ));
                break;
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut picked: Vec<Shell> = Vec::with_capacity(COUNT);
    for (_, s) in candidates {
        if picked.len() == COUNT {
            break;
        }
        if picked
            .iter()
            .all(|p| (p.x - s.x).abs() > APART || (p.y - s.y).abs() > APART)
        {
            picked.push(s);
        }
    }
    picked
}

/// A level, dry, empty plot off the roads, or None.
fn site(x: f32, y: f32, hx: f32, hy: f32, decor: &[[f32; 3]]) -> Option<f32> {
    let r = hx.max(hy);
    if x.abs() + hx > 470.
        || y - hy < -110.
        || y + hy > 830.
        || reserved(x, y, r + 10.)
        || super::static_nearby(x, y, r + 1.2)
            .any(|b| (b.x - x).abs() < hx + b.hx + 1.2 && (b.y - y).abs() < hy + b.hy + 1.2)
        || super::overlaps_stall(x, y, r + 2.)
        || pads()
            .iter()
            .any(|&[u, v, _]| (u - x).abs() < hx + 4. && (v - y).abs() < hy + 4.)
        || decor
            .iter()
            .any(|&[u, v, d]| (u - x).abs() < hx + d + 0.3 && (v - y).abs() < hy + d + 0.3)
    {
        return None;
    }
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for j in 0..=8 {
        for i in 0..=8 {
            let u = x - hx - 1. + (2. * hx + 2.) * i as f32 / 8.;
            let v = y - hy - 1. + (2. * hy + 2.) * j as f32 / 8.;
            let h = ground(u, v);
            low = low.min(h);
            high = high.max(h);
            if water(u, v).is_some()
                || posts::blocked(Vec2::new(u, v), h, h + WALL)
                || span_below(u, v, h + 40.).is_some()
            {
                return None;
            }
        }
    }
    (high - low < 1.2 && path(x, y) > 0.85).then_some(high)
}

/// The wall pieces of one shelter: full-height runs between the openings,
/// and a low sill under each window.
fn raise(s: &Shell) -> Vec<Block> {
    let base = {
        let mut low = s.floor;
        for j in 0..=6 {
            for i in 0..=6 {
                let u = s.x - s.hx + 2. * s.hx * i as f32 / 6.;
                let v = s.y - s.hy + 2. * s.hy * j as f32 / 6.;
                low = low.min(ground(u, v));
            }
        }
        low - 0.35
    };
    let top = s.floor + WALL;
    let sill = s.floor + SILL;
    let along_x = s.hx >= s.hy;
    // Long walls carry the doors, short walls the windows. The front door
    // sits off centre, the back door opposite it, so the room has a corner
    // to hide in and a way out.
    let (long, short) = if along_x { (s.hx, s.hy) } else { (s.hy, s.hx) };
    let doors = s.door_offsets();
    let mut out = Vec::new();
    // (side sign, opening centre along the wall, opening width, sill top)
    for (side, open, width, floor) in [(-1., doors[0], DOOR, None), (1., doors[1], DOOR, None)] {
        // Long walls run the full outer length.
        run(
            &mut out,
            s,
            along_x,
            side * (short - THICK * 0.5),
            -long,
            long,
            open,
            width,
            floor,
            base,
            top,
        );
    }
    for side in [-1., 1.] {
        // Short walls fit between the long ones.
        let inner = short - THICK;
        run(
            &mut out,
            s,
            !along_x,
            side * (long - THICK * 0.5),
            -inner,
            inner,
            0.,
            WINDOW,
            Some(sill),
            base,
            top,
        );
    }
    out
}

/// One wall from `a` to `b` along its own axis, at `at` across it, in the
/// shelter's local frame, with one opening.
#[allow(clippy::too_many_arguments)]
fn run(
    out: &mut Vec<Block>,
    s: &Shell,
    along_x: bool,
    at: f32,
    a: f32,
    b: f32,
    open: f32,
    width: f32,
    sill: Option<f32>,
    base: f32,
    top: f32,
) {
    let mut piece = |from: f32, to: f32, high: f32| {
        if to - from < 0.05 {
            return;
        }
        let mid = (from + to) * 0.5;
        let half = (to - from) * 0.5;
        let (x, y, hx, hy) = if along_x {
            (s.x + mid, s.y + at, half, THICK * 0.5)
        } else {
            (s.x + at, s.y + mid, THICK * 0.5, half)
        };
        out.push(Block {
            x,
            y,
            hx,
            hy,
            base,
            top: high,
            kind: STEEL,
        });
    };
    let (lo, hi) = (open - width * 0.5, open + width * 0.5);
    piece(a, lo, top);
    if let Some(sill) = sill {
        piece(lo, hi, sill);
    }
    piece(hi, b, top);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelters_stand_apart_on_level_dry_open_ground() {
        let all = shells();
        assert!(all.len() >= 30, "only {} shelters", all.len());
        for (i, s) in all.iter().enumerate() {
            assert!(
                super::super::static_nearby(s.x, s.y, s.hx.max(s.hy) + 1.)
                    .all(|b| (b.x - s.x).abs() >= s.hx + b.hx + 1.
                        || (b.y - s.y).abs() >= s.hy + b.hy + 1.)
            );
            assert!(water(s.x, s.y).is_none() && !reserved(s.x, s.y, 8.));
            for t in &all[i + 1..] {
                assert!((s.x - t.x).abs() > APART || (s.y - t.y).abs() > APART);
            }
        }
        // Every shelter has two doorways, two sills, and tall corners.
        for s in all {
            let pieces = walls()
                .iter()
                .filter(|b| (b.x - s.x).abs() <= s.hx && (b.y - s.y).abs() <= s.hy)
                .collect::<Vec<_>>();
            assert_eq!(pieces.len(), 10, "{s:?}");
            assert_eq!(pieces.iter().filter(|b| b.top == s.floor + SILL).count(), 2);
        }
    }

    #[test]
    fn the_classic_run_never_meets_a_shelter_wall() {
        let wall = walls()[0];
        assert!(super::super::nearby(wall.x, wall.y, 0.).all(|b| *b != wall));
        {
            let _on = scope(true);
            assert!(super::super::nearby(wall.x, wall.y, 0.).any(|b| *b == wall));
            // A full wall stops a shot at chest height; over a sill it passes.
            let mut blocked = 0;
            let mut through = 0;
            for s in shells() {
                let z = s.floor + 1.5;
                let (from, to) = if s.hx >= s.hy {
                    ([s.x + 0.8 * s.hx, s.y], [s.x + 0.8 * s.hx, s.y + s.hy + 4.])
                } else {
                    ([s.x, s.y + 0.8 * s.hy], [s.x + s.hx + 4., s.y + 0.8 * s.hy])
                };
                let to_z = super::super::ground(to[0], to[1]).max(z - 0.4) + 0.4;
                assert!(!super::super::clear(
                    [from[0], from[1], z],
                    [to[0], to[1], to_z.max(z)]
                ));
                blocked += 1;
                // Out through the middle of a window, just above the sill.
                let (from, to) = if s.hx >= s.hy {
                    ([s.x, s.y], [s.x + s.hx + 3., s.y])
                } else {
                    ([s.x, s.y], [s.x, s.y + s.hy + 3.])
                };
                let high = s.floor + 1.8;
                if super::super::clear([from[0], from[1], high], [to[0], to[1], high]) {
                    through += 1;
                }
            }
            assert!(blocked > 0 && through * 2 > shells().len(), "{through}");
        }
        assert!(super::super::nearby(wall.x, wall.y, 0.).all(|b| *b != wall));
    }
}
