//! World marks for the royale: loot markers and the storm-water wall.
use super::Item;
use crate::{royale, State};
use exact_game_core::math::{sin_cos, sqrt};

const LINE: usize = 31;
const LOOT_SIGHT: f32 = 48.;
const WALL_SIGHT: f32 = 150.;
const WALL_COLOR: u32 = 0x38c9c0;

pub(crate) fn fill(s: &State, meshes: &mut [Vec<Item>]) {
    if !s.royale.on {
        return;
    }
    let p = s.body;
    let clock = s.time as f32 / 60.;
    carrier(s, meshes);
    shelters(s, meshes);
    // Loot sits on the floor with a thin upright mark in its rarity colour.
    // Higher grades stand taller so they read across a room.
    for (i, l) in s.royale.loot.iter().enumerate() {
        if l.taken || l.kind == 0 {
            continue;
        }
        let (dx, dy) = (l.x - p.x, l.y - p.y);
        if dx * dx + dy * dy > LOOT_SIGHT * LOOT_SIGHT {
            continue;
        }
        let color = royale::RARITY_COLORS[l.rarity.min(5) as usize];
        let tall = 0.55 + 0.35 * f32::from(l.rarity.min(5));
        let focus = s.royale.focus as usize == i + 1;
        let width = if focus { 0.075 } else { 0.045 };
        meshes[LINE].push(Item::line(
            [l.x, l.y, l.z + 0.05],
            [l.x, l.y, l.z + tall],
            width,
            color,
        ));
        // A small cross at the base marks the item itself.
        let (sn, cs) = sin_cos(clock * 0.9 + i as f32);
        let r = 0.32;
        meshes[LINE].push(Item::line(
            [l.x - cs * r, l.y - sn * r, l.z + 0.08],
            [l.x + cs * r, l.y + sn * r, l.z + 0.08],
            0.05,
            color,
        ));
        meshes[LINE].push(Item::line(
            [l.x + sn * r, l.y - cs * r, l.z + 0.08],
            [l.x - sn * r, l.y + cs * r, l.z + 0.08],
            0.05,
            color,
        ));
    }
    // The wall: upright strokes every few metres on the arc near the player,
    // joined by bands, so it reads as a curtain rather than a line on the floor.
    let ring = s.royale.ring;
    if ring.phase == 0 && s.royale.phase != royale::PHASE_LIVE {
        return;
    }
    let [cx, cy, r] = ring.now();
    if r < 0.5 {
        return;
    }
    let (dx, dy) = (p.x - cx, p.y - cy);
    let d = sqrt(dx * dx + dy * dy);
    if (d - r).abs() > WALL_SIGHT {
        return;
    }
    let facing = exact_game_core::math::atan2(dy, dx);
    // Half the arc that lies within sight of the player.
    let near = (d - r).abs();
    let half = sqrt((WALL_SIGHT * WALL_SIGHT - near * near).max(0.)) / r;
    let half = half.min(std::f32::consts::PI);
    let step = (6. / r).max(0.004);
    let count = ((2. * half / step) as usize).min(90);
    let base = p.z - 24.;
    let top = p.z + 70.;
    let bands = [base, p.z - 2., p.z + 12., p.z + 34., top];
    let mut prev: Option<[f32; 2]> = None;
    for k in 0..=count {
        let a = facing - half + k as f32 * step;
        let (sn, cs) = sin_cos(a);
        let at = [cx + cs * r, cy + sn * r];
        let shimmer = 0.5 + 0.5 * sin_cos(clock * 1.7 + a * r * 0.11).0;
        meshes[LINE].push(Item::line(
            [at[0], at[1], base],
            [at[0], at[1], top],
            0.06 + 0.05 * shimmer,
            WALL_COLOR,
        ));
        if let Some(b) = prev {
            for z in bands {
                meshes[LINE].push(Item::line(
                    [b[0], b[1], z],
                    [at[0], at[1], z],
                    0.09,
                    WALL_COLOR,
                ));
            }
        }
        prev = Some(at);
    }
}

/// The carrier: the basin's own courier airship, scaled up, flying the line.
/// Riders wait on the stern rail under it, and it flies on after they jump.
fn carrier(s: &State, meshes: &mut [Vec<Item>]) {
    let r = &s.royale;
    if r.progress() >= 1. {
        return;
    }
    let at = s.carrier();
    let [sx, sy, ex, ey] = r.path;
    let yaw = exact_game_core::math::atan2(ex - sx, ey - sy);
    let (sn, cs) = sin_cos(yaw);
    // The mesh runs 25 units nose to tail along its local x, with the
    // cabin hanging to 9.5 under the envelope's centre. The rider waits on
    // the open stern rail, just behind and under the cabin, so the hull
    // fills the sky ahead and the basin stays in view below.
    let size = 2.;
    let ahead = 10.5 * size;
    let item = Item::place(
        COURIER,
        [at[0] + sn * ahead, at[1] + cs * ahead, at[2] + 10.2 * size],
        [size; 3],
        // The model's nose points along its local x axis.
        yaw - std::f32::consts::FRAC_PI_2,
        0.,
    );
    meshes[COURIER].push(item);
}

const COURIER: usize = 74;
const SHEET: usize = 19;
const SHELTER_SIGHT: f32 = 320.;

/// The royale's open-roofed shelters, walled in the corrugated sheet of
/// the district works. Each piece is the works mesh scaled to its box.
fn shelters(s: &State, meshes: &mut [Vec<Item>]) {
    let p = s.body;
    for (i, b) in crate::world::shells::walls().iter().enumerate() {
        let (dx, dy) = (b.x - p.x, b.y - p.y);
        if dx * dx + dy * dy > SHELTER_SIGHT * SHELTER_SIGHT {
            continue;
        }
        let area = crate::world::sector(b.x, b.y) as f32;
        meshes[SHEET].push(Item::place(
            SHEET,
            [b.x, b.y, b.base],
            [2. * b.hx, 2. * b.hy, b.top - b.base],
            0.,
            area + (i * 37 % 97) as f32 * 0.01,
        ));
    }
}
