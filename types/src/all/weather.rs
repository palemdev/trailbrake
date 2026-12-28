//! How wet it is.

/// It stays the same for a whole drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Dry,
    /// Wet asphalt without rain.
    Damp,
    /// Steady, moderate rain.
    Rain,
}

impl Weather {
    pub const ALL: [Weather; 3] = [Weather::Dry, Weather::Damp, Weather::Rain];

    /// In files and options.
    pub fn name(self) -> &'static str {
        match self {
            Weather::Dry => "dry",
            Weather::Damp => "damp",
            Weather::Rain => "rain",
        }
    }

    pub fn named(name: &str) -> Option<Weather> {
        Weather::ALL.into_iter().find(|weather| weather.name() == name)
    }

    pub fn is_wet(self) -> bool {
        self != Weather::Dry
    }

    /// The depth of the water in mm that stands on asphalt away from pools. The rain is about that of a road test, in which
    /// 0.5 mm is a wet road and 2 mm a flooded one.
    pub fn water(self) -> f64 {
        match self {
            Weather::Dry => 0.0,
            Weather::Damp => 0.1,
            Weather::Rain => 0.5,
        }
    }

    /// In degrees Celsius. In the dry, the sun warms the road.
    pub fn air(self) -> f64 {
        match self {
            Weather::Dry => 20.0,
            Weather::Damp => 16.0,
            Weather::Rain => 14.0,
        }
    }

    pub fn road(self) -> f64 {
        match self {
            Weather::Dry => 30.0,
            Weather::Damp => 18.0,
            Weather::Rain => 15.0,
        }
    }
}
