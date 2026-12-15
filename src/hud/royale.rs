//! The match HUD. Flat panels, one accent (the storm-water teal), rarity
//! colours only where they mean something, numbers large and labels small.
//! Nothing here leans, glows or shouts.
use super::Hud;
use crate::{
    arsenal::FANG,
    render::{project, width},
    royale::{self, name_of, Royale, RARITY_COLORS, RARITY_NAMES},
    sim::NAMES,
    State,
};
use exact_game_core::math::sqrt;

pub(super) const BASE: u32 = 0x0D1015;
pub(super) const PAPER: u32 = 0xEEF0F2;
pub(super) const MUTED: u32 = 0x8C959F;
pub(super) const ACCENT: u32 = 0x38C9C0;
pub(super) const WARN: u32 = 0xF0644F;

const PANEL: f32 = 0.62;

fn clock(seconds: u32) -> String {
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
        let size = 15.;
        let w = (width(size, key) + 14.).max(26.);
        self.shape([x, y, w, 26.], PAPER, 0.92, 0, 0.);
        self.centered(x + w * 0.5, y + 5., size, BASE, key);
        w
    }

    pub(super) fn royale(&mut self, s: &State, aspect: f32) {
        let r = &s.royale;
        if r.drop != royale::DROP_NONE {
            self.drop_hud(s);
            self.counters(s);
            self.feed(r);
            return;
        }
        self.numbers(s, aspect);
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
        let mut x = self.w - 24.;
        for (value, label) in [(s.kills as usize, "KILLS"), (alive, "ALIVE")] {
            let n = format!("{value}");
            let w = width(26., &n).max(width(11., label)) + 28.;
            x -= w;
            self.plate([x, y, w, 56.], PANEL);
            self.centered(x + w * 0.5, y + 7., 26., PAPER, &n);
            self.centered(x + w * 0.5, y + 37., 11., MUTED, label);
            x -= 6.;
        }
    }

    /// Ring state and the way to safety, under the counters.
    fn zone(&mut self, s: &State) {
        let r = &s.royale;
        let ring = r.ring;
        let x = self.w - 24.;
        let y = 88.;
        let (line, color) = if ring.phase == 0 {
            let wait = (20 * 60u32).saturating_sub(r.clock).div_ceil(60);
            (format!("ZONE CALLED IN {}", clock(wait)), PAPER)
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
        let size = 14.;
        let w = width(size, &line) + 24.;
        self.plate([x - w, y, w, 28.], PANEL);
        self.label(x - w + 12., y + 7., size, color, &line);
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
                format!("NEXT ZONE {} M", out as u32)
            };
            let w = width(13., &line) + 24.;
            self.plate([x - w, y + 32., w, 26.], PANEL);
            self.label(
                x - w + 12.,
                y + 38.,
                13.,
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
                NAMES[line.gun.min(7) as usize].to_owned()
            };
            let size = 13.;
            let mine = line.killer == royale::BY_PLAYER || line.victim == royale::BY_PLAYER;
            let w = width(size, killer) + width(11., &how) + width(size, victim) + 48.;
            self.plate([24., y, w, 26.], PANEL * fade);
            if mine {
                self.shape([24., y, 3., 26.], ACCENT, fade, 0, 0.);
            }
            let mut x = 36.;
            self.label(x, y + 6., size, PAPER, killer);
            x += width(size, killer) + 12.;
            self.label(x, y + 8., 11., MUTED, &how);
            x += width(11., &how) + 12.;
            self.label(x, y + 6., size, PAPER, victim);
            y += 30.;
        }
    }

    /// Armour above health, bottom left. Supplies under them.
    fn vitals_royale(&mut self, s: &State) {
        let r = &s.royale;
        let x = 24.;
        let y = self.h - 104.;
        let w = 300.;
        self.plate([x, y, w + 24., 80.], PANEL);
        let armor_max = royale::ARMOR[r.armor_level.min(3) as usize];
        let health_max = s.max_health().max(1);
        // Armour: split into its plates so a cracked plate is obvious.
        if armor_max > 0 {
            let plates = (armor_max / 25) as usize;
            let gap = 3.;
            let pw = (w - gap * (plates as f32 - 1.)) / plates as f32;
            for i in 0..plates {
                let lo = 25 * i as u32;
                let fill = (r.armor.saturating_sub(lo)).min(25) as f32 / 25.;
                self.bar(
                    [x + 12. + i as f32 * (pw + gap), y + 12., pw, 7.],
                    fill,
                    armor_color(r.armor_level),
                );
            }
        } else {
            self.label(x + 12., y + 9., 10., MUTED, "NO ARMOUR");
        }
        let low = s.health * 4 <= health_max;
        self.bar(
            [x + 12., y + 25., w, 12.],
            s.health as f32 / health_max as f32,
            if low { WARN } else { PAPER },
        );
        self.label(x + 12., y + 44., 22., PAPER, &format!("{}", s.health));
        if r.armor > 0 {
            let at = x + 20. + width(22., &format!("{}", s.health));
            self.label(
                at,
                y + 51.,
                13.,
                armor_color(r.armor_level),
                &format!("+{}", r.armor),
            );
        }
        // Supplies: kits and cells, and the heal in progress.
        let mut sx = x + w + 12.;
        for (count, name) in [(r.cells, "CELL"), (r.kits, "KIT")] {
            let text = format!("{count} {name}");
            let tw = width(13., &text);
            sx -= tw;
            self.label(
                sx,
                y + 50.,
                13.,
                if count > 0 { PAPER } else { MUTED },
                &text,
            );
            sx -= 16.;
        }
        if r.kits + r.cells > 0 && r.healing == 0 && s.health < health_max {
            let kw = self.keycap(sx - 30., y + 45., "G");
            let _ = kw;
        }
        if r.healing > 0 {
            let total = if r.heal_kind == royale::ITEM_KIT {
                300.
            } else {
                120.
            };
            let cx = self.w * 0.5;
            let cy = self.h * 0.64;
            self.plate([cx - 110., cy - 6., 220., 40.], PANEL);
            let what = if r.heal_kind == royale::ITEM_KIT {
                "USING KIT"
            } else {
                "USING CELL"
            };
            self.centered(cx, cy, 12., PAPER, what);
            self.bar(
                [cx - 98., cy + 20., 196., 5.],
                1. - r.healing as f32 / total,
                PAPER,
            );
        }
    }

    /// Two weapon slots and the blade, bottom right, ammo beside them.
    fn weapons(&mut self, s: &State) {
        let r = &s.royale;
        let held = s.weapon as usize;
        let slot_w = 112.;
        let y = self.h - 104.;
        let right = self.w - 24.;
        let guns: Vec<usize> = (0..8)
            .filter(|&i| i != FANG && s.inventory & (1 << i) != 0)
            .chain([FANG])
            .collect();
        let mut x = right - slot_w * guns.len() as f32 - 6. * (guns.len() as f32 - 1.);
        for &id in &guns {
            let on = id == held;
            self.plate([x, y, slot_w, 80.], if on { 0.82 } else { 0.45 });
            let rarity = r.rarity[id].min(5) as usize;
            let tone = if id == FANG {
                PAPER
            } else {
                RARITY_COLORS[rarity]
            };
            self.shape(
                [x, y + 77., slot_w, 3.],
                tone,
                if on { 1. } else { 0.5 },
                0,
                0.,
            );
            self.shape(
                [x + 16., y + 8., slot_w - 32., 40.],
                PAPER,
                if on { 1. } else { 0.5 },
                16 + id as u32,
                0.,
            );
            self.fit(
                x + slot_w * 0.5,
                y + 54.,
                11.,
                slot_w - 12.,
                if on { PAPER } else { MUTED },
                NAMES[id],
            );
            x += slot_w + 6.;
        }
        // Ammo for the gun in hand.
        if held != FANG {
            let y = y - 46.;
            let mag = if s.reload > 0 {
                "--".to_owned()
            } else {
                format!("{}", s.ammo)
            };
            let reserve = format!("/ {}", r.reserve);
            let rw = width(15., &reserve);
            self.label(right - rw, y + 16., 15., MUTED, &reserve);
            let mw = width(34., &mag);
            let low = s.reload == 0 && s.ammo * 4 <= s.capacity();
            self.label(
                right - rw - 8. - mw,
                y,
                34.,
                if low { WARN } else { PAPER },
                &mag,
            );
            if s.reload > 0 {
                self.label(
                    right - rw - 8. - mw - width(12., "RELOADING") - 10.,
                    y + 18.,
                    12.,
                    MUTED,
                    "RELOADING",
                );
            } else if s.ammo == 0 && r.reserve == 0 {
                self.label(
                    right - rw - 8. - mw - width(12., "NO AMMO") - 10.,
                    y + 18.,
                    12.,
                    WARN,
                    "NO AMMO",
                );
            }
        }
    }

    /// What is under the reticle and how to take it.
    fn prompt(&mut self, s: &State) {
        let r = &s.royale;
        if r.focus == 0 {
            return;
        }
        let l = r.loot[r.focus as usize - 1];
        let name = match l.kind {
            royale::ITEM_WEAPON => NAMES[l.value.min(7) as usize].to_owned(),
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
        let w = 40.
            + width(15., &name)
            + if grade.is_empty() {
                0.
            } else {
                width(11., grade) + 14.
            }
            + 24.;
        let x = cx - w * 0.5;
        self.plate([x, y, w, 40.], 0.72);
        self.shape(
            [x, y + 37., w, 3.],
            RARITY_COLORS[l.rarity.min(5) as usize],
            1.,
            0,
            0.,
        );
        let kw = self.keycap(x + 7., y + 7., "F");
        let mut tx = x + 7. + kw + 10.;
        self.label(tx, y + 12., 15., PAPER, &name);
        tx += width(15., &name) + 14.;
        if !grade.is_empty() {
            self.label(
                tx,
                y + 15.,
                11.,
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
                "CLOSES IN {}  ·  OPEN THE MAP WITH M",
                clock(r.ring.countdown())
            )
        };
        let cx = self.w * 0.5;
        let y = 140.;
        let w = width(20., title).max(width(12., &sub)) + 64.;
        self.plate([cx - w * 0.5, y, w, 62.], 0.7 * fade);
        self.shape([cx - w * 0.5, y, w, 2.], ACCENT, fade, 0, 0.);
        self.centered(cx, y + 12., 20., PAPER, title);
        self.centered(cx, y + 39., 12., MUTED, &sub);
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
                    let kw = self.keycap(cx - w * 0.5 - 20., y + 44., "SPACE");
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
        if s.health > 0 || s.hurt >= crate::sim::FALL_IMPACT + super::RETRY_DELAY {
            let line = "NEW MATCH";
            let w = width(14., line) + 60.;
            let kw = self.keycap(cx - w * 0.5, y + 262., "ENTER");
            self.label(cx - w * 0.5 + kw + 10., y + 267., 14., PAPER, line);
        }
    }
}
