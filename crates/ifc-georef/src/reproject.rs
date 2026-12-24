//! Points between projected coordinate reference systems (#723).
//!
//! An IFC file states its coordinates in one system ([`ProjectedCrs`](crate::ProjectedCrs));
//! a cadastre or a map service answers in another. [`Reprojector`] carries
//! points between the systems of a closed table, named by EPSG code:
//!
//! | Codes | System | Datum |
//! | --- | --- | --- |
//! | 25832, 25833 | UTM zones 32N, 33N | ETRS89 |
//! | 31466 to 31469 | Gauß-Krüger zones 2 to 5 | DHDN |
//!
//! No name is parsed and no registry asked: another code is refused.
//!
//! # Between datums
//!
//! Within one datum the projection is mathematics, right to well below a
//! millimetre. DHDN and ETRS89 were surveyed apart, and no formula relates them
//! exactly, so the caller says how ([`DatumShift`]):
//!
//! - an NTv2 grid it supplies as bytes, such as BeTA2007 (EPSG:15948, 0.9 m).
//!   This crate ships none. A point outside the grid is refused;
//! - a seven-parameter Helmert shift, only when asked for by name: it is metres
//!   off in places ([`Helmert::DHDN_TO_ETRS89`], 3 m).
//!
//! Without either, a transformation between datums is refused rather than made
//! with a shift nobody chose. Every answer states its [`Method`] and accuracy.
//!
//! # Heights
//!
//! [`SpatialReprojector`] does the same for points with heights, between
//! ellipsoidal heights, a national height system by a geoid grid the caller
//! supplies, and geocentric coordinates (EPSG:4978) (#724).
//!
//! # Axes
//!
//! A [`MapCoordinate`] names its easting and northing. EPSG lists the
//! Gauß-Krüger axes the other way round, northing first; that order is a
//! matter of files, not of this type.
//!
//! ## Internal split
//!
//! - `mercator.rs`: the transverse Mercator projection.
//! - `ntv2.rs`: reading and interpolating an NTv2 grid.
//! - `helmert.rs`: the seven-parameter shift, and geocentric coordinates.
//! - `geoid.rs`: reading and interpolating a geoid grid.
//! - `spatial.rs`: points with heights.

mod geoid;
mod helmert;
mod mercator;
mod ntv2;
mod spatial;

use std::fmt;

pub use geoid::{GeoidError, GeoidGrid};
pub use helmert::Helmert;
pub use ntv2::{Ntv2Error, Ntv2Grid};
pub use spatial::{HeightReference, SpatialPoint, SpatialReprojector, SpatialSystem};

use mercator::TransverseMercator;

/// A point in a projected system, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapCoordinate {
    /// Eastwards, false easting included: 32 500 000 and 3 500 000 style zone
    /// prefixes are the Gauß-Krüger systems' own.
    pub easting: f64,
    /// Northwards.
    pub northing: f64,
}

/// A point on an ellipsoid, in radians: latitude north, longitude east.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Geographic {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
}

/// An ellipsoid of revolution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ellipsoid {
    /// The semi-major axis in metres.
    pub(crate) a: f64,
    /// The inverse flattening.
    pub(crate) rf: f64,
}

impl Ellipsoid {
    pub(crate) const GRS80: Self = Self {
        a: 6_378_137.0,
        rf: 298.257_222_101,
    };
    pub(crate) const BESSEL_1841: Self = Self {
        a: 6_377_397.155,
        rf: 299.152_812_8,
    };

    /// The square of the first eccentricity.
    pub(crate) fn e2(self) -> f64 {
        let f = 1.0 / self.rf;
        f * (2.0 - f)
    }
}

/// What a system's coordinates are surveyed against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Datum {
    /// European Terrestrial Reference System 1989, on GRS80.
    Etrs89,
    /// Deutsches Hauptdreiecksnetz, on Bessel 1841.
    Dhdn,
}

impl Datum {
    pub(crate) const fn ellipsoid(self) -> Ellipsoid {
        match self {
            Self::Etrs89 => Ellipsoid::GRS80,
            Self::Dhdn => Ellipsoid::BESSEL_1841,
        }
    }
}

