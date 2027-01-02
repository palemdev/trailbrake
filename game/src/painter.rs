//! All that turns a reading into a frame, and what the GPU has for it.

use effects::{Driven, Effects};
use caption::{Captions, Choice, Graphic, Story};
use canvas::{Area, Canvas};
use hud::{Arranged, Corner, DASH_HEIGHT, DASH_WIDTH, Force, Hud, Layout, Part, Parts, Practice, Race, RaceView, Sketch, Style, Table};
use math::{UP, Vec3, ZERO};
use pages::arrange::Desk;
use session::{OtherCar, Reading};
use tb_backend::{Backend, Error};
use tb_types::{Aids, CarInfo, Finish, Graphics, Headset, Images, LapTimes, Material, Mesh, Phase, Quad, Quality, Shape, Texture, Weather};
use crate::files::{NewLooks, NewPhoto, NewTrack};
use scenery::{post_for, ImageFile, Piece, Post, Tree, TreeShape};
use track::Track;
use view::{Angle, Dash, Fit, Ghost, Head, Kind, Middle, Monitors, Other, Picture, Placed, Puddle, Seat, Shot, Sign, Viewer, Woods, World};

use crate::angles::ANGLES;
use crate::bodywork::{Body, CarShapes};
use crate::complain;
use crate::nearby;
use crate::online;
use crate::paint::Paints;

/// One car's camera, display and meshes.
pub struct Look {
    viewer: Viewer,
    hud: Hud,
    meshes: view::CarShapes<Mesh>,
    pub body: Body,
    /// The camera is beside the track.
    is_beside: bool,
}

/// What every picture needs, whatever the car and the track.
#[derive(Clone)]
pub struct Common {
    letters: Texture,
    world: World<Mesh>,
    signs: Vec<Mesh>,
}

/// What the graphics card has of the world for any track.
#[derive(Clone)]
pub struct Looks {
    /// Without the holes of their sheets, people and leaves would be solid squares.
    has_sheets: bool,
    /// Empty if trees are plain.
    kinds: Vec<Kind>,
    /// The photographed one, without which nobody is offered the quality "photo".
    has_sky: bool,
}

/// What it has of one track alone, for the quality "photo".
#[derive(Default)]
pub struct Photo {
    kinds: Vec<Kind>,
    trees: Vec<view::Tree>,
    are_all: bool,
    /// What `Light::scans` says of the track's sheets.
    scans: f32,
    left_out: u16,
    /// See `photo::wear`. 0 without any sheets.
    wear: f32,
}

impl Looks {
    pub fn has_woods(&self) -> bool {
        !self.kinds.is_empty()
    }

    pub fn has_photo(&self) -> bool {
        self.has_sky
    }
}

pub struct Painter {
    /// Of the session's car.
    own: Look,
    /// Of another drive's car, which a page shows in its place.
    guest: Option<Look>,
    /// Of the opponents of a car that isn't theirs. It stays for all later races with such a car.
    rivals: Option<Look>,
    letters: Texture,
    world: World<Mesh>,
    /// `canvas::shapes`, for the display in a car.
    signs: Vec<Mesh>,
    /// How many meshes the graphics card has for cars.
    car_meshes: usize,
    /// What the scenery shows, for the camera and the shadows.
    track: Option<Track>,
    scenery: Vec<Placed>,
    woods: Woods,
    photo: Photo,
    outline: Vec<Vec3>,
    /// Cameras beside the track.
    posts: Vec<Post>,
    pools: Option<view::Pools>,
    /// Of every display.
    pub style: Style,
    /// What the player wants to see of the display, and how large it is: 1 as it was made. A headset has another size.
    pub parts: Parts,
    /// To the server, in ms.
    pub ping: Option<u32>,
    pub size: f64,
    /// Where they have put its parts: in the window, and in a headset.
    pub layouts: [Layout; 2],
    /// The parts that they arrange now, and the one that they move.
    pub arranged: Option<(&'static [Part], Part)>,
    /// What belongs over the page then, from the last picture.
    pub arrangement: Vec<Quad>,
    /// Of the display in the last picture, in pixels.
    display: (u32, u32),
    /// A page is open. It has the notice then, also while the car rolls on behind it.
    pub is_behind_page: bool,
    /// The player wants to see the radar.
    pub has_radar: bool,
    /// The same for the mirror, which is there as long as there are other cars.
    pub has_mirror: bool,
    /// Three beside each other, or `None` for one.
    pub monitors: Option<Monitors>,
    /// Whoever wears a headset. The picture then has the size of `view::PANE`, whatever the window has.
    pub head: Option<Head>,
    pub fit: Fit,
    /// The same of whoever looks at a monitor.
    pub seat: Seat,
    /// The time of day, from 0 to 24.
    pub hour: f64,
    /// It shows at once, also while the road is still that of another one.
    pub weather: Weather,
    /// Where water stands on the track, and in which weather that is.
    puddles: (Weather, Vec<Puddle>),
    /// The gauges are on the screen also while the car's own display is in the picture.
    pub has_gauges: bool,
    /// What the last picture had, for the report: the car's livery, the player's own, and whether the gauges were on the
    /// screen.
    pub shown: (&'static str, &'static str, bool),
    /// The livery of the last kept lap or drive in the picture.
    pub watched: Option<&'static str>,
    /// That the graphics card draws with.
    pub quality: Quality,
    /// This copy of the game has the files for the quality "photo", which any track then has the light of.
    pub has_photo: bool,
    /// For viewers of a race.
    captions: Captions,
    /// What the cars of the opponents are, unless they are like the session's.
    rivals_info: Option<CarInfo>,
    /// Smoke, dust and marks, of all cars on this track.
    effects: Effects,
    /// The same of another drive, which `guest` shows.
    guest_effects: Effects,
    /// For pictures without a drive: all cars look as if they had locked their wheels for a while, or had come fast in the wet.
    is_braking: bool,
    /// What it shows of the air.
    pub air: view::Air,
}

/// What one frame shows.
pub struct Painted {
    pub picture: Picture,
    pub quads: Vec<Quad>,
}

impl Painter {
    pub fn new(backend: &mut Backend, car: &CarInfo, shapes: CarShapes) -> Result<Painter, String> {
        let letters = canvas::letters();
        let letters = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(graphics)?;
        let world = view::world().try_map(|shape| upload(backend, &shape))?;
        let mut signs = Vec::new();
        for shape in canvas::shapes() {
            signs.push(upload(backend, &shape)?);
        }
        Painter::with(backend, Common { letters, world, signs }, car, shapes)
    }

