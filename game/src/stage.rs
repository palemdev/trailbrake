//! Images without a window, for `--measure` and `--looks`. No clock takes part in what they show, so every PC draws the
//! same ones.

use crate::bodywork::{Body, CarShapes};
use crate::files::{Built, Making, NewCar};
use crate::loading;
use crate::options::Options;
use crate::paint::Paints;
use crate::painter::{graphics, plant, upload, upload_looks, Painter, Seen, Watch};
use crate::play::scene_of;
use crate::sound;
use hud::Race;
use session::{Jump, OtherCar, PracticeNow, Reading};
use sim::Car;
use tb_backend::{Backend, Config, Error, Stats};
use tb_types::{Aids, CarInfo, Graphics, LapTimes, Phase, Quality, Snapshot};
use timing::Details;
use track::Track;
use view::{Ghost, Placed, Shot};

pub struct Stage {
    pub backend: Backend,
    pub painter: Painter,
    pub car: Car,
    pub info: CarInfo,
    /// Of the car as it was read.
    pub body: Body,
    pub track: Track,
    /// What `show_track` still has to upload.
    built: Option<Built>,
    pub size: (u32, u32),
    /// Another car in the picture.
    pub ghost: Option<Ghost>,
    /// Of a race.
    pub others: Vec<OtherCar>,
    pub paints: Paints,
    /// Against the ghost, for the displays.
    pub race: Race,
    /// In place of the camera on the car.
    pub shot: Option<Shot>,
    /// For the views that don't have their own.
    pub usual: Graphics,
    /// The last image.
    pub rgba: Vec<u8>,
}

impl Stage {
    /// It shows the endless plane until `show_track`. `making` is there, since the options ask for a track.
    pub fn open(
        options: &Options,
        car: NewCar,
        making: Option<Making<Built>>,
        size: (u32, u32),
    ) -> Result<Stage, String> {
        let Some(making) = making else { return Err(String::from("there is no track")) };
        let (width, height) = size;
        let config = Config {
            width,
            height,
            audio_rate: sound::RATE,
            validation: options.validation,
            headless: true,
            audio: false,
            vsync: false,
            fullscreen: false,
        };
        let mut backend = match Backend::start(&config, &options.name, &options.shaders) {
            Ok(backend) => backend,
            Err(Error::File) => return Err(format!("the shaders in {} are missing or damaged", options.shaders)),
            Err(error) => return Err(format!("can't start the graphics: {error:?}")),
        };
        // The same on every PC, unless an option says otherwise.
        let usual = match options.graphics.quality {
            Some(_) => options.graphics,
            None => Graphics { quality: Some(Quality::Medium), ..options.graphics },
        };
        backend.set_graphics(usual).map_err(graphics)?;
        let NewCar { car, info, shapes, .. } = car;
        let body = shapes.body.clone();
        let painter = Painter::new(&mut backend, &info, shapes)?;
        let built = making.take()?;
        let track = built.track.track.clone();
        let rgba = vec![0u8; width as usize * height as usize * 4];
        let (ghost, others, race, shot) = (None, Vec::new(), Race::NONE, None);
        let paints = Paints::new(None, 0);
        Ok(Stage { backend, painter, car, info, body, track, built: Some(built), size, ghost, others, paints, race, shot, usual, rgba })
    }

    pub fn show_track(&mut self) -> Result<(), String> {
        let Some(Built { track, mut pieces, trees, looks: Some(looks) }) = self.built.take() else { return Ok(()) };
        let (looks, _) = upload_looks(&mut self.backend, looks)?;
        let woods = plant(&looks, &track, trees, &mut pieces);
        let mut scenery = Vec::new();
        while let Some(piece) = pieces.pop() {
            let mesh = upload(&mut self.backend, &piece.shape)?;
            scenery.push(Placed { mesh, origin: piece.origin, radius: piece.radius, casts: piece.casts, flags: piece.flags });
        }
        let outline = loading::outline_of(&self.track);
        self.painter.show_track(self.track.clone(), scenery, woods, outline);
        Ok(())
    }

    /// Gives the car its own body or the made-up one, if it has the other.
    pub fn dress(&mut self, is_made_up: bool) -> Result<(), String> {
        let body = if is_made_up { Body::made_up() } else { self.body.clone() };
        if self.painter.body().model.is_none() == body.model.is_none() {
            return Ok(());
        }
        let shapes = CarShapes { shapes: body.shapes(&self.info), body };
        let look = self.painter.prepare(&mut self.backend, &self.info, shapes, None).map_err(graphics)?;
        self.painter.change_car(&mut self.backend, look)
    }

    /// Draws the car as `latest` has it. `seconds` is the time since the last image, for the camera's springs.
    pub fn draw(
        &mut self,
        latest: &Snapshot,
        laps: Option<LapTimes>,
        has_display: bool,
        seconds: f64,
    ) -> Result<Stats, String> {
        let reading = Reading {
            previous: *latest,
            latest: *latest,
            share: 1.0,
            phase: Phase::Running,
            laps,
            details: Details::NONE,
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
            race: None,
            practice: PracticeNow::Off,
            wheel: None,
            test: None,
        };
        let seen = Seen {
            reading: &reading,
            laps,
            race: self.race,
            race_view: None,
            ghost: self.ghost.clone(),
            names: &[],
            table: None,
            others: &self.others,
            practice: None,
            aids: Aids::ALL,
            followed: None,
            is_automatic: false,
            force: None,
            rim: None,
            paints: self.paints,
            has_display,
            watch: self.shot.map(|shot| Watch { shot: Some(shot), is_missing: false, told: None }),
        };
        // What this image will have.
        self.painter.quality = self.backend.stats().map_err(graphics)?.wanted_quality();
        let painted = self.painter.paint(&seen, seconds, 60.0, self.size);
        let (width, height) = self.size;
        self.backend.draw_offscreen(width, height, &scene_of(&painted), &mut self.rgba).map_err(graphics)?;
        self.backend.stats().map_err(graphics)
    }

    /// With the count of validation errors for the report.
    pub fn close(self) -> Result<u64, String> {
        let errors = self.backend.stats().map_err(graphics)?.validation_errors;
        self.backend.close().map_err(|error| format!("the backend didn't end well: {error:?}"))?;
        Ok(errors)
    }
}
