//! Points with heights: geocentric coordinates, ellipsoidal heights and the
//! heights of a national system (#724).
//!
//! 3D Tiles and laser scans come in geocentric coordinates (EPSG:4978) or with
//! heights above the ellipsoid; a building's heights are above the sea, in
//! Germany DHHN2016. Between the two lies the geoid, 36 to 50 m in Germany, which
//! only a grid the caller supplies gives.
//!
//! EPSG:4978 is WGS 84. Its realisations and ETRS89 are taken as one, as
//! EPSG:1149 does, to 1 m: a plate moves 2.5 cm a year against the other. Every
//! answer that crosses between them states that metre.

use super::helmert::{to_geocentric, to_geographic};
use super::{
    Datum, DatumShift, Ellipsoid, Geographic, GeoidGrid, MapCoordinate, Method, ReprojectError,
    System,
};

/// EPSG:4978.
const GEOCENTRIC: u32 = 4978;

/// The accuracy EPSG:1149 states for taking WGS 84 as ETRS89, in metres.
const WGS84_AS_ETRS89: f64 = 1.0;

/// What a height is above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeightReference {
    /// The GRS80 ellipsoid, as ETRS89 has it.
    Ellipsoid,
    /// The surface of the national height system the caller's geoid grid
    /// describes: DHHN2016 (EPSG:7837) with GCG2016.
    Geoid,
}

/// A spatial system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialSystem(Kind);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Geocentric,
    Projected(System, HeightReference),
}

impl SpatialSystem {
    /// EPSG:4978: X, Y and Z in metres from the earth's centre, Z along its
    /// axis and X through Greenwich.
    pub const GEOCENTRIC: Self = Self(Kind::Geocentric);

    /// The projected system `epsg`, its points easting, northing and height
    /// above `heights`.
    ///
    /// # Errors
    ///
    /// [`ReprojectError::UnknownCode`], also for EPSG:4978, which has no
    /// heights: use [`Self::GEOCENTRIC`]. [`ReprojectError::EllipsoidalHeight`]
    /// for ellipsoidal heights in a DHDN system: that datum has none.
    pub fn projected(epsg: u32, heights: HeightReference) -> Result<Self, ReprojectError> {
        let system = System::of(epsg)?;
        if system.datum == Datum::Dhdn && heights == HeightReference::Ellipsoid {
            return Err(ReprojectError::EllipsoidalHeight(epsg));
        }
        Ok(Self(Kind::Projected(system, heights)))
    }

    /// The system `epsg`: EPSG:4978, or a projected one with `heights`.
    ///
    /// # Errors
    ///
    /// As [`Self::projected`].
    pub fn from_epsg(epsg: u32, heights: HeightReference) -> Result<Self, ReprojectError> {
        if epsg == GEOCENTRIC {
            Ok(Self::GEOCENTRIC)
        } else {
            Self::projected(epsg, heights)
        }
    }

    fn heights(self) -> HeightReference {
        match self.0 {
            Kind::Geocentric => HeightReference::Ellipsoid,
            Kind::Projected(_, heights) => heights,
        }
    }

    fn datum(self) -> Datum {
        match self.0 {
            Kind::Geocentric => Datum::Etrs89,
            Kind::Projected(system, _) => system.datum,
        }
    }
}

/// A transformed point, with what was used and how good it is.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SpatialPoint {
    /// Easting, northing and height, or X, Y and Z.
    pub point: [f64; 3],
    /// Everything it was computed with, in order.
    pub methods: Vec<Method>,
    /// The sum of the accuracies stated for the methods, in metres; `None` when
    /// one states none.
    pub accuracy: Option<f64>,
}

/// Points with heights from one system to another. See the module docs.
#[derive(Debug, Clone)]
pub struct SpatialReprojector {
    from: SpatialSystem,
    to: SpatialSystem,
    shift: DatumShift,
    geoid: Option<GeoidGrid>,
}