/// A projected system of the closed table.
#[derive(Debug, Clone, Copy, PartialEq)]
struct System {
    datum: Datum,
    projection: TransverseMercator,
}

impl System {
    fn of(epsg: u32) -> Result<Self, ReprojectError> {
        let utm = |central: f64| (Datum::Etrs89, central, 0.9996, 500_000.0);
        // A zone's number is its central meridian over three degrees, and leads
        // its false easting.
        let gauss_krueger = |zone: f64| (Datum::Dhdn, 3.0 * zone, 1.0, zone * 1e6 + 500_000.0);
        let (datum, central, scale, false_easting) = match epsg {
            25_832 => utm(9.0),
            25_833 => utm(15.0),
            31_466 => gauss_krueger(2.0),
            31_467 => gauss_krueger(3.0),
            31_468 => gauss_krueger(4.0),
            31_469 => gauss_krueger(5.0),
            _ => return Err(ReprojectError::UnknownCode(epsg)),
        };
        Ok(Self {
            datum,
            projection: TransverseMercator::new(
                datum.ellipsoid(),
                central.to_radians(),
                scale,
                false_easting,
            ),
        })
    }
}

/// How to cross from one datum to the other.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub enum DatumShift {
    /// Not at all: a transformation that needs it is refused.
    #[default]
    None,
    /// By this grid, from DHDN to ETRS89.
    Ntv2(Ntv2Grid),
    /// By these seven parameters, from DHDN to ETRS89.
    Helmert(Helmert),
}

impl DatumShift {
    /// `point` on the other datum, `forward` from DHDN.
    fn apply(
        &self,
        point: Geographic,
        forward: bool,
    ) -> Result<(Geographic, Method, Option<f64>), ReprojectError> {
        let (from, to) = if forward {
            (Datum::Dhdn, Datum::Etrs89)
        } else {
            (Datum::Etrs89, Datum::Dhdn)
        };
        match self {
            Self::None => Err(ReprojectError::ShiftNeeded { from, to }),
            Self::Ntv2(grid) => {
                let (moved, accuracy) =
                    grid.shift(point, forward)
                        .ok_or_else(|| ReprojectError::OutsideGrid {
                            latitude: point.latitude.to_degrees(),
                            longitude: point.longitude.to_degrees(),
                        })?;
                Ok((moved, Method::Ntv2, accuracy))
            }
            Self::Helmert(parameters) => {
                let ellipsoids = (from.ellipsoid(), to.ellipsoid());
                let moved = parameters.shift(point, ellipsoids, forward);
                Ok((moved, Method::Helmert, parameters.accuracy))
            }
        }
    }
}

/// What an answer was computed with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Method {
    /// Both systems share a datum: projection only.
    Projection,
    /// The caller's NTv2 grid.
    Ntv2,
    /// The caller's Helmert parameters.
    Helmert,
    /// The caller's geoid grid, for the height.
    Geoid,
    /// WGS 84 taken as ETRS89 (EPSG:1149).
    Wgs84AsEtrs89,
}

/// A transformed point and how good it is.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Reprojected {
    /// The point in the target system.
    pub point: MapCoordinate,
    /// What it was computed with.
    pub method: Method,
    /// The accuracy stated for that method, in metres: of a grid or of Helmert
    /// parameters what they or the caller say, `None` when nobody does. For a
    /// projection the bound of the computation, a tenth of a millimetre.
    pub accuracy: Option<f64>,
}

/// Why a point or a transformation was refused.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ReprojectError {
    /// An EPSG code the table does not have.
    UnknownCode(u32),
    /// The systems have different datums and no shift between them was given.
    ShiftNeeded {
        /// The source's datum.
        from: Datum,
        /// The target's.
        to: Datum,
    },
    /// A coordinate that is not a finite number.
    NonFinite,
    /// A point too far from the system's zone for its projection to mean
    /// anything, such as one in another unit or with swapped axes.
    OutsideProjection(MapCoordinate),
    /// Heights above the ellipsoid were asked for in this DHDN system, which
    /// has none.
    EllipsoidalHeight(u32),
    /// The systems have different height references and no geoid grid was given.
    GeoidNeeded,
    /// Geocentric coordinates far below or above the ground, such as ones in
    /// another unit.
    NotOnEarth([f64; 3]),
    /// A position too far from the target system's zone to be projected there,
    /// in degrees.
    OutsideZone {
        /// Latitude, north.
        latitude: f64,
        /// Longitude, east.
        longitude: f64,
    },
    /// A point a grid does not cover, in degrees on its source datum.
    OutsideGrid {
        /// Latitude, north.
        latitude: f64,
        /// Longitude, east.
        longitude: f64,
    },
}

