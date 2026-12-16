//! Play the start of a royale match with the phone controls and save RGBA
//! frames of each screen: the carrier, the fall, the ground, the map and the
//! results. Arguments are the output directory, pixel width and pixel height.
use game::handheld::Phase;
use overslop_mobile::{display::Display, play::Play};
use std::path::Path;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [dir, w, h] = args.as_slice() else {
        return Err("fix: pass a directory, width and height".into());
    };
    let size = [w, h].map(|n| n.parse::<u32>().unwrap_or(0));
    if size.contains(&0) {
        return Err("fix: supply positive width and height".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut surface = Display::headless(size)?;
    let mut play = Play::new(0, size, Default::default())?;
    let width = size[0] as f32 * 900. / size[1] as f32;
    let cx = width * 0.5;
    let edge = if width > 1800. { 110. } else { 0. };
    let bottom = if edge > 0. { 38. } else { 0. };
    play.resize(size, [width, 900.], [edge, 0., edge, bottom])?;
    let right = width - edge;
    let mut shot = |play: &mut Play, name: &str| -> Result<(), String> {
        let rgba = surface.read(play.frame()?)?;
        let path = Path::new(dir).join(format!("{name}.rgba"));
        std::fs::write(path, &rgba).map_err(|e| e.to_string())?;
        let s = play.state();
        eprintln!(
            "{name} @ {} HP {} drop {} phase {}",
            s.time, s.health, s.royale.drop, s.royale.phase
        );
        Ok(())
    };
    let tap = |play: &mut Play, x, y| -> Result<(), String> {
        play.touch(0, Phase::Down, [x, y]);
        play.touch(0, Phase::Up, [x, y]);
        play.tick()?;
        Ok(())
    };
    let run = |play: &mut Play, n: u32| -> Result<(), String> {
        for _ in 0..n {
            play.tick()?;
        }
        Ok(())
    };
    play.tick()?;
    shot(&mut play, "cover")?;
    tap(&mut play, cx, 640.)?;
    run(&mut play, 200)?;
    shot(&mut play, "carrier")?;
    // Jump, at the button's place in handheld.rs.
    tap(&mut play, right - 85., 403. - bottom * 0.4)?;
    run(&mut play, 120)?;
    shot(&mut play, "fall")?;
    for _ in 0..90 {
        run(&mut play, 60)?;
        if play.state().royale.drop == game::royale::DROP_NONE {
            break;
        }
    }
    run(&mut play, 30)?;
    shot(&mut play, "ground")?;
    tap(&mut play, right - 76., 69.)?;
    assert!(play.state().map, "the map button opens the map");
    run(&mut play, 30)?;
    shot(&mut play, "map")?;
    tap(&mut play, cx, 450.)?;
    run(&mut play, 1200)?;
    shot(&mut play, "later")?;
    for _ in 0..600 {
        run(&mut play, 60)?;
        let s = play.state();
        if s.royale.phase == game::royale::PHASE_OVER {
            break;
        }
    }
    run(&mut play, 200)?;
    shot(&mut play, "end")?;
    Ok(())
}