impl SpatialReprojector {
    /// From `from` to `to`, crossing datums by `shift` and height references by
    /// `geoid` where they differ.
    ///
    /// # Errors
    ///
    /// [`ReprojectError::ShiftNeeded`] and [`ReprojectError::GeoidNeeded`] when
    /// one is needed and missing.
    pub fn new(
        from: SpatialSystem,
        to: SpatialSystem,
        shift: DatumShift,
        geoid: Option<GeoidGrid>,
    ) -> Result<Self, ReprojectError> {
        if from.datum() != to.datum() && matches!(shift, DatumShift::None) {
            return Err(ReprojectError::ShiftNeeded {
                from: from.datum(),
                to: to.datum(),
            });
        }
        if from.heights() != to.heights() && geoid.is_none() {
            return Err(ReprojectError::GeoidNeeded);
        }
        Ok(Self {
            from,
            to,
            shift,
            geoid,
        })
    }

    /// `point` in the target system.
    ///
    /// # Errors
    ///
    /// [`ReprojectError::NonFinite`], [`ReprojectError::OutsideProjection`],
    /// [`ReprojectError::OutsideZone`], [`ReprojectError::OutsideGrid`] for
    /// either grid, and
    /// [`ReprojectError::NotOnEarth`].
    pub fn point(&self, point: [f64; 3]) -> Result<SpatialPoint, ReprojectError> {
        if point.iter().any(|value| !value.is_finite()) {
            return Err(ReprojectError::NonFinite);
        }
        let mut methods = Vec::new();
        let mut accuracy = Some(0.0);
        let mut used = |method, stated: Option<f64>| {
            methods.push(method);
            accuracy = accuracy.zip(stated).map(|(sum, stated)| sum + stated);
        };
        // On the source's datum: a position and a height above its reference.
        let (mut position, mut height) = match self.from.0 {
            Kind::Geocentric => {
                let (position, height) = to_geographic(point, Ellipsoid::GRS80);
                // From the deepest mine to well above any aircraft.
                if !(-20_000.0..=1_000_000.0).contains(&height) {
                    return Err(ReprojectError::NotOnEarth(point));
                }
                (position, height)
            }
            Kind::Projected(system, _) => {
                let [easting, northing, height] = point;
                let place = MapCoordinate { easting, northing };
                let position = system.projection.geographic(place);
                (
                    position.ok_or(ReprojectError::OutsideProjection(place))?,
                    height,
                )
            }
        };
        let geocentric = |system: SpatialSystem| system == SpatialSystem::GEOCENTRIC;
        if geocentric(self.from) != geocentric(self.to) {
            used(Method::Wgs84AsEtrs89, Some(WGS84_AS_ETRS89));
        }
        // The geoid is given on ETRS89, so a DHDN source crosses first.
        let crosses = self.from.datum() != self.to.datum();
        if crosses && self.from.datum() == Datum::Dhdn {
            let (moved, method, stated) = self.shift.apply(position, true)?;
            used(method, stated);
            position = moved;
        }
        if self.from.heights() != self.to.heights() {
            let grid = self.geoid.as_ref().ok_or(ReprojectError::GeoidNeeded)?;
            let above = grid.height(position).ok_or_else(|| outside(position))?;
            height += match self.to.heights() {
                HeightReference::Ellipsoid => above,
                HeightReference::Geoid => -above,
            };
            used(Method::Geoid, grid.accuracy());
        }
        if crosses && self.to.datum() == Datum::Dhdn {
            let (moved, method, stated) = self.shift.apply(position, false)?;
            used(method, stated);
            position = moved;
        }
        let point = match self.to.0 {
            Kind::Geocentric => to_geocentric(position, height, Ellipsoid::GRS80),
            Kind::Projected(system, _) => {
                let place = system.projection.projected(position);
                let place = place.ok_or(ReprojectError::OutsideZone {
                    latitude: position.latitude.to_degrees(),
                    longitude: position.longitude.to_degrees(),
                })?;
                [place.easting, place.northing, height]
            }
        };
        if methods.is_empty() {
            methods.push(Method::Projection);
            accuracy = Some(super::PROJECTION_ACCURACY);
        }
        Ok(SpatialPoint {
            point,
            methods,
            accuracy,
        })
    }
}

fn outside(position: Geographic) -> ReprojectError {
    ReprojectError::OutsideGrid {
        latitude: position.latitude.to_degrees(),
        longitude: position.longitude.to_degrees(),
    }
}