impl fmt::Display for ReprojectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCode(code) => write!(
                f,
                "EPSG:{code} is not one of 25832, 25833, 31466, 31467, 31468, 31469"
            ),
            Self::ShiftNeeded { from, to } => {
                write!(
                    f,
                    "from {from:?} to {to:?} needs a grid or Helmert parameters"
                )
            }
            Self::EllipsoidalHeight(code) => {
                write!(
                    f,
                    "EPSG:{code} is on DHDN, which has no ellipsoidal heights"
                )
            }
            Self::GeoidNeeded => {
                f.write_str("ellipsoidal heights to or from a height system need a geoid grid")
            }
            Self::NotOnEarth([x, y, z]) => {
                write!(f, "geocentric {x}, {y}, {z} is nowhere near the ground")
            }
            Self::NonFinite => f.write_str("a coordinate is not a finite number"),
            Self::OutsideProjection(point) => write!(
                f,
                "easting {}, northing {} is far outside the system's zone",
                point.easting, point.northing
            ),
            Self::OutsideZone {
                latitude,
                longitude,
            } => write!(
                f,
                "latitude {latitude:.6}, longitude {longitude:.6} is far outside the target zone"
            ),
            Self::OutsideGrid {
                latitude,
                longitude,
            } => write!(
                f,
                "latitude {latitude:.6}, longitude {longitude:.6} is outside the grid"
            ),
        }
    }
}

impl std::error::Error for ReprojectError {}

/// Points from one projected system to another. See the module docs.
#[derive(Debug, Clone)]
pub struct Reprojector {
    from: System,
    to: System,
    shift: DatumShift,
}

/// What the projection computes to, there and back.
const PROJECTION_ACCURACY: f64 = 1e-4;

impl Reprojector {
    /// From the system `from` to `to`, both EPSG codes, crossing datums by
    /// `shift` when they differ.
    ///
    /// # Errors
    ///
    /// [`ReprojectError::UnknownCode`], and [`ReprojectError::ShiftNeeded`] for
    /// systems of different datums without a shift.
    pub fn new(from: u32, to: u32, shift: DatumShift) -> Result<Self, ReprojectError> {
        let (from, to) = (System::of(from)?, System::of(to)?);
        if from.datum != to.datum && matches!(shift, DatumShift::None) {
            return Err(ReprojectError::ShiftNeeded {
                from: from.datum,
                to: to.datum,
            });
        }
        Ok(Self { from, to, shift })
    }

    /// `point` in the target system.
    ///
    /// # Errors
    ///
    /// [`ReprojectError::NonFinite`], [`ReprojectError::OutsideProjection`] and
    /// [`ReprojectError::OutsideGrid`].
    pub fn point(&self, point: MapCoordinate) -> Result<Reprojected, ReprojectError> {
        if !(point.easting.is_finite() && point.northing.is_finite()) {
            return Err(ReprojectError::NonFinite);
        }
        let outside = || ReprojectError::OutsideProjection(point);
        let source = self.from.projection.geographic(point).ok_or_else(outside)?;
        let (target, method, accuracy) = if self.from.datum == self.to.datum {
            (source, Method::Projection, Some(PROJECTION_ACCURACY))
        } else {
            // Shifts are stated from DHDN; the other way undoes them.
            self.shift.apply(source, self.from.datum == Datum::Dhdn)?
        };
        let point = self.to.projection.projected(target).ok_or_else(outside)?;
        Ok(Reprojected {
            point,
            method,
            accuracy,
        })
    }
}