    /// With what the one before gave back.
    pub fn with(backend: &mut Backend, common: Common, car: &CarInfo, shapes: CarShapes) -> Result<Painter, String> {
        let Common { letters, world, signs } = common;
        let mut car_meshes = 0;
        let CarShapes { shapes, body } = shapes;
        let meshes = upload_car(backend, &mut car_meshes, shapes, None).map_err(graphics)?;
        let own = Look::new(car, meshes, body, letters, &world);
        let mut painter = Painter {
            own,
            guest: None,
            rivals: None,
            letters,
            world,
            signs,
            car_meshes,
            track: None,
            scenery: Vec::new(),
            woods: Woods::default(),
            photo: Photo::default(),
            outline: Vec::new(),
            posts: Vec::new(),
            pools: None,
            style: Style { is_mph: false, has_frame_rate: true, throttle: String::new() },
            parts: Parts::ALL,
            ping: None,
            size: 1.0,
            layouts: [Layout::USUAL; 2],
            arranged: None,
            arrangement: Vec::new(),
            display: (0, 0),
            is_behind_page: false,
            has_radar: true,
            has_mirror: true,
            monitors: None,
            head: None,
            fit: Fit::STANDARD,
            seat: Seat::STANDARD,
            hour: view::AFTERNOON,
            weather: Weather::Dry,
            puddles: (Weather::Dry, Vec::new()),
            has_gauges: true,
            shown: ("none", "none", true),
            watched: None,
            quality: Quality::Medium,
            has_photo: false,
            captions: Captions::new(letters),
            rivals_info: None,
            effects: Effects::new(),
            guest_effects: Effects::of_recording(),
            is_braking: false,
            air: view::Air::default(),
        };
        painter.own.set_up(&painter.scenery, &painter.woods, &painter.outline);
        Ok(painter)
    }

    /// Takes the cars and the track from the graphics card. What any track needs stays there.
    pub fn give_back(self, backend: &mut Backend) -> Result<Common, String> {
        let Painter { own, guest, rivals, letters, world, signs, mut car_meshes, scenery, photo, .. } = self;
        for look in [Some(own), guest, rivals].into_iter().flatten() {
            destroy(backend, &mut car_meshes, &look.meshes).map_err(graphics)?;
        }
        if car_meshes > 0 {
            complain(&format!("{car_meshes} meshes of cars are left over"));
        }
        discard_track(backend, &scenery, &photo)?;
        Ok(Common { letters, world, signs })
    }

    /// Takes all cars but the player's own from the graphics card, for another drive on the same track in another weather.
    pub fn renew(&mut self, backend: &mut Backend, track: Track) -> Result<(), String> {
        self.dismiss_guest(backend)?;
        if let Some(rivals) = self.rivals.take() {
            self.discard(backend, rivals)?;
        }
        self.show_rivals(true);
        self.track = Some(track);
        Ok(())
    }

