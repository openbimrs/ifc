//! NTv2 grids (`.gsb`): shifts in latitude and longitude at the nodes of one or
//! more nested grids, interpolated between them.
//!
//! A file is an overview header of eleven 16-byte records (an 8-byte name, an
//! 8-byte value), then each grid: eleven records and its nodes, four 32-bit
//! floats each (latitude shift, longitude shift and the accuracy of both),
//! south to north and, within a row, east to west. Angles are arc seconds and
//! longitudes count westwards. Both byte orders occur; the count in the first
//! record tells which.

use std::fmt;

use super::{Ellipsoid, Geographic};

const RECORD: usize = 16;
const HEADER: usize = 11 * RECORD;

/// More nodes than any published grid has; a larger count is damage, not data.
const MAX_NODES: usize = 1 << 27;

/// Why bytes are no NTv2 grid this crate can use.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ntv2Error {
    /// They do not begin as an NTv2 file does.
    NotNtv2,
    /// They end before the file does.
    Truncated,
    /// A header record is not the one the format has there.
    Record {
        /// The name expected.
        expected: &'static str,
    },
    /// Shifts in another unit than arc seconds.
    Unit(String),
    /// The grid is not from DHDN (Bessel 1841) to ETRS89 (GRS80), by the axes
    /// of its ellipsoids.
    Datum,
    /// A grid whose limits, spacing and node count do not agree, or a node that
    /// is not a number.
    Grid(String),
}

impl fmt::Display for Ntv2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotNtv2 => f.write_str("not an NTv2 file"),
            Self::Truncated => f.write_str("the NTv2 file is truncated"),
            Self::Record { expected } => write!(f, "no {expected} record where NTv2 has it"),
            Self::Unit(unit) => write!(f, "shifts in {unit:?}, not in seconds"),
            Self::Datum => f.write_str("not a grid from Bessel 1841 to GRS80"),
            Self::Grid(name) => write!(f, "grid {name:?} contradicts itself"),
        }
    }
}

impl std::error::Error for Ntv2Error {}

/// An NTv2 grid from DHDN to ETRS89, such as BeTA2007.
#[derive(Debug, Clone, PartialEq)]
pub struct Ntv2Grid {
    grids: Vec<Grid>,
    accuracy: Option<f64>,
}

/// One grid of the file: angles in arc seconds, longitude westwards.
#[derive(Debug, Clone, PartialEq)]
struct Grid {
    south: f64,
    east: f64,
    lat_step: f64,
    lon_step: f64,
    rows: usize,
    columns: usize,
    nodes: Vec<[f32; 4]>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    big_endian: bool,
}

