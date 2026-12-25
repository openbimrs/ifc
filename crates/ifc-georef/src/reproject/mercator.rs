//! The transverse Mercator projection by Krüger's series in the third
//! flattening `n`, to the fourth order (L. Krüger 1912; C. F. F. Karney,
//! "Transverse Mercator with an accuracy of a few nanometers", 2011, eq. 7 to
//! 35). For `n` of 1/600 the next order is below a micrometre within a zone and
//! its neighbours.

use super::{Ellipsoid, Geographic, MapCoordinate};

/// How far from its central meridian a point may lie, as the ratio of its
/// distance to the earth's radius: about 25 degrees at the equator. Farther
/// out a coordinate is a mistake, not a point of the zone.
const REACH: f64 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TransverseMercator {
    /// The first eccentricity.
    e: f64,
    /// Longitude of the central meridian, radians.
    central: f64,
    false_easting: f64,
    /// The rectifying radius times the scale on the central meridian.
    radius: f64,
    /// Conformal to rectifying coefficients, and back.
    alpha: [f64; 4],
    beta: [f64; 4],
}

impl TransverseMercator {
    pub(super) fn new(ellipsoid: Ellipsoid, central: f64, scale: f64, false_easting: f64) -> Self {
        let f = 1.0 / ellipsoid.rf;
        let n = f / (2.0 - f);
        let (n2, n3, n4) = (n * n, n * n * n, n * n * n * n);
        Self {
            e: ellipsoid.e2().sqrt(),
            central,
            false_easting,
            radius: scale * ellipsoid.a / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0),
            alpha: [
                n / 2.0 - 2.0 / 3.0 * n2 + 5.0 / 16.0 * n3 + 41.0 / 180.0 * n4,
                13.0 / 48.0 * n2 - 3.0 / 5.0 * n3 + 557.0 / 1440.0 * n4,
                61.0 / 240.0 * n3 - 103.0 / 140.0 * n4,
                49_561.0 / 161_280.0 * n4,
            ],
            beta: [
                n / 2.0 - 2.0 / 3.0 * n2 + 37.0 / 96.0 * n3 - n4 / 360.0,
                n2 / 48.0 + n3 / 15.0 - 437.0 / 1440.0 * n4,
                17.0 / 480.0 * n3 - 37.0 / 840.0 * n4,
                4397.0 / 161_280.0 * n4,
            ],
        }
    }

    /// `None` for a point beyond the projection's reach.
    pub(super) fn projected(&self, point: Geographic) -> Option<MapCoordinate> {
        let lambda = point.longitude - self.central;
        let tau = self.conformal(point.latitude.tan());
        let across = (lambda.sin() / tau.hypot(lambda.cos())).asinh();
        let along = tau.atan2(lambda.cos());
        if !across.is_finite() || across.abs() > REACH || lambda.cos() <= 0.0 {
            return None;
        }
        let (xi, eta) = series(along, across, &self.alpha, 1.0);
        Some(MapCoordinate {
            easting: self.false_easting + self.radius * eta,
            northing: self.radius * xi,
        })
    }

    /// `None` for coordinates beyond the projection's reach.
    pub(super) fn geographic(&self, point: MapCoordinate) -> Option<Geographic> {
        let xi = point.northing / self.radius;
        let eta = (point.easting - self.false_easting) / self.radius;
        if eta.abs() > REACH || xi.abs() >= std::f64::consts::FRAC_PI_2 {
            return None;
        }
        let (along, across) = series(xi, eta, &self.beta, -1.0);
        let conformal = along.sin() / across.sinh().hypot(along.cos());
        Some(Geographic {
            latitude: self.geodetic(conformal).atan(),
            longitude: self.central + across.sinh().atan2(along.cos()),
        })
    }

    /// The tangent of the conformal latitude from that of the geodetic one.
    fn conformal(&self, tau: f64) -> f64 {
        let sigma = (self.e * (self.e * tau / 1.0_f64.hypot(tau)).atanh()).sinh();
        tau * 1.0_f64.hypot(sigma) - sigma * 1.0_f64.hypot(tau)
    }

    /// The other way, by Newton's method: quadratic, and started within the
    /// flattening of the answer.
    fn geodetic(&self, wanted: f64) -> f64 {
        let e2 = self.e * self.e;
        let mut tau = wanted / (1.0 - e2);
        for _ in 0..6 {
            let found = self.conformal(tau);
            let step = (wanted - found) / 1.0_f64.hypot(found) * (1.0 + (1.0 - e2) * tau * tau)
                / ((1.0 - e2) * 1.0_f64.hypot(tau));
            tau += step;
            if step.abs() < 1e-15 * (1.0 + tau.abs()) {
                break;
            }
        }
        tau
    }
}

/// `(along, across)` corrected by the harmonics of `coefficients`.
fn series(along: f64, across: f64, coefficients: &[f64; 4], sign: f64) -> (f64, f64) {
    let (mut xi, mut eta) = (along, across);
    let mut order = 0.0;
    for coefficient in coefficients {
        order += 2.0;
        xi += sign * coefficient * (order * along).sin() * (order * across).cosh();
        eta += sign * coefficient * (order * along).cos() * (order * across).sinh();
    }
    (xi, eta)
}