    /// What the graphics card can draw with of what the player or an option asks for. Without its files, the quality "photo"
    /// has a white road.
    pub fn graphics(&self, asked: Graphics) -> Graphics {
        if self.has_photo || asked.quality != Some(Quality::Photo) { asked } else { Graphics { quality: Some(Quality::High), ..asked } }
    }

    /// The texture of `canvas::letters()`.
    pub fn letters(&self) -> Texture {
        self.letters
    }

    /// Whether trees have their own shapes, and not plain ones.
    pub fn has_woods(&self) -> bool {
        !self.woods.kinds.is_empty()
    }

    /// `None` for the plane.
    pub fn track(&self) -> &Option<Track> {
        &self.track
    }

    /// The track's picture, the cameras beside it, and points of its centreline for the map. Without any, there is a plane and no map.
    pub fn show_track(&mut self, track: Track, scenery: Vec<Placed>, woods: Woods, photo: Photo, posts: Vec<Post>, pools: Option<view::Pools>, outline: Vec<Vec3>) {
        self.posts = posts;
        self.puddles = (Weather::Dry, Vec::new());
        self.pools = pools;
        self.track = Some(track);
        self.scenery = scenery;
        self.woods = woods;
        self.photo = photo;
        self.captions.set_map(&outline);
        self.brake(false);
        self.outline = outline;
        self.own.set_up(&self.scenery, &self.woods, &self.outline);
    }

    /// What this car drives through, for its sound.
    pub fn wet_at(&self, car: &tb_types::Snapshot) -> audio::Wet {
        audio::Wet { water: view::water_under(self.weather, &self.puddles.1, car), rain: if self.weather == Weather::Rain { 1.0 } else { 0.0 } }
    }

    /// Takes all smoke and marks away. If the wheels `are_locked`, all cars look from now on as if they had been for a while.
    pub fn brake(&mut self, are_locked: bool) {
        self.effects.clear();
        self.guest_effects.clear();
        self.is_braking = are_locked;
    }

    /// Gives another car's meshes to the graphics card. If that fails, it has none of them, and the picture stays as it
    /// is. `failing` is `--fail-upload`.
    pub fn prepare(
        &mut self,
        backend: &mut Backend,
        car: &CarInfo,
        shapes: CarShapes,
        failing: Option<u64>,
    ) -> Result<Look, Error> {
        let CarShapes { shapes, body } = shapes;
        let meshes = upload_car(backend, &mut self.car_meshes, shapes, failing)?;
        Ok(Look::new(car, meshes, body, self.letters, &self.world))
    }

    /// Of a car that isn't to be shown after all.
    pub fn discard(&mut self, backend: &mut Backend, look: Look) -> Result<(), String> {
        destroy(backend, &mut self.car_meshes, &look.meshes).map_err(graphics)
    }

    /// The camera stays the same one. The display forgets its notice.
    pub fn change_car(&mut self, backend: &mut Backend, mut new: Look) -> Result<(), String> {
        new.set_up(&self.scenery, &self.woods, &self.outline);
        new.look_as(&self.own);
        let old = std::mem::replace(&mut self.own, new);
        self.rivals_info = None;
        self.discard(backend, old)
    }

    /// What other cars look like that aren't the session's.
    pub fn keep_rivals(&mut self, look: Look) {
        self.rivals = Some(look);
    }

    /// The other cars look like the session's from now on, or else like what `keep_rivals` got, if that is there.
    pub fn show_rivals(&mut self, are_like_own: bool) {
        let look = if are_like_own { &self.own } else { self.rivals.as_ref().unwrap_or(&self.own) };
        let (shapes, info) = (look.meshes.clone(), look.viewer.car().clone());
        self.own.viewer.set_other_shapes(shapes);
        self.own.viewer.set_other_car(info.clone());
        self.rivals_info = Some(info);
    }

    /// Shows another drive's car from now on. The session's keeps its place.
    pub fn show_guest(&mut self, backend: &mut Backend, mut new: Look) -> Result<(), String> {
        new.set_up(&self.scenery, &self.woods, &self.outline);
        new.look_as(self.guest.as_ref().unwrap_or(&self.own));
        self.guest_effects.clear();
        match self.guest.replace(new) {
            Some(old) => self.discard(backend, old),
            None => Ok(()),
        }
    }

    /// Back to the session's car.
    pub fn dismiss_guest(&mut self, backend: &mut Backend) -> Result<(), String> {
        match self.guest.take() {
            Some(old) => self.discard(backend, old),
            None => Ok(()),
        }
    }

    /// Of the session's car.
    pub fn body(&self) -> &Body {
        &self.own.body
    }

