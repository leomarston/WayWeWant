//! The match HUD. Flat panels, one accent (the storm-water teal), rarity
//! colours only where they mean something, numbers large and labels small.
//! Nothing here leans, glows or shouts.
use super::{Hud, TOUCH};
use crate::{
    arsenal::FANG,
    render::{project, width},
    royale::{self, name_of, Royale, RARITY_COLORS, RARITY_NAMES},
    State,
};
use exact_game_core::math::{atan2, sqrt};
use std::f32::consts::{PI, TAU};

fn sin(x: f32) -> f32 {
    exact_game_core::math::sin_cos(x).0
}

fn cos(x: f32) -> f32 {
    exact_game_core::math::sin_cos(x).1
}

pub(super) const BASE: u32 = 0x0D1015;
pub(super) const PAPER: u32 = 0xEEF0F2;
pub(super) const MUTED: u32 = 0x8C959F;
pub(super) const ACCENT: u32 = 0x38C9C0;
pub(super) const WARN: u32 = 0xF0644F;

const PANEL: f32 = 0.62;

/// On a phone the top right holds the map and pause buttons, so the counters
/// and the zone line move in by this much.
const PHONE_TOP_RIGHT: f32 = if TOUCH { 290. } else { 0. };
/// The prompt word for a key: the key on a keyboard, the button on a phone.
fn key(desk: &'static str, phone: &'static str) -> &'static str {
    if TOUCH {
        phone
    } else {
        desk
    }
}

pub(super) fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn armor_color(level: u8) -> u32 {
    RARITY_COLORS[[0, 1, 3, 4][level.min(3) as usize]]
}