impl<'a> Reader<'a> {
    fn record(&self, at: usize, name: &'static str) -> Result<&'a [u8; 8], Ntv2Error> {
        let record = self
            .bytes
            .get(at..at + RECORD)
            .ok_or(Ntv2Error::Truncated)?;
        let (label, value) = record.split_at(8);
        if !label.starts_with(name.as_bytes()) {
            return Err(Ntv2Error::Record { expected: name });
        }
        value.try_into().map_err(|_| Ntv2Error::Truncated)
    }

    fn integer(&self, at: usize, name: &'static str) -> Result<usize, Ntv2Error> {
        let value = self.record(at, name)?;
        let word = [value[0], value[1], value[2], value[3]];
        let value = if self.big_endian {
            i32::from_be_bytes(word)
        } else {
            i32::from_le_bytes(word)
        };
        usize::try_from(value).map_err(|_| Ntv2Error::Record { expected: name })
    }

    fn real(&self, at: usize, name: &'static str) -> Result<f64, Ntv2Error> {
        let value = *self.record(at, name)?;
        Ok(if self.big_endian {
            f64::from_be_bytes(value)
        } else {
            f64::from_le_bytes(value)
        })
    }

    fn text(&self, at: usize, name: &'static str) -> Result<String, Ntv2Error> {
        let value = self.record(at, name)?;
        let text = String::from_utf8_lossy(value);
        Ok(text.trim_matches(['\0', ' ']).to_owned())
    }

    fn single(&self, at: usize) -> Option<f32> {
        let word: [u8; 4] = self.bytes.get(at..at + 4)?.try_into().ok()?;
        Some(if self.big_endian {
            f32::from_be_bytes(word)
        } else {
            f32::from_le_bytes(word)
        })
    }
}

impl Ntv2Grid {
    /// Read the grids of an NTv2 file.
    ///
    /// # Errors
    ///
    /// [`Ntv2Error`].
    pub fn read(bytes: &[u8]) -> Result<Self, Ntv2Error> {
        if !bytes.starts_with(b"NUM_OREC") {
            return Err(Ntv2Error::NotNtv2);
        }
        let mut reader = Reader {
            bytes,
            big_endian: false,
        };
        if reader.integer(0, "NUM_OREC") != Ok(11) {
            reader.big_endian = true;
            if reader.integer(0, "NUM_OREC")? != 11 {
                return Err(Ntv2Error::NotNtv2);
            }
        }
        if reader.integer(RECORD, "NUM_SREC")? != 11 {
            return Err(Ntv2Error::Record {
                expected: "NUM_SREC",
            });
        }
        let count = reader.integer(2 * RECORD, "NUM_FILE")?;
        let unit = reader.text(3 * RECORD, "GS_TYPE")?;
        if unit != "SECONDS" {
            return Err(Ntv2Error::Unit(unit));
        }
        for (at, name, ellipsoid, minor) in [
            (7, "MAJOR_F", Ellipsoid::BESSEL_1841, false),
            (8, "MINOR_F", Ellipsoid::BESSEL_1841, true),
            (9, "MAJOR_T", Ellipsoid::GRS80, false),
            (10, "MINOR_T", Ellipsoid::GRS80, true),
        ] {
            let axis = if minor {
                ellipsoid.a * (1.0 - 1.0 / ellipsoid.rf)
            } else {
                ellipsoid.a
            };
            // Files round the axes; half a metre tells every pair apart.
            let found = reader.real(at * RECORD, name)?;
            if !((axis - 0.5)..(axis + 0.5)).contains(&found) {
                return Err(Ntv2Error::Datum);
            }
        }
        let mut grids = Vec::new();
        let mut at = HEADER;
        for _ in 0..count {
            let grid = Grid::read(&reader, at)?;
            at += HEADER + grid.nodes.len() * RECORD;
            grids.push(grid);
        }
        if grids.is_empty() {
            return Err(Ntv2Error::Truncated);
        }
        // The finest first: a point takes the densest grid that covers it.
        grids.sort_by(|a, b| (a.lat_step * a.lon_step).total_cmp(&(b.lat_step * b.lon_step)));
        Ok(Self {
            grids,
            accuracy: None,
        })
    }

    /// State the grid's accuracy in metres, as its publisher does, for answers
    /// where the grid's own nodes state none. BeTA2007 is 0.9 m (EPSG:15948),
    /// and its nodes say nothing.
    #[must_use]
    pub const fn with_accuracy(mut self, metres: f64) -> Self {
        self.accuracy = Some(metres);
        self
    }

    /// `point` on the other datum and the accuracy stated there: `forward` from
    /// the grid's source, else to it. `None` outside every grid.
    pub(super) fn shift(
        &self,
        point: Geographic,
        forward: bool,
    ) -> Option<(Geographic, Option<f64>)> {
        let seconds = |radians: f64| radians.to_degrees() * 3600.0;
        let radians = |seconds: f64| (seconds / 3600.0).to_radians();
        let start = [seconds(point.latitude), -seconds(point.longitude)];
        let add = |[lat, lon]: [f64; 2], shift: &[f64; 4], sign: f64| {
            [lat + sign * shift[0], lon + sign * shift[1]]
        };
        let (moved, shift) = if forward {
            let shift = self.at(start)?;
            (add(start, &shift, 1.0), shift)
        } else {
            // The shift is that of the point sought: start at the given one and
            // let it settle. It varies by less than a millionth of a distance.
            let mut found = start;
            let mut shift = self.at(start)?;
            for _ in 0..10 {
                let next = add(start, &shift, -1.0);
                let change = (next[0] - found[0]).abs().max((next[1] - found[1]).abs());
                found = next;
                shift = self.at(found)?;
                if change < 1e-9 {
                    break;
                }
            }
            (add(start, &shift, -1.0), shift)
        };
        // A second of arc is 31 m along a meridian.
        let metres = shift[2].hypot(shift[3] * point.latitude.cos()) * 30.9;
        let stated = shift[2] > 0.0 || shift[3] > 0.0;
        Some((
            Geographic {
                latitude: radians(moved[0]),
                longitude: -radians(moved[1]),
            },
            if stated { Some(metres) } else { self.accuracy },
        ))
    }