    pub fn car_meshes(&self) -> usize {
        self.car_meshes
    }

    /// Cameras beside the track.
    pub fn posts(&self) -> &[Post] {
        &self.posts
    }

    /// The next camera on another drive's car, of which the last one is beside the track. That on the session's stays.
    pub fn next_angle_on_guest(&mut self) {
        if let Some(guest) = &mut self.guest {
            if guest.viewer.angle() == ANGLES[ANGLES.len() - 1] && !guest.is_beside && !self.posts.is_empty() {
                guest.is_beside = true;
            } else {
                guest.is_beside = false;
                guest.viewer.next_angle();
            }
        }
    }

    /// The camera on the session's car, by its number in the settings.
    pub fn set_angle(&mut self, number: usize) {
        if let Some(angle) = ANGLES.get(number) {
            turn_to(&mut self.own.viewer, *angle);
        }
    }

    pub fn sit_in_car(&mut self) {
        turn_to(&mut self.own.viewer, Angle::Cockpit);
    }

    /// Where the camera of the session's car was in its last picture.
    pub fn eye(&self) -> Option<Vec3> {
        self.own.viewer.eye()
    }

    /// The camera of the session's car, as if it hadn't seen anything yet.
    pub fn renew_viewer(&mut self, car: &CarInfo) -> &mut Viewer {
        self.own.viewer = Viewer::new(car, self.own.meshes.clone(), self.world);
        self.own.set_up(&self.scenery, &self.woods, &self.outline);
        &mut self.own.viewer
    }

    /// The camera of the session's car.
    pub fn viewer(&mut self) -> &mut Viewer {
        &mut self.own.viewer
    }

    /// The picture of a review, which shows where the time went.
    pub fn sketch(&self, sketch: &Sketch, place: Area, size: (u32, u32)) -> Vec<Quad> {
        self.own.hud.sketch(sketch, place, size)
    }

    /// For what is beside a page of the menu.
    pub fn canvas(&self, size: (u32, u32)) -> Canvas<'_> {
        self.own.hud.canvas(size)
    }

    /// The display that has the notices, whoever's car is in the picture.
    pub fn hud(&mut self) -> &mut Hud {
        &mut self.own.hud
    }

