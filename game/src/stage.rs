//! Images without a window, for `--measure` and `--looks`. No clock takes part in what they show, so every PC draws the
//! same ones.

use crate::bodywork::{Body, CarShapes};
use crate::files::{self, Built, Making, NewCar};
use crate::options::Options;
use crate::paint::Paints;
use crate::painter::{graphics, plant, upload, upload_looks, upload_photo, upload_pools, Painter, Seen, Watch};
use crate::play::scene_of;
use crate::sound;
use hud::Race;
use session::{Jump, OtherCar, PracticeNow, Reading};
use sim::Car;
use std::time::Instant;
use tb_backend::{Backend, Config, Error, Stats};
use tb_types::{Aids, CarInfo, Graphics, LapTimes, Phase, Quality, Snapshot};
use timing::Details;
use track::Track;
use view::{Dash, Ghost, Placed, Shot};

pub struct Stage {
    pub backend: Backend,
    pub painter: Painter,
    pub set: Set,
    /// What `show_track` still has to upload.
    built: Option<Built>,
}

/// What stands before the camera. The test of the graphics card in the running game has one too.
pub struct Set {
    pub car: Car,
    pub info: CarInfo,
    /// Of the car as it was read.
    pub body: Body,
    pub track: Track,
    pub size: (u32, u32),
    /// Another car in the picture.
    pub ghost: Option<Ghost>,
    /// The racing line on the road.
    pub dashes: Vec<Dash>,
    /// Of a race.
    pub others: Vec<OtherCar>,
    pub paints: Paints,
    /// Against the ghost, for the displays.
    pub race: Race,
    /// In place of the camera on the car.
    pub shot: Option<Shot>,
    /// For the views that don't have their own.
    pub usual: Graphics,
    /// How long the processor took to say what is in the last image, in seconds.
    pub list_time: f64,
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
            headset: false,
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
        let mut painter = Painter::new(&mut backend, &info, shapes)?;
        painter.hour = options.hour.unwrap_or(view::AFTERNOON);
        painter.weather = options.weather;
        let built = making.take()?;
        let track = built.track.track.clone();
        let set = Set::new(car, info, body, track, size, usual);
        Ok(Stage { backend, painter, set, built: Some(built) })
    }

    pub fn show_track(&mut self) -> Result<(), String> {
        let Some(Built { track, mut pieces, trees, posts, pools, looks: Some(looks), photo }) = self.built.take() else { return Ok(()) };
        let (looks, _) = upload_looks(&mut self.backend, looks)?;
        self.painter.has_photo = looks.has_photo();
        self.set.usual = self.painter.graphics(self.set.usual);
        self.backend.set_graphics(self.set.usual).map_err(graphics)?;
        let photo = upload_photo(&mut self.backend, photo)?;
        let woods = plant(&looks, &photo, &track, trees, &mut pieces);
        let mut scenery = Vec::new();
        while let Some(piece) = pieces.pop() {
            let mesh = upload(&mut self.backend, &piece.shape)?;
            scenery.push(Placed { mesh, origin: piece.origin, radius: piece.radius, level: piece.level, casts: piece.casts, flags: piece.flags, when: crate::painter::when(piece.when) });
        }
        let pools = upload_pools(&mut self.backend, pools)?;
        let outline = files::outline_of(&self.set.track);
        self.painter.show_track(self.set.track.clone(), scenery, woods, photo, posts, pools, outline);
        Ok(())
    }

    /// As `Set::draw`.
    pub fn draw(
        &mut self,
        latest: &Snapshot,
        laps: Option<LapTimes>,
        has_display: bool,
        seconds: f64,
    ) -> Result<Stats, String> {
        self.set.draw(&mut self.backend, &mut self.painter, latest, laps, has_display, seconds)
    }

    /// With the count of validation errors for the report.
    pub fn close(self) -> Result<u64, String> {
        let errors = self.backend.stats().map_err(graphics)?.validation_errors;
        self.backend.close().map_err(|error| format!("the backend didn't end well: {error:?}"))?;
        Ok(errors)
    }
}

impl Set {
    /// `usual` is in use already.
    pub fn new(car: Car, info: CarInfo, body: Body, track: Track, size: (u32, u32), usual: Graphics) -> Set {
        let rgba = vec![0u8; size.0 as usize * size.1 as usize * 4];
        let (ghost, others, race, shot) = (None, Vec::new(), Race::NONE, None);
        Set { car, info, body, track, size, ghost, dashes: Vec::new(), others, paints: Paints::new(None, 0), race, shot, usual, list_time: 0.0, rgba }
    }

    /// Of the next images.
    pub fn resize(&mut self, size: (u32, u32)) {
        if size != self.size {
            self.size = size;
            self.rgba = vec![0u8; size.0 as usize * size.1 as usize * 4];
        }
    }

    /// Gives the car its own body or the made-up one, if it has the other.
    pub fn dress(&self, backend: &mut Backend, painter: &mut Painter, is_made_up: bool) -> Result<(), String> {
        let body = if is_made_up { Body::made_up() } else { self.body.clone() };
        if painter.body().model.is_none() == body.model.is_none() {
            return Ok(());
        }
        let shapes = CarShapes { shapes: body.shapes(&self.info), body };
        let look = painter.prepare(backend, &self.info, shapes, None).map_err(graphics)?;
        painter.change_car(backend, look)
    }

    /// Draws the car as `latest` has it. `seconds` is the time since the last image, for the camera's springs.
    pub fn draw(
        &mut self,
        backend: &mut Backend,
        painter: &mut Painter,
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
            has_car: true,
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
            dashes: self.dashes.clone(),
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
        painter.quality = backend.stats().map_err(graphics)?.wanted_quality();
        let began = Instant::now();
        let painted = painter.paint(&seen, seconds, 60.0, self.size);
        self.list_time = began.elapsed().as_secs_f64();
        let (width, height) = self.size;
        backend.draw_offscreen(width, height, &scene_of(&painted), &mut self.rgba).map_err(graphics)?;
        backend.stats().map_err(graphics)
    }
}