    /// The four values at a point, from the finest grid that covers it.
    fn at(&self, point: [f64; 2]) -> Option<[f64; 4]> {
        self.grids.iter().find_map(|grid| grid.at(point))
    }
}

impl Grid {
    fn read(reader: &Reader<'_>, at: usize) -> Result<Self, Ntv2Error> {
        let name = reader.text(at, "SUB_NAME")?;
        reader.text(at + RECORD, "PARENT")?;
        let real = |index: usize, label| reader.real(at + index * RECORD, label);
        let (south, north) = (real(4, "S_LAT")?, real(5, "N_LAT")?);
        let (east, west) = (real(6, "E_LONG")?, real(7, "W_LONG")?);
        let (lat_step, lon_step) = (real(8, "LAT_INC")?, real(9, "LONG_INC")?);
        let count = reader.integer(at + 10 * RECORD, "GS_COUNT")?;
        let broken = || Ntv2Error::Grid(name.clone());
        // How many nodes a side has, when its length is that of whole steps.
        let nodes = |length: f64, step: f64| -> Option<usize> {
            let steps = length / step;
            let whole = steps.round();
            let fits = step > 0.0 && (1.0..1e6).contains(&whole) && (steps - whole).abs() < 1e-3;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            fits.then(|| whole as usize + 1)
        };
        let rows = nodes(north - south, lat_step).ok_or_else(broken)?;
        let columns = nodes(west - east, lon_step).ok_or_else(broken)?;
        if rows.checked_mul(columns) != Some(count) || count > MAX_NODES {
            return Err(broken());
        }
        let first = at + HEADER;
        let end = first + count * RECORD;
        if reader.bytes.len() < end {
            return Err(Ntv2Error::Truncated);
        }
        let mut found = Vec::with_capacity(count);
        for node in (first..end).step_by(RECORD) {
            let mut values = [0.0f32; 4];
            for (index, value) in values.iter_mut().enumerate() {
                *value = reader
                    .single(node + 4 * index)
                    .filter(|value| value.is_finite())
                    .ok_or_else(broken)?;
            }
            found.push(values);
        }
        Ok(Self {
            south,
            east,
            lat_step,
            lon_step,
            rows,
            columns,
            nodes: found,
        })
    }

    /// Bilinear between the four nodes around the point; `None` outside.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn at(&self, [lat, lon]: [f64; 2]) -> Option<[f64; 4]> {
        let place = |value: f64, start: f64, step: f64, count: usize| {
            let steps = (value - start) / step;
            // A node on the edge, up to the rounding of a radian.
            let last = (count - 1) as f64;
            if !(-1e-9..=last + 1e-9).contains(&steps) {
                return None;
            }
            let steps = steps.clamp(0.0, last);
            let cell = (steps.floor() as usize).min(count - 2);
            Some((cell, steps - cell as f64))
        };
        let (row, up) = place(lat, self.south, self.lat_step, self.rows)?;
        let (column, across) = place(lon, self.east, self.lon_step, self.columns)?;
        let node = |row: usize, column: usize| self.nodes[row * self.columns + column];
        let corners = [
            (node(row, column), (1.0 - up) * (1.0 - across)),
            (node(row, column + 1), (1.0 - up) * across),
            (node(row + 1, column), up * (1.0 - across)),
            (node(row + 1, column + 1), up * across),
        ];
        let mut out = [0.0; 4];
        for (values, weight) in corners {
            for (sum, value) in out.iter_mut().zip(values) {
                *sum += weight * f64::from(value);
            }
        }
        Some(out)
    }
}