    /// What the page on which the player arranges the display goes by.
    pub fn desk(&self) -> Desk<'_> {
        Desk { hud: &self.guest.as_ref().unwrap_or(&self.own).hud, size: self.display, is_in_vr: self.head.is_some() }
    }

    /// The part of the window for the display and the pages.
    pub fn middle(&self, window: (u32, u32)) -> Middle {
        Middle::of(window, self.monitors.is_some() && self.head.is_none())
    }

    /// The car's picture, and its display unless a page hides it. `aids` are those that are on now, which the reading
    /// doesn't know in a pause.
    pub fn paint(&mut self, seen: &Seen, frame_time: f64, frames_per_second: f64, window: (u32, u32)) -> Painted {
        let size = self.middle(window).size;
        self.display = size;
        let Reading { previous, latest, share, phase, .. } = seen.reading;
        // The camera's springs stop with the car. They would swing on in the still picture, and lag after the pause.
        let camera_time = if *phase == Phase::Running { frame_time } else { 0.0 };
        if self.puddles.0 != self.weather {
            self.effects.clear();
            self.guest_effects.clear();
            self.puddles = (self.weather, self.track.as_ref().map_or(Vec::new(), |track| content::puddles::of(track, self.weather)));
        }
        let is_guest = self.guest.is_some();
        let look = self.guest.as_mut().unwrap_or(&mut self.own);
        look.viewer.set_quality(self.quality);
        look.viewer.set_monitors(self.monitors);
        look.viewer.set_head(self.head);
        look.viewer.set_fit(self.fit);
        look.viewer.set_seat(self.seat);
        look.viewer.set_sky(self.hour, self.weather);
        look.viewer.set_puddles(self.puddles.1.clone());
        look.viewer.set_pools(self.pools);
        look.viewer.set_ghost(seen.ghost.clone());
        look.viewer.set_dashes(seen.dashes.clone());
        look.viewer.set_air(self.air);
        let other = |car: &OtherCar| Other {
            previous: car.previous,
            latest: car.latest,
            solid: car.solid,
            livery: seen.paints.livery(car.number),
        };
        look.viewer.set_others(seen.others.iter().map(other));
        look.viewer.set_rim(seen.rim);
        let is_there = !seen.watch.as_ref().is_some_and(|watch| watch.is_missing) && self.track.is_some();
        let info = look.viewer.car().clone();
        // Another drive's others are like its car.
        let rivals = self.rivals_info.as_ref().filter(|_| !is_guest).unwrap_or(&info);
        let depth_at = |car: &tb_types::Snapshot| view::water_under(self.weather, &self.puddles.1, car);
        let own = Driven { number: seen.followed.unwrap_or(OWN), car: &info, latest, is_solid: is_there, water: depth_at(latest) };
        let others = seen.others.iter().map(|car| Driven { number: car.number, car: rivals, latest: &car.latest, is_solid: car.solid >= 1.0, water: depth_at(&car.latest) });
        let effects = if is_guest { &mut self.guest_effects } else { &mut self.effects };
        if !self.is_braking {
            effects.go_on(std::iter::once(own).chain(others));
        } else if effects.is_new() {
            *effects = Effects::as_if_driven(self.weather.water(), &info, latest, seen.others.iter().map(|car| (car.number, &car.latest)));
        }
        look.viewer.set_effects(effects);
        let (paint, livery) = seen.paints.shown(seen.followed);
        look.viewer.set_livery(paint);
        // A lap's last tick is already at the beginning of the next one.
        let post = previous.place.filter(|_| look.is_beside).and_then(|place| post_for(&self.posts, place.distance));
        let beside = post.map(|post| Shot::Beside { eye: post.eye, other: None });
        look.viewer.set_shot(seen.watch.as_ref().map_or(beside, |watch| watch.shot));
        look.viewer.set_absent(seen.watch.as_ref().is_some_and(|watch| watch.is_missing));
        look.hud.set_laps(seen.laps, Some(seen.reading.details.laps));
        look.hud.set_spoiled_by_wall(seen.reading.details.is_spoiled_by_wall);
        look.hud.set_race(seen.race);
        look.hud.set_race_view(seen.race_view.clone());
        look.hud.set_practice(seen.practice.clone());
        look.hud.set_radar(if self.has_radar { Some(nearby::radar(latest, seen.others, look.hud.car_length())) } else { None });
        look.hud.set_aids_of(seen.followed);
        look.hud.set_aids(seen.aids, latest);
        look.hud.set_automatic(seen.is_automatic);
        look.hud.set_force(seen.force);
        look.hud.set_style(&self.style);
        look.hud.set_parts(self.parts);
        // The bar of whoever watches a lap is as wide as what is free between the gauges.
        let most = if is_guest { 1.0 } else { f64::INFINITY };
        look.hud.set_size(if self.head.is_some() { 1.0 } else { self.size.min(most) });
        look.hud.set_layout(self.layouts[if self.head.is_some() { 1 } else { 0 }]);
        let is_bare = !seen.has_display || seen.watch.as_ref().is_some_and(|watch| watch.told.is_some());
        look.hud.set_arranged(self.arranged.map(|(parts, chosen)| Arranged { parts, chosen, has_mirror: self.has_mirror, is_bare }));
        look.hud.set_table(seen.table.clone());
        look.hud.set_ping(self.ping);
        // Viewers have the graphics in its place.
        let is_told = seen.watch.as_ref().is_some_and(|watch| watch.told.is_some());
        let is_there = seen.has_display && !is_told && look.viewer.is_on_car() && self.track.is_some() && !seen.others.is_empty();
        let has_mirror = self.has_mirror && is_there;
        look.hud.set_mirror(has_mirror);
        look.viewer.set_mirror(look.hud.mirror(size));
        let has_dash = look.viewer.has_display();
        let has_gauges = self.has_gauges || !has_dash;
        look.hud.set_gauges(has_gauges);
        self.shown = (livery, seen.paints.shown(None).1, has_gauges);
        if is_guest {
            self.watched = Some(livery);
        }
        let dash = if has_dash { look.hud.dash(latest) } else { Vec::new() };
        let sign = |sign: &hud::Sign| {
            let hud::Sign { shape, x, y, width, height, colour } = *sign;
            Some(Sign { mesh: *self.signs.get(shape)?, x, y, width, height, colour })
        };
        look.viewer.set_dash(dash.iter().filter_map(sign).collect(), [DASH_WIDTH, DASH_HEIGHT]);
        let mut picture = match &self.track {
            Some(track) => look.viewer.look_on(track, previous, latest, *share, camera_time, size),
            None => look.viewer.look(previous, latest, *share, camera_time, size),
        };
        for camera in [&mut picture.camera, &mut picture.mirror.camera] {
            camera.light.wear = self.photo.wear;
            camera.light.scans = self.photo.scans;
        }
        if photo::has_light(self.quality, self.hour, view::AFTERNOON, self.weather) {
            for camera in [&mut picture.camera, &mut picture.mirror.camera] {
                camera.light = photo::light(camera.light);
            }
        }
        let eye = look.viewer.eye().unwrap_or(ZERO);
        // On the pane before the driver's eyes, a name wouldn't be where the car is.
        let is_around = picture.headset.is_there() && picture.headset.flags & Headset::HAS_WORLD == 0;
        let names = if is_around { &[] } else { seen.names };
        look.hud.set_tags(online::tags(names, seen.others, *share, &picture.camera, eye, size));
        let quads = match seen.watch.as_ref().and_then(|watch| watch.told.as_ref()) {
            Some(told) => {
                // Also while nobody sees them, since they go by what has just happened.
                self.captions.look(told.story.clone(), camera_time);
                if seen.has_display { told_quads(&self.captions, &look.hud, told, frames_per_second, size) } else { Vec::new() }
            }
            None => {
                self.captions.forget();
                let phase = if self.is_behind_page { Phase::Paused } else { *phase };
                if seen.has_display { look.hud.quads(latest, phase, frames_per_second, size) } else { Vec::new() }
            }
        };
        self.arrangement = self.arranged.map_or(Vec::new(), |(parts, _)| look.hud.arrangement(parts, latest, size));
        Painted { picture, quads }
    }
}

