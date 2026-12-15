# Battle royale plan

Working title: to be chosen by Leo. Base: the OVERSLOP basin, movement and renderer (see NOTICE.md).

## The rule for references

Apex Legends, PUBG, Fortnite and CS:GO Danger Zone are studied for **mechanics, pacing, readability
and layout principles** only. No names, characters, logos, art, icons, sounds, maps or distinctive
look are copied. Every weapon, item, place and sound here is our own, built on the basin's own world.

## What comes from where, and how it becomes ours

| Idea | Reference it is studied from | Our version |
| --- | --- | --- |
| A flight path across the map, jump when you choose, steer the fall | PUBG, Fortnite | The basin's airships become the carrier. You dive from the hull and can grapple to brake. |
| A ring that shrinks in timed phases, next ring shown early, damage rising each phase | PUBG | The King's storm-water rises; phases tuned for a 1 km² map and 30–40 players. |
| A tablet map with sectors, warnings and paid supply drops | Danger Zone | The existing credit economy pays for a supply call from the Build menu. |
| Colour tiers for loot rarity, a dropped cache on death, fast looting | Apex | Five tiers with our own palette; a fallen player leaves a cache you can open. |
| Floor loot in rooms, armour levels, slow heals | PUBG | Loot spawns on floors and shelves inside buildings; armour plates; heals take time. |
| Movement-led fights, slides, vertical play | Apex, Fortnite | Already in the base game: slide, wall run, grapple, mantle. |
| Compass strip, alive counter, ping, kill feed | All four, as a genre convention | Our own layout, type and icon set (see UI rules). |

## Match flow

Main menu → loadout and settings → match start on the airship → drop → loot → zone phases →
last player standing → results screen (placement, kills, damage, time) → back to menu.

## Game systems

- **Players:** 1 human + 39 bots by default. Every player, human or bot, is the same `Agent`
  driven by an input frame each tick. Bots write input frames; the human's come from the device.
  This keeps the 60 Hz deterministic sim ready for online lockstep or server play later.
- **Weapons:** ten archetypes with original names: sidearm, machine pistol, SMG, carbine,
  battle rifle, LMG, pump shotgun, marksman rifle, bolt rifle, launcher. Four ammo types.
  Tiers change damage, handling and magazine, not just a colour.
- **Inventory:** two weapon slots, a sidearm slot, armour, helmet, backpack size, heals, throwables.
- **Buildings:** enterable shells with doors, windows, stairs and floors placed on the existing lots,
  so the map keeps its look but gains interiors worth looting.
- **Creatures:** the small machines from the original become neutral. They wander and scatter
  from gunfire, and never attack.
- **Bots:** loot first, rotate ahead of the zone, hear gunfire, use cover, peek, retreat to heal,
  third-party fights. Skill tiers set reaction time and aim error so fights feel fair.

## UI rules (against the "generated" look)

One accent colour plus rarity colours, no glow on everything, no gradients behind text, one type
family at four sizes, an 8 px grid, real pictograms instead of letters in boxes, motion only where
it tells you something (damage, pickup, ring timer). Every screen is checked in `./game inspect`.

## Sound rules

Gunshots in layers (mechanism, body, tail) with distance and indoor variants, footsteps by surface,
the ring's sound rising with each phase, short UI clicks. Replace the synthetic beeps first.

## Stages

1. Repo, build check, this plan.
2. Match core: agents, health and armour, weapons, loot, inventory, the ring, death and win.
3. Bots and neutral creatures.
4. The airship drop and building interiors.
5. HUD, menus and results screen.
6. Sound.
7. Playtest and polish.
