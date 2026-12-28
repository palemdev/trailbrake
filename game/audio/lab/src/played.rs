//! The sound of a recording, for looking at what a player heard.

use crate::stage::Take;
use audio::Volumes;
use replay::{Played, Player, Recording, TrackFile};
use tb_types::DT;

pub fn render(path: &str, track_path: &str, rate: u32, frame: f64, volumes: Volumes) -> Result<Take, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let recording = Recording::open(bytes).map_err(|error| format!("{path}: {error}"))?;
    let text = std::fs::read_to_string(track_path).map_err(|error| format!("{track_path}: {error}"))?;
    let road = track::parse_track(&text).map_err(|error| format!("{track_path}: {error}"))?;
    let weather = recording.header().weather;
    let road = road.in_weather(weather);
    let hash = TrackFile::new(track_path, &text, weather).hash;
    let mut player = Player::new(recording, hash, road).map_err(|error| format!("{path}: {error}"))?;
    let mut take = Take::new(player.car(), rate, frame, volumes);
    let mut since = 0.0;
    while let Some(played) = player.advance() {
        if let Played::Tick(result) = played {
            take.has_fault |= result.is_err();
            since += DT;
            if since >= frame - 1e-9 {
                take.play(Some(player.latest()), frame);
                since -= frame;
            }
        }
    }
    if player.divergence().is_some() {
        return Err(format!("{path}: this version drives it differently, so it would sound differently too"));
    }
    Ok(take)
}