/// The number of a car that has none of its own.
const OWN: usize = usize::MAX;

/// What to paint.
pub struct Seen<'a> {
    pub reading: &'a Reading,
    /// In place of the reading's, whose best lap is only that of the present drive.
    pub laps: Option<LapTimes>,
    pub race: Race,
    /// The race against others, which the display then shows in place of the laps.
    pub race_view: Option<RaceView>,
    pub ghost: Option<Ghost>,
    /// The racing line on the road.
    pub dashes: Vec<Dash>,
    /// From the same ticks as the reading.
    pub others: &'a [OtherCar],
    /// Of the other cars, by their numbers. Only these have one above them.
    pub names: &'a [(usize, String)],
    /// Who is on the server.
    pub table: Option<Table>,
    /// In place of the laps, too.
    pub practice: Option<Practice>,
    /// The driver's own.
    pub aids: Aids,
    /// The number of the car in the picture, if somebody else drives it.
    pub followed: Option<usize>,
    pub is_automatic: bool,
    /// Of the driver's steering wheel: its force, and its angle in rad. `None` if they drive with something else.
    pub force: Option<Force>,
    pub rim: Option<f64>,
    pub paints: Paints,
    pub has_display: bool,
    /// `None` unless somebody watches a race.
    pub watch: Option<Watch>,
}

/// What is different for whoever watches a race.
pub struct Watch {
    /// The camera, unless it is on the car.
    pub shot: Option<Shot>,
    pub is_missing: bool,
    /// In place of the driver's display. `None` without a race.
    pub told: Option<Told>,
}

/// What viewers read.
pub struct Told {
    pub story: Story,
    pub choice: Choice,
    /// For the one at the keys alone, with the notices. `None` if the picture is for others.
    pub corner: Option<Vec<String>>,
}

fn told_quads(captions: &Captions, hud: &Hud, told: &Told, frames_per_second: f64, size: (u32, u32)) -> Vec<Quad> {
    // Below all else, since they belong to the world.
    let mut quads = if told.choice.has(Graphic::Tags) { hud.names(size) } else { Vec::new() };
    let corner = told.corner.as_ref().map(|texts| hud.corner(texts, frames_per_second, captions.sides(size), size));
    let Corner { quads: others, top, bottom } = corner.unwrap_or(Corner { quads: Vec::new(), top: 0.0, bottom: 0.0 });
    quads.extend(captions.quads(&told.choice, size, top, bottom));
    quads.extend(others);
    quads
}

impl Look {
    fn new(car: &CarInfo, meshes: view::CarShapes<Mesh>, body: Body, letters: Texture, world: &World<Mesh>) -> Look {
        Look { viewer: Viewer::new(car, meshes.clone(), *world), hud: Hud::new(car, letters), meshes, body, is_beside: false }
    }

    /// All that the viewer and the display know apart from the car.
    fn set_up(&mut self, scenery: &[Placed], woods: &Woods, outline: &[Vec3]) {
        self.viewer.set_scenery(scenery.to_vec());
        self.viewer.set_woods(woods.clone());
        self.hud.set_map(outline.to_vec());
    }

    /// From the same angle.
    fn look_as(&mut self, other: &Look) {
        turn_to(&mut self.viewer, other.viewer.angle());
        self.is_beside = other.is_beside;
    }
}

pub fn turn_to(viewer: &mut Viewer, angle: Angle) {
    for _ in 0..ANGLES.len() {
        if viewer.angle() == angle {
            break;
        }
        viewer.next_angle();
    }
}

pub fn graphics(error: Error) -> String {
    match error {
        Error::DeviceLost => String::from("the graphics card stopped responding"),
        Error::Limit => String::from("the picture is too large for the backend"),
        _ => format!("the backend failed: {error:?}"),
    }
}

