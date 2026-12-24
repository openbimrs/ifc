//! Geoid grids in the GTX form: how far a height reference surface lies above
//! the ellipsoid, at the nodes of a regular grid.
//!
//! Forty bytes, big-endian: the latitude and longitude of the south-west node
//! and the steps between nodes in degrees, then the numbers of rows and
//! columns; then one 32-bit float per node in metres, south to north and, within
//! a row, west to east. `-88.8888` marks a node without a value.

use std::fmt;

use super::Geographic;

const HEADER: usize = 40;
const UNKNOWN: f32 = -88.8888;
const MAX_NODES: usize = 1 << 28;

/// Why bytes are no geoid grid.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeoidError {
    /// They end before the grid does.
    Truncated,
    /// The header's limits, steps and counts make no grid on the earth, as in a
    /// file of another format.
    Header,
    /// A node that is not a number, or higher than any geoid.
    Node,
}

impl fmt::Display for GeoidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Truncated => "the geoid grid is truncated",
            Self::Header => "not a GTX geoid grid: its header describes none",
            Self::Node => "the geoid grid holds a node that is no height",
        })
    }
}

impl std::error::Error for GeoidError {}

/// The height of a reference surface above GRS80, such as GCG2016 for DHHN2016.
///
/// A GTX file does not say which surface it is of; the caller does by using it.
#[derive(Debug, Clone, PartialEq)]
pub struct GeoidGrid {
    south: f64,
    west: f64,
    lat_step: f64,
    lon_step: f64,
    rows: usize,
    columns: usize,
    nodes: Vec<f32>,
    accuracy: Option<f64>,
}

impl GeoidGrid {
    /// Read a GTX grid.
    ///
    /// # Errors
    ///
    /// [`GeoidError`].
    pub fn read(bytes: &[u8]) -> Result<Self, GeoidError> {
        let real = |at: usize| -> Option<f64> {
            Some(f64::from_be_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
        };
        let count = |at: usize| -> Option<i32> {
            Some(i32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
        };
        let header = || {
            Some((
                [real(0)?, real(8)?, real(16)?, real(24)?],
                [count(32)?, count(36)?],
            ))
        };
        let ([south, west, lat_step, lon_step], [rows, columns]) =
            header().ok_or(GeoidError::Truncated)?;
        let side = |start: f64, step: f64, nodes: i32, limit: f64| {
            let fits = step > 1e-6
                && nodes >= 2
                && start.abs() <= limit
                && start + step * f64::from(nodes - 1) <= limit + step;
            fits.then(|| usize::try_from(nodes).ok()).flatten()
        };
        let rows = side(south, lat_step, rows, 90.0).ok_or(GeoidError::Header)?;
        let columns = side(west, lon_step, columns, 360.0).ok_or(GeoidError::Header)?;
        let nodes = rows
            .checked_mul(columns)
            .filter(|nodes| *nodes <= MAX_NODES)
            .ok_or(GeoidError::Header)?;
        let data = bytes
            .get(HEADER..HEADER + nodes * 4)
            .ok_or(GeoidError::Truncated)?;
        let nodes: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| f32::from_be_bytes(*word))
            .collect();
        // The geoid stays within 110 m of the ellipsoid.
        if nodes.iter().any(|node| !(-200.0..=200.0).contains(node)) {
            return Err(GeoidError::Node);
        }
        Ok(Self {
            south,
            west,
            lat_step,
            lon_step,
            rows,
            columns,
            nodes,
            accuracy: None,
        })
    }

    /// State the grid's accuracy in metres, as its publisher does; the format
    /// has no place for it.
    #[must_use]
    pub const fn with_accuracy(mut self, metres: f64) -> Self {
        self.accuracy = Some(metres);
        self
    }

    pub(super) const fn accuracy(&self) -> Option<f64> {
        self.accuracy
    }

    /// The surface's height above the ellipsoid, bilinear between the four
    /// nodes around the point; `None` outside the grid and beside a node
    /// without a value.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn height(&self, point: Geographic) -> Option<f64> {
        let place = |value: f64, start: f64, step: f64, count: usize| {
            let steps = (value - start) / step;
            let last = (count - 1) as f64;
            if !(-1e-9..=last + 1e-9).contains(&steps) {
                return None;
            }
            let steps = steps.clamp(0.0, last);
            let cell = (steps.floor() as usize).min(count - 2);
            Some((cell, steps - cell as f64))
        };
        let latitude = point.latitude.to_degrees();
        let longitude = point.longitude.to_degrees();
        let (row, up) = place(latitude, self.south, self.lat_step, self.rows)?;
        // A world grid may start at 0 or at -180.
        let (column, across) = [longitude, longitude + 360.0, longitude - 360.0]
            .into_iter()
            .find_map(|value| place(value, self.west, self.lon_step, self.columns))?;
        let mut sum = 0.0;
        for (row, column, weight) in [
            (row, column, (1.0 - up) * (1.0 - across)),
            (row, column + 1, (1.0 - up) * across),
            (row + 1, column, up * (1.0 - across)),
            (row + 1, column + 1, up * across),
        ] {
            let node = self.nodes[row * self.columns + column];
            if (node - UNKNOWN).abs() < 1e-3 {
                return None;
            }
            sum += weight * f64::from(node);
        }
        Some(sum)
    }
}