impl Hud<'_> {
    fn plate(&mut self, rect: [f32; 4], alpha: f32) {
        self.shape(rect, BASE, alpha, 0, 0.);
    }

    fn bar(&mut self, [x, y, w, h]: [f32; 4], ratio: f32, color: u32) {
        self.shape([x, y, w, h], PAPER, 0.14, 0, 0.);
        let fill = w * ratio.clamp(0., 1.);
        if fill > 0. {
            self.shape([x, y, fill, h], color, 1., 0, 0.);
        }
    }

    /// A key cap: the key in a light square, so prompts read at a glance.
    fn keycap(&mut self, x: f32, y: f32, key: &str) -> f32 {
        let size = 16.;
        let w = (width(size, key) + 16.).max(28.);
        self.shape([x, y, w, 28.], PAPER, 0.92, 0, 0.);
        self.centered(x + w * 0.5, y + 6., size, BASE, key);
        w
    }

    pub(super) fn royale(&mut self, s: &State, aspect: f32) {
        let r = &s.royale;
        if r.drop != royale::DROP_NONE {
            self.drop_hud(s);
            self.compass(s);
            self.counters(s);
            self.feed(r);
            return;
        }
        self.numbers(s, aspect);
        self.hits(s);
        self.compass(s);
        self.counters(s);
        self.zone(s);
        self.feed(r);
        self.vitals_royale(s);
        self.weapons(s);
        self.prompt(s);
        self.banner(s);
    }

    /// Damage numbers: small, white, and they leave quickly.
    fn numbers(&mut self, s: &State, aspect: f32) {
        let k = self.scale;
        for (i, e) in s.effects.iter().enumerate() {
            if e.kind != 1 || e.age > 30 {
                continue;
            }
            let Some([u, v]) = project(s, aspect, e.pos) else {
                continue;
            };
            let age = e.age as f32;
            let fade = 1. - (age - 18.).max(0.) / 12.;
            let x = u / k + 26. + (i % 3) as f32 * 10.;
            let y = v / k - 26. - 1.2 * age;
            let text = format!("{}", e.amount);
            let size = 17.;
            self.shape(
                [
                    x - width(size, &text) * 0.5 - 5.,
                    y - 3.,
                    width(size, &text) + 10.,
                    size + 6.,
                ],
                BASE,
                0.45 * fade,
                0,
                0.,
            );
            self.centered(x, y, size, PAPER, &text);
        }
    }

    /// Alive and kills, top right.
    fn counters(&mut self, s: &State) {
        let r = &s.royale;
        let alive = r.alive() as usize + usize::from(s.health > 0);
        let y = 24.;
        let mut x = self.w - 28. - PHONE_TOP_RIGHT;
        for (value, label) in [(s.kills as usize, "KILLS"), (alive, "ALIVE")] {
            let n = format!("{value}");
            let w = width(34., &n).max(width(13., label)) + 34.;
            x -= w;
            self.plate([x, y, w, 72.], PANEL);
            self.centered(x + w * 0.5, y + 9., 34., PAPER, &n);
            self.centered(x + w * 0.5, y + 49., 13., MUTED, label);
            x -= 6.;
        }
    }

    /// Ring state and the way to safety, under the counters.
    fn zone(&mut self, s: &State) {
        let r = &s.royale;
        let ring = r.ring;
        let x = self.w - 28. - PHONE_TOP_RIGHT;
        let y = 104.;
        let (line, color) = if ring.phase == 0 {
            let wait = (20 * 60u32).saturating_sub(r.clock).div_ceil(60);
            (format!("ZONE CALLED IN  {}", clock(wait)), PAPER)
        } else if ring.closing() {
            (
                format!("ZONE {} CLOSING  {}", ring.phase, clock(ring.countdown())),
                ACCENT,
            )
        } else {
            (
                format!("ZONE {} CLOSES IN  {}", ring.phase, clock(ring.countdown())),
                PAPER,
            )
        };
        let size = 18.;
        let w = width(size, &line) + 30.;
        self.plate([x - w, y, w, 36.], PANEL);
        if ring.closing() {
            self.shape([x - w, y, 3., 36.], ACCENT, 1., 0, 0.);
        }
        self.label(x - w + 15., y + 9., size, color, &line);
        // Distance to the next circle's edge, only when outside it.
        let target = if ring.phase == 0 { ring.from } else { ring.to };
        let [cx, cy, radius] = target;
        let (dx, dy) = (s.body.x - cx, s.body.y - cy);
        let out = sqrt(dx * dx + dy * dy) - radius;
        let hurting = ring.phase > 0 && ring.outside(s.body.x, s.body.y);
        if out > 0. || hurting {
            let line = if hurting {
                format!(
                    "OUTSIDE  -{} HP/S  ·  SAFETY {} M",
                    ring.damage(),
                    out.max(0.) as u32
                )
            } else {
                format!("NEXT ZONE  {} M", out as u32)
            };
            let w = width(15., &line) + 30.;
            self.plate([x - w, y + 40., w, 30.], PANEL);
            if hurting {
                self.shape([x - w, y + 40., 3., 30.], WARN, 1., 0, 0.);
            }
            self.label(
                x - w + 15.,
                y + 47.,
                15.,
                if hurting { WARN } else { MUTED },
                &line,
            );
        }
    }

    /// Recent eliminations, top left, newest first.
    fn feed(&mut self, r: &Royale) {
        let mut y = 24.;
        for line in r.feed.iter().filter(|l| l.age < 6 * 60) {
            let fade = 1. - (line.age as f32 - 5. * 60.).max(0.) / 60.;
            let killer = name_of(line.killer);
            let victim = name_of(line.victim);
            let how = if line.killer == royale::BY_RING {
                "TAKEN BY".to_owned()
            } else {
                royale::gun_name(line.gun).to_owned()
            };
            let size = 16.;
            let mine = line.killer == royale::BY_PLAYER || line.victim == royale::BY_PLAYER;
            let w = width(size, killer) + width(12., &how) + width(size, victim) + 56.;
            self.plate([28., y, w, 32.], PANEL * fade);
            if mine {
                self.shape([28., y, 3., 32.], ACCENT, fade, 0, 0.);
            }
            let mut x = 42.;
            self.label(x, y + 8., size, PAPER, killer);
            x += width(size, killer) + 14.;
            self.label(x, y + 11., 12., MUTED, &how);
            x += width(12., &how) + 14.;
            self.label(x, y + 8., size, PAPER, victim);
            y += 36.;
        }
    }

    /// Armour over health in one strip at the bottom centre, clear of both
    /// hands. Supplies sit under the strip with the key that uses them.
    fn vitals_royale(&mut self, s: &State) {
        let r = &s.royale;
        let w = if TOUCH { 500. } else { 560. };
        let x = self.w * 0.5 - w * 0.5;
        let y = self.h - 98.;
        self.plate([x, y, w, 76.], PANEL);
        let armor_max = royale::ARMOR[r.armor_level.min(3) as usize];
        let health_max = s.max_health().max(1);
        let low = s.health * 4 <= health_max;
        // The number, large, in its own cell.
        let n = format!("{}", s.health);
        self.centered(x + 52., y + 14., 38., if low { WARN } else { PAPER }, &n);
        self.centered(x + 52., y + 56., 11., MUTED, "HEALTH");
        self.shape([x + 104., y + 12., 1., 52.], PAPER, 0.18, 0, 0.);
        let bx = x + 120.;
        let bw = w - 136.;
        // Armour: split into its plates so a cracked plate is obvious.
        if armor_max > 0 {
            let plates = (armor_max / 25) as usize;
            let gap = 4.;
            let pw = (bw - gap * (plates as f32 - 1.)) / plates as f32;
            for i in 0..plates {
                let lo = 25 * i as u32;
                let fill = (r.armor.saturating_sub(lo)).min(25) as f32 / 25.;
                self.bar(
                    [bx + i as f32 * (pw + gap), y + 14., pw, 9.],
                    fill,
                    armor_color(r.armor_level),
                );
            }
        } else {
            self.shape([bx, y + 14., bw, 9.], PAPER, 0.06, 0, 0.);
        }
        self.bar(
            [bx, y + 28., bw, 15.],
            s.health as f32 / health_max as f32,
            if low { WARN } else { PAPER },
        );
        // Under the bars: armour grade on the left, supplies on the right.
        let grade = if armor_max > 0 {
            format!(
                "ARMOUR {}  {} / {}",
                ["", "I", "II", "III"][r.armor_level.min(3) as usize],
                r.armor,
                armor_max
            )
        } else {
            "NO ARMOUR".to_owned()
        };
        self.label(
            bx,
            y + 52.,
            13.,
            if armor_max > 0 {
                armor_color(r.armor_level)
            } else {
                MUTED
            },
            &grade,
        );
        let mut sx = bx + bw;
        for (count, name) in [(r.cells, "CELL"), (r.kits, "KIT")] {
            let text = format!("{count} {name}{}", if count == 1 { "" } else { "S" });
            let tw = width(14., &text);
            sx -= tw;
            self.label(
                sx,
                y + 51.,
                14.,
                if count > 0 { PAPER } else { MUTED },
                &text,
            );
            sx -= 18.;
        }
        if r.kits + r.cells > 0 && r.healing == 0 && s.health < health_max {
            let cap = key("G", "HEAL");
            let w = (width(16., cap) + 16.).max(28.);
            self.keycap(sx - w, y + 46., cap);
        }
        if r.healing > 0 {
            let total = if r.heal_kind == royale::ITEM_KIT {
                300.
            } else {
                120.
            };
            let cx = self.w * 0.5;
            let cy = self.h * 0.62;
            self.plate([cx - 130., cy - 8., 260., 50.], PANEL);
            let what = if r.heal_kind == royale::ITEM_KIT {
                "USING KIT"
            } else {
                "USING CELL"
            };
            self.centered(cx, cy, 15., PAPER, what);
            self.bar(
                [cx - 114., cy + 27., 228., 6.],
                1. - r.healing as f32 / total,
                ACCENT,
            );
        }
    }

    /// Two weapon slots and the blade, bottom right, ammo above them.
    fn weapons(&mut self, s: &State) {
        let r = &s.royale;
        let held = s.weapon as usize;
        let guns: Vec<usize> = (0..8)
            .filter(|&i| i != FANG && s.inventory & (1 << i) != 0)
            .chain([FANG])
            .collect();
        // On a phone the right thumb's buttons own the bottom right, so the
        // slots sit in a row above the vitals, with the magazine at their end.
        let (slot_w, slot_h) = if TOUCH { (118., 70.) } else { (136., 88.) };
        let row = slot_w * guns.len() as f32 + 6. * (guns.len() as f32 - 1.);
        let (y, right) = if TOUCH {
            (self.h - 98. - 10. - slot_h, self.w * 0.5 + row * 0.5)
        } else {
            (self.h - 22. - slot_h, self.w - 28.)
        };
        let mut x = right - row;
        let icon = if TOUCH { 34. } else { 46. };
        for &id in &guns {
            let on = id == held;
            self.plate([x, y, slot_w, slot_h], if on { 0.84 } else { 0.42 });
            let rarity = r.rarity[id].min(5) as usize;
            let tone = if id == FANG {
                PAPER
            } else {
                RARITY_COLORS[rarity]
            };
            self.shape(
                [x, y + slot_h - 3., slot_w, 3.],
                tone,
                if on { 1. } else { 0.45 },
                0,
                0.,
            );
            self.shape(
                [x + 18., y + 8., slot_w - 36., icon],
                PAPER,
                if on { 1. } else { 0.42 },
                16 + id as u32,
                0.,
            );
            self.fit(
                x + slot_w * 0.5,
                y + icon + 14.,
                if TOUCH { 13. } else { 14. },
                slot_w - 14.,
                if on { PAPER } else { MUTED },
                royale::gun_name(s.held_gun(id)),
            );
            x += slot_w + 6.;
        }
        // Ammo for the gun in hand: above the slots on a desk, beside them on a phone.
        if held != FANG {
            let (y, right) = if TOUCH {
                (
                    y + 12.,
                    right + 30. + width(46., "000") + width(19., "/ 000"),
                )
            } else {
                (y - 58., right)
            };
            let mag = if s.reload > 0 {
                "--".to_owned()
            } else {
                format!("{}", s.ammo)
            };
            let reserve = format!("/ {}", r.reserve);
            let rw = width(19., &reserve);
            self.label(right - rw, y + 22., 19., MUTED, &reserve);
            let mw = width(46., &mag);
            let low = s.reload == 0 && s.ammo * 4 <= s.capacity();
            self.label(
                right - rw - 10. - mw,
                y,
                46.,
                if low { WARN } else { PAPER },
                &mag,
            );
            let note = if s.reload > 0 {
                Some(("RELOADING", MUTED))
            } else if s.ammo == 0 && r.reserve == 0 {
                Some(("NO AMMO", WARN))
            } else if s.ammo == 0 {
                Some((key("R  RELOAD", "TAP RELOAD"), WARN))
            } else {
                None
            };
            if let Some((note, tone)) = note {
                self.label(
                    right - rw - 10. - mw - width(14., note) - 14.,
                    y + 25.,
                    14.,
                    tone,
                    note,
                );
            }
        }
    }

    /// A heading strip across the top centre. Ticks every 15 degrees, the
    /// cardinal points named, and a teal pip where the next zone lies.
    fn compass(&mut self, s: &State) {
        let cx = self.w * 0.5;
        let y = 22.;
        let half = if TOUCH { 200. } else { 270. };
        let span = 80_f32.to_radians();
        self.plate([cx - half, y, half * 2., 38.], 0.5);
        let heading = s.yaw.rem_euclid(TAU);
        let place = |bearing: f32| -> Option<f32> {
            let rel = (bearing - heading + PI).rem_euclid(TAU) - PI;
            (rel.abs() <= span).then(|| cx + rel / span * (half - 16.))
        };
        for step in 0..24 {
            let deg = step * 15;
            let Some(x) = place((deg as f32).to_radians()) else {
                continue;
            };
            let name = match deg {
                0 => "N",
                45 => "NE",
                90 => "E",
                135 => "SE",
                180 => "S",
                225 => "SW",
                270 => "W",
                315 => "NW",
                _ => "",
            };
            if name.is_empty() {
                self.shape([x - 0.75, y + 6., 1.5, 7.], PAPER, 0.45, 0, 0.);
                let n = format!("{deg}");
                self.centered(x, y + 17., 11., MUTED, &n);
            } else {
                self.shape([x - 1., y + 4., 2., 9.], PAPER, 0.9, 0, 0.);
                self.centered(x, y + 15., 16., PAPER, name);
            }
        }
        // The next zone, when you stand outside it.
        let ring = s.royale.ring;
        let [zx, zy, radius] = if ring.phase == 0 { ring.from } else { ring.to };
        let (dx, dy) = (zx - s.body.x, zy - s.body.y);
        if s.royale.drop == royale::DROP_NONE && dx * dx + dy * dy > radius * radius {
            let bearing = atan2(dx, dy);
            let rel = (bearing - heading + PI).rem_euclid(TAU) - PI;
            let x = cx + rel.clamp(-span, span) / span * (half - 16.);
            self.shape([x - 7., y + 30., 14., 14.], ACCENT, 1., 2, 0.);
        }
        // In the drop, supply caches in view: rich ones in their colour.
        if s.royale.drop != royale::DROP_NONE {
            for (c, at) in s.royale.caches.iter().enumerate() {
                let (dx, dy) = (at[0] - s.body.x, at[1] - s.body.y);
                if dx * dx + dy * dy < 25. * 25. {
                    continue;
                }
                let Some(x) = place(atan2(dx, dy)) else {
                    continue;
                };
                let (d, color) = if c < royale::RICH_CACHES {
                    (12., RARITY_COLORS[5])
                } else {
                    (8., PAPER)
                };
                self.shape([x - d * 0.5, y + 37. - d * 0.5, d, d], color, 0.9, 2, 0.);
            }
        }
        // The reading under the centre.
        let deg = (heading.to_degrees().round() as u32) % 360;
        let n = format!("{deg:03}");
        let w = width(14., &n) + 16.;
        self.shape([cx - 1., y, 2., 8.], ACCENT, 1., 0, 0.);
        self.plate([cx - w * 0.5, y + 40., w, 22.], 0.7);
        self.centered(cx, y + 44., 14., PAPER, &n);
    }

    /// Where the last hit came from: a short bar on a ring round the
    /// reticle, pointing at the shooter. The ring itself never points.
    fn hits(&mut self, s: &State) {
        let r = &s.royale;
        if s.hurt >= 50 || s.health == 0 {
            return;
        }
        let fade = 1. - s.hurt as f32 / 50.;
        let who = r.last_hit_by as usize;
        let Some(o) = r.rivals.get(who) else {
            return;
        };
        if r.ring_hurt > 0 {
            return;
        }
        let rel = atan2(o.x - s.body.x, o.y - s.body.y) - s.yaw;
        let (sn, cs) = (sin(rel), cos(rel));
        let (cx, cy) = (self.w * 0.5, self.h * 0.5);
        let radius = 150.;
        let x = cx + sn * radius;
        let y = cy - cs * radius;
        self.shape([x - 46., y - 5., 92., 10.], WARN, 0.85 * fade, 0, rel);
    }

    /// What is under the reticle and how to take it.
    fn prompt(&mut self, s: &State) {
        let r = &s.royale;
        if r.focus == 0 {
            return;
        }
        let l = r.loot[r.focus as usize - 1];
        let name = match l.kind {
            royale::ITEM_WEAPON if l.value >= 8 => format!(
                "{}  {}",
                royale::gun_name(l.value),
                royale::EXTRA_KINDS[l.value as usize - 8]
            ),
            royale::ITEM_WEAPON => royale::gun_name(l.value).to_owned(),
            royale::ITEM_AMMO => format!("{} ROUNDS", l.value),
            royale::ITEM_ARMOR => format!("ARMOUR  LEVEL {}", l.value),
            royale::ITEM_KIT => "MEDKIT".to_owned(),
            royale::ITEM_CELL => "PATCH CELL".to_owned(),
            _ => return,
        };
        let grade = if l.kind == royale::ITEM_WEAPON || l.kind == royale::ITEM_ARMOR {
            RARITY_NAMES[l.rarity.min(5) as usize]
        } else {
            ""
        };
        let cx = self.w * 0.5;
        let y = self.h * 0.57;
        let w = 18.
            + (width(16., key("F", "TAKE")) + 16.).max(28.)
            + width(19., &name)
            + if grade.is_empty() {
                0.
            } else {
                width(13., grade) + 16.
            }
            + 26.;
        let x = cx - w * 0.5;
        self.plate([x, y, w, 46.], 0.74);
        self.shape(
            [x, y + 43., w, 3.],
            RARITY_COLORS[l.rarity.min(5) as usize],
            1.,
            0,
            0.,
        );
        let kw = self.keycap(x + 9., y + 10., key("F", "TAKE"));
        let mut tx = x + 9. + kw + 12.;
        self.label(tx, y + 12., 19., PAPER, &name);
        tx += width(19., &name) + 16.;
        if !grade.is_empty() {
            self.label(
                tx,
                y + 17.,
                13.,
                RARITY_COLORS[l.rarity.min(5) as usize],
                grade,
            );
        }
    }

    /// One calm line across the top when the ring changes.
    fn banner(&mut self, s: &State) {
        let r = &s.royale;
        if r.banner == 0 || r.ring.phase == 0 {
            return;
        }
        let fade = (r.banner as f32 / 30.).min(1.);
        let title = if r.ring.closing() {
            "THE ZONE IS CLOSING"
        } else {
            "NEW ZONE MARKED"
        };
        let sub = if r.ring.closing() {
            format!(
                "{} SECONDS  ·  {} DAMAGE OUTSIDE",
                r.ring.countdown(),
                r.ring.damage()
            )
        } else {
            format!(
                "CLOSES IN {}  ·  {}",
                clock(r.ring.countdown()),
                key("OPEN THE MAP WITH M", "TAP MAP TO SEE IT")
            )
        };
        let cx = self.w * 0.5;
        let y = 150.;
        let w = width(26., title).max(width(15., &sub)) + 80.;
        self.plate([cx - w * 0.5, y, w, 76.], 0.72 * fade);
        self.shape([cx - w * 0.5, y, w, 3.], ACCENT, fade, 0, 0.);
        self.centered(cx, y + 14., 26., PAPER, title);
        self.centered(cx, y + 49., 15., MUTED, &sub);
    }

    /// Riding and falling: where you are and how to get off.
    fn drop_hud(&mut self, s: &State) {
        let r = &s.royale;
        let cx = self.w * 0.5;
        let y = self.h - 132.;
        match r.drop {
            royale::DROP_RIDE => {
                let title = "THE CARRIER IS CROSSING THE BASIN";
                self.plate([cx - 220., y, 440., 84.], 0.7);
                self.centered(cx, y + 14., 16., PAPER, title);
                let ready = r.clock > 90;
                let line = "JUMP";
                let w = 26. + 10. + width(14., line);
                if ready {
                    let kw = self.keycap(cx - w * 0.5 - 20., y + 44., key("SPACE", "TAP"));
                    self.label(cx - w * 0.5 - 20. + kw + 10., y + 49., 14., PAPER, line);
                } else {
                    self.centered(cx, y + 49., 12., MUTED, "BOARDING");
                }
            }
            _ => {
                let ground = royale::landing(s.body.x, s.body.y, s.body.z);
                let height = (s.body.z - ground).max(0.) as u32;
                let state = if r.drop == royale::DROP_GLIDE {
                    "CANOPY OPEN"
                } else {
                    "FREEFALL"
                };
                self.plate([cx - 130., y, 260., 84.], 0.7);
                self.centered(cx, y + 10., 34., PAPER, &format!("{height} M"));
                // The nearest cache, so a landing can be aimed.
                let near = r
                    .caches
                    .iter()
                    .enumerate()
                    .map(|(c, at)| {
                        let (dx, dy) = (at[0] - s.body.x, at[1] - s.body.y);
                        (sqrt(dx * dx + dy * dy), c < royale::RICH_CACHES)
                    })
                    .fold((f32::MAX, false), |a, b| if b.0 < a.0 { b } else { a });
                if near.0 < f32::MAX {
                    let line = if near.0 < 30. {
                        "OVER A SUPPLY CACHE".to_string()
                    } else if near.1 {
                        format!("RICH CACHE  {} M", near.0 as u32)
                    } else {
                        format!("SUPPLY CACHE  {} M", near.0 as u32)
                    };
                    let color = if near.1 { RARITY_COLORS[5] } else { PAPER };
                    let w = width(13., &line) + 28.;
                    self.plate([cx - w * 0.5, y - 34., w, 26.], 0.7);
                    self.shape([cx - w * 0.5 + 9., y - 25., 8., 8.], color, 0.9, 2, 0.);
                    self.label(cx - w * 0.5 + 21., y - 28., 13., PAPER, &line);
                }
                self.centered(
                    cx,
                    y + 54.,
                    12.,
                    if r.drop == royale::DROP_GLIDE {
                        ACCENT
                    } else {
                        MUTED
                    },
                    state,
                );
            }
        }
    }

    /// Victory, or the place you finished.
    pub(super) fn royale_end(&mut self, s: &State) {
        let r = &s.royale;
        self.shape([0., 0., self.w, self.h], BASE, 0.78, 0, 0.);
        let cx = self.w * 0.5;
        let y = self.h * 0.28;
        let (title, color) = if r.victory {
            ("LAST ONE STANDING".to_owned(), ACCENT)
        } else {
            (format!("#{}", r.placement.max(1)), PAPER)
        };
        self.centered(
            cx,
            y,
            15.,
            MUTED,
            if r.victory { "MATCH WON" } else { "ELIMINATED" },
        );
        self.centered(cx, y + 30., 64., color, &title);
        if !r.victory {
            let killer = r
                .feed
                .iter()
                .find(|l| l.victim == royale::BY_PLAYER)
                .map(|l| l.killer);
            if let Some(by) = killer {
                let how = if by == royale::BY_RING {
                    "THE STORM-WATER TOOK YOU".to_owned()
                } else {
                    format!("BY {}", name_of(by))
                };
                self.centered(cx, y + 108., 15., MUTED, &how);
            }
        }
        let stats = [
            (format!("{}", s.kills), "KILLS"),
            (format!("{}", r.damage_dealt), "DAMAGE"),
            (clock(r.clock / 60), "SURVIVED"),
        ];
        let col = 150.;
        let sx = cx - col * 1.5;
        for (i, (value, label)) in stats.iter().enumerate() {
            let x = sx + col * i as f32;
            self.shape([x + 6., y + 150., col - 12., 1.], PAPER, 0.2, 0, 0.);
            self.centered(x + col * 0.5, y + 166., 28., PAPER, value);
            self.centered(x + col * 0.5, y + 202., 11., MUTED, label);
        }
        if TOUCH && (s.health > 0 || s.hurt >= crate::sim::FALL_IMPACT + super::RETRY_DELAY) {
            // The tap target in handheld.rs: 590 to 720 down, 210 either side.
            let (bx, by, bw, bh) = (cx - 200., 600., 400., 110.);
            self.shape([bx, by, bw, bh], ACCENT, 1., 0, 0.);
            self.centered(cx, by + 36., 34., BASE, "NEW MATCH");
        } else if s.health > 0 || s.hurt >= crate::sim::FALL_IMPACT + super::RETRY_DELAY {
            let line = "NEW MATCH";
            let w = width(14., line) + 60.;
            let kw = self.keycap(cx - w * 0.5, y + 262., "ENTER");
            self.label(cx - w * 0.5 + kw + 10., y + 267., 14., PAPER, line);
        }
    }
}