pub fn upload(backend: &mut Backend, shape: &Shape) -> Result<Mesh, String> {
    create(backend, shape).map_err(graphics)
}

/// The meshes of a track that isn't to be shown any more.
pub fn discard_track(backend: &mut Backend, scenery: &[Placed], photo: &Photo) -> Result<(), String> {
    for placed in scenery {
        backend.destroy_mesh(placed.mesh).map_err(graphics)?;
    }
    for mesh in photo.kinds.iter().flat_map(|kind| kind.meshes).flatten() {
        backend.destroy_mesh(mesh).map_err(graphics)?;
    }
    // Its sheets make room before the next one's come.
    backend.set_images(Images::Plants, 0, 0, &[]).map_err(graphics)
}

/// The world's images and the shapes of trees, with the number of their vertices. Where the graphics card can't take the
/// images, it goes on without.
pub fn upload_looks(backend: &mut Backend, looks: NewLooks) -> Result<(Looks, usize), String> {
    let NewLooks { images, shapes } = looks;
    let there = upload_images(backend, images)?;
    let has_sheets = there.sheets;
    let (kinds, vertices) = match shapes {
        Some(shapes) if has_sheets => upload_kinds(backend, &shapes)?,
        _ => (Vec::new(), 0),
    };
    Ok((Looks { has_sheets, kinds, has_sky: there.sky }, vertices))
}

/// What the track has for the quality "photo". Where the graphics card can't take it, it goes on without: whoever plays with
/// another quality doesn't need it, so that it is missing is no reason to end.
pub fn upload_photo(backend: &mut Backend, new: Option<NewPhoto>) -> Result<Photo, String> {
    let Some(NewPhoto { sheets, shapes, ends, trees, are_all, has_scans, map, glazed, left_out, length }) = new else { return Ok(Photo::default()) };
    match backend.set_images(sheets.kind, sheets.side, sheets.layers, sheets.blocks()) {
        Ok(()) => {}
        Err(error @ (Error::Limit | Error::Graphics)) => {
            complain(&format!("the graphics card doesn't take the track's sheets for the quality photo: {error:?}"));
            return Ok(Photo::default());
        }
        Err(error) => return Err(graphics(error)),
    }
    match upload_kinds(backend, &shapes) {
        Ok((mut kinds, _)) => {
            for (kind, ends) in kinds.iter_mut().zip(ends) {
                kind.ends = ends;
            }
            // The first track goes without, whose look is done.
            for (kind, TreeShape { shapes: [near, ..], .. }) in kinds.iter_mut().zip(&shapes).filter(|_| has_scans) {
                kind.least = if is_solid(near) { SOLID } else { 0.0 };
            }
            // A sum: 1, the first layer of the map, 256 times the first sheet with panes, and 65536 times how many there are. That is
            // less than 2^24, so it fits.
            let scans = if has_scans { 1.0 + map as f32 + 256.0 * glazed[0] as f32 + 65536.0 * glazed[1] as f32 } else { 0.0 };
            Ok(Photo { kinds, trees, are_all, scans, left_out, wear: photo::wear(length) as f32 })
        }
        Err(message) => {
            complain(&format!("the track has nothing of its own for the quality photo: {message}"));
            backend.set_images(Images::Plants, 0, 0, &[]).map_err(graphics)?;
            Ok(Photo::default())
        }
    }
}

pub fn when(when: scenery::When) -> view::When {
    match when {
        scenery::When::Always => view::When::Always,
        scenery::When::Old => view::When::Old,
        scenery::When::New => view::When::New,
        scenery::When::Dark => view::When::Dark,
    }
}

/// `Kind::least` of what people have made, in m.
const SOLID: f64 = 5.0;

/// Whether most of it isn't leaves.
fn is_solid(shape: &Shape) -> bool {
    let leaves = shape.vertices.iter().filter(|vertex| vertex.surface & 0xff == Material::Leaves as u32).count();
    2 * leaves < shape.vertices.len()
}

/// The light of the lamps beside the track, in place of the last one's. Where the graphics card can't take it, they light nothing.
pub fn upload_pools(backend: &mut Backend, pools: Option<scenery::Pools>) -> Result<Option<view::Pools>, String> {
    let (side, layers, bytes) = pools.as_ref().map_or((0, 0, &[][..]), |pools| (pools.side, 1, &pools.bytes[..]));
    match backend.set_images(Images::Pools, side, layers, bytes) {
        Ok(()) => Ok(pools.map(|pools| view::Pools { corner: pools.corner, width: pools.width, colour: pools.colour })),
        Err(error @ (Error::Limit | Error::Graphics)) => {
            complain(&format!("the graphics card doesn't take the light of the lamps: {error:?}"));
            Ok(None)
        }
        Err(error) => Err(graphics(error)),
    }
}

