//! The seven-parameter shift, in the position vector convention (EPSG method
//! 9606).
//!
//! A plane coordinate has no height, so a point is taken on its ellipsoid and
//! the height the shift gives it is dropped. There and back is therefore off by
//! about a millimetre, against an accuracy of a metre or more.

use super::{Ellipsoid, Geographic};

/// Seven parameters from DHDN to ETRS89.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Helmert {
    /// Translations along X, Y and Z, in metres.
    pub translation: [f64; 3],
    /// Rotations about X, Y and Z, in arc seconds, turning position vectors.
    pub rotation: [f64; 3],
    /// Scale difference in parts per million.
    pub scale: f64,
    /// The accuracy stated for them, in metres.
    pub accuracy: Option<f64>,
}

impl Helmert {
    /// EPSG:1776, "DHDN to ETRS89 (2)", for the states of the former West
    /// Germany: 3 m.
    pub const DHDN_TO_ETRS89: Self = Self {
        translation: [598.1, 73.7, 418.2],
        rotation: [0.202, 0.045, -2.455],
        scale: 6.7,
        accuracy: Some(3.0),
    };

    /// Parameters of the caller's own, such as a state's.
    #[must_use]
    pub const fn new(
        translation: [f64; 3],
        rotation: [f64; 3],
        scale: f64,
        accuracy: Option<f64>,
    ) -> Self {
        Self {
            translation,
            rotation,
            scale,
            accuracy,
        }
    }

    /// `point`, on the ellipsoid itself, on the other datum: `forward` from
    /// DHDN, else to it.
    pub(super) fn shift(
        &self,
        point: Geographic,
        (from, to): (Ellipsoid, Ellipsoid),
        forward: bool,
    ) -> Geographic {
        let geocentric = to_geocentric(point, 0.0, from);
        to_geographic(self.apply(geocentric, forward), to).0
    }

    fn apply(&self, [x, y, z]: [f64; 3], forward: bool) -> [f64; 3] {
        let [tx, ty, tz] = self.translation;
        let [rx, ry, rz] = self.rotation.map(|seconds| (seconds / 3600.0).to_radians());
        let m = 1.0 + self.scale * 1e-6;
        if forward {
            [
                tx + m * (x - rz * y + ry * z),
                ty + m * (rz * x + y - rx * z),
                tz + m * (-ry * x + rx * y + z),
            ]
        } else {
            // The rotation matrix is one of small angles, not orthogonal: solve
            // it, rather than transpose it, so that there and back is nothing.
            let [x, y, z] = [(x - tx) / m, (y - ty) / m, (z - tz) / m];
            let determinant = 1.0 + rx * rx + ry * ry + rz * rz;
            let along = rx * x + ry * y + rz * z;
            [
                (x + rz * y - ry * z + rx * along) / determinant,
                (y - rz * x + rx * z + ry * along) / determinant,
                (z + ry * x - rx * y + rz * along) / determinant,
            ]
        }
    }
}

/// X, Y and Z of a point `height` above the ellipsoid.
pub(super) fn to_geocentric(point: Geographic, height: f64, ellipsoid: Ellipsoid) -> [f64; 3] {
    let (sin, cos) = point.latitude.sin_cos();
    let e2 = ellipsoid.e2();
    let normal = ellipsoid.a / (1.0 - e2 * sin * sin).sqrt();
    let (east, prime) = point.longitude.sin_cos();
    [
        (normal + height) * cos * prime,
        (normal + height) * cos * east,
        (normal * (1.0 - e2) + height) * sin,
    ]
}

/// The point's place on the ellipsoid and its height above it.
pub(super) fn to_geographic([x, y, z]: [f64; 3], ellipsoid: Ellipsoid) -> (Geographic, f64) {
    let e2 = ellipsoid.e2();
    let distance = x.hypot(y);
    let mut latitude = z.atan2(distance * (1.0 - e2));
    // Contracts by e2 a step: below a nanometre in six.
    for _ in 0..8 {
        let sin = latitude.sin();
        let normal = ellipsoid.a / (1.0 - e2 * sin * sin).sqrt();
        latitude = (z + e2 * normal * sin).atan2(distance);
    }
    // Of the two usual formulas for the height, the sum of both holds at the
    // poles and at the equator alike.
    let (sin, cos) = latitude.sin_cos();
    let normal = ellipsoid.a / (1.0 - e2 * sin * sin).sqrt();
    let height = distance * cos + z * sin - normal * (1.0 - e2 * sin * sin);
    let place = Geographic {
        latitude,
        longitude: y.atan2(x),
    };
    (place, height)
}