/// The track's trees. If the graphics card hasn't what they are made of, plain ones join the `pieces` that are still to be
/// uploaded.
pub fn plant(looks: &Looks, photo: &Photo, track: &NewTrack, trees: Vec<Tree>, pieces: &mut Vec<Piece>) -> Woods {
    if !looks.has_sheets {
        scenery::leave_out_sheets(pieces);
    }
    if !looks.has_woods() {
        if !trees.is_empty() {
            pieces.append(&mut scenery::plain_trees(&track.track, &track.scene));
        }
        return Woods::default();
    }
    let trees = trees.into_iter().map(|tree| {
        let Tree { kind, foot, turn, size, tint } = tree;
        view::Tree { kind, foot, turn, size, tint, front: None }
    });
    let mut woods = Woods { kinds: looks.kinds.clone(), trees: trees.collect(), photo: Default::default(), has_kits: photo.left_out != 0 };
    if !photo.kinds.is_empty() {
        woods.add_photo(&photo.kinds, &photo.trees, photo.are_all);
    }
    woods
}

/// Which images the graphics card has now.
#[derive(Default)]
struct There {
    sheets: bool,
    sky: bool,
}

fn upload_images(backend: &mut Backend, images: Vec<ImageFile>) -> Result<There, String> {
    let mut there = There::default();
    for file in &images {
        match backend.set_images(file.kind, file.side, file.layers, file.blocks()) {
            Ok(()) => match file.kind {
                Images::Sheet => there.sheets |= file.layers == scenery::SHEETS,
                Images::Sky => there.sky = true,
                _ => {}
            },
            Err(error @ (Error::Limit | Error::Graphics)) => {
                let without = if file.kind == Images::Sky { "the quality photo isn't there" } else { "surfaces are plain" };
                complain(&format!("the graphics card doesn't take the images, so {without}: {error:?}"));
            }
            Err(error) => return Err(graphics(error)),
        }
    }
    Ok(there)
}

/// All of them or none.
fn upload_kinds(backend: &mut Backend, shapes: &[TreeShape]) -> Result<(Vec<Kind>, usize), String> {
    let mut kinds: Vec<Kind> = Vec::new();
    let mut vertices = 0;
    for kind in shapes {
        let mut meshes = [None; view::DISTANCES];
        for (i, shape) in kind.shapes.iter().enumerate() {
            if !shape.indices.is_empty() {
                meshes[i] = match upload(backend, shape) {
                    Ok(mesh) => Some(mesh),
                    Err(message) => {
                        for made in kinds.iter().flat_map(|kind| kind.meshes).chain(meshes).flatten() {
                            backend.destroy_mesh(made).map_err(graphics)?;
                        }
                        return Err(message);
                    }
                };
                vertices += shape.vertices.len();
            }
        }
        kinds.push(Kind { meshes, height: kind.height, reach: kind.reach, least: 0.0, ends: false });
    }
    Ok((kinds, vertices))
}

fn create(backend: &mut Backend, shape: &Shape) -> Result<Mesh, Error> {
    if shape.vertices.is_empty() || shape.indices.is_empty() {
        // The backend refuses a mesh with nothing in it, so this is a triangle without an area.
        let corner = Finish::new(Material::Plain, [0.0; 3]).vertex(ZERO, UP);
        backend.create_mesh(&[corner; 3], &[0, 1, 2])
    } else {
        backend.create_mesh(&shape.vertices, &shape.indices)
    }
}

/// All of them or none. `count` is of the meshes that the graphics card has for cars.
fn upload_car(
    backend: &mut Backend,
    count: &mut usize,
    shapes: view::CarShapes<Shape>,
    failing: Option<u64>,
) -> Result<view::CarShapes<Mesh>, Error> {
    let mut meshes = view::CarShapes { pieces: Vec::new(), places: shapes.places };
    for (part, shape) in &shapes.pieces {
        let made = if failing == Some(meshes.pieces.len() as u64) { Err(Error::Limit) } else { create(backend, shape) };
        match made {
            Ok(mesh) => {
                meshes.pieces.push((*part, mesh));
                *count += 1;
            }
            Err(error) => {
                destroy(backend, count, &meshes)?;
                return Err(error);
            }
        }
    }
    Ok(meshes)
}

fn destroy(backend: &mut Backend, count: &mut usize, meshes: &view::CarShapes<Mesh>) -> Result<(), Error> {
    for (_, mesh) in &meshes.pieces {
        backend.destroy_mesh(*mesh)?;
        *count -= 1;
    }
    Ok(())
}
