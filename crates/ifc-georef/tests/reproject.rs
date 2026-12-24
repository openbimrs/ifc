//! Reprojection (#723) against PROJ 9.6.0 (`cct -d 6`), whose pipelines are
//! `+proj=tmerc` or `+proj=utm`, `+proj=hgridshift` and `+proj=helmert
//! +convention=position_vector`.
//!
//! The grid tests write a small NTv2 file with a grid nested in another; PROJ
//! read the same bytes. BeTA2007 itself is not committed: name it in
//! `IFC_BETA2007_GSB` to check it too.

use ifc_georef::reproject::{
    DatumShift, Helmert, MapCoordinate, Method, Ntv2Error, Ntv2Grid, ReprojectError, Reprojector,
};

const fn at(easting: f64, northing: f64) -> MapCoordinate {
    MapCoordinate { easting, northing }
}

type Case = (u32, u32, MapCoordinate, MapCoordinate);

/// Every case, and each back again, within `slack` metres.
#[track_caller]
fn check(cases: &[Case], shift: &DatumShift, method: Method, slack: f64) {
    for (from, to, point, expected) in cases {
        let there = Reprojector::new(*from, *to, shift.clone()).expect("a system each");
        let found = there.point(*point).expect("inside");
        assert_eq!(found.method, method);
        let off = (found.point.easting - expected.easting)
            .hypot(found.point.northing - expected.northing);
        assert!(
            off < slack,
            "{from} to {to}: {found:?}, {off} m from {expected:?}"
        );
        let back = Reprojector::new(*to, *from, shift.clone()).expect("a system each");
        let again = back.point(found.point).expect("inside").point;
        let off = (again.easting - point.easting).hypot(again.northing - point.northing);
        assert!(off < 2e-6, "{from} to {to} and back: {off} m off");
    }
}

#[test]
fn zones_of_one_datum_agree_with_proj() {
    let cases = [
        (
            25_832,
            25_833,
            at(691_000.0, 5_334_000.0),
            at(244_580.985_372, 5_336_514.093_373),
        ),
        (
            25_832,
            25_833,
            at(512_345.678, 5_903_210.123),
            at(112_464.556_787, 5_918_979.965_7),
        ),
        (
            25_833,
            25_832,
            at(390_000.0, 5_820_000.0),
            at(797_044.015_52, 5_827_780.011_268),
        ),
        (
            31_466,
            31_467,
            at(2_560_000.0, 5_650_000.0),
            at(3_349_365.000_752, 5_651_844.077_036),
        ),
        (
            31_467,
            31_468,
            at(3_650_000.0, 5_480_000.0),
            at(4_432_454.372_157, 5_478_359.609_386),
        ),
        (
            31_468,
            31_469,
            at(4_600_000.0, 5_660_000.0),
            at(5_389_744.114_278, 5_660_208.909_843),
        ),
        (
            31_469,
            31_468,
            at(5_410_000.0, 5_655_000.0),
            at(4_620_451.682_988, 5_655_619.916_585),
        ),
        (
            31_467,
            31_466,
            at(3_400_000.0, 5_700_000.0),
            at(2_608_622.827_892, 5_700_176.531_588),
        ),
    ];
    check(&cases, &DatumShift::None, Method::Projection, 2e-6);
    let same = Reprojector::new(25_832, 25_832, DatumShift::None).expect("one system");
    let found = same.point(cases[0].2).expect("inside");
    assert!((found.point.easting - 691_000.0).abs() < 1e-6);
    assert_eq!(found.accuracy, Some(1e-4));
}

#[test]
fn helmert_agrees_with_proj_and_states_its_accuracy() {
    let cases = [
        (
            31_466,
            25_832,
            at(2_560_000.0, 5_650_000.0),
            at(349_351.794_871, 5_650_024.263_719),
        ),
        (
            31_467,
            25_832,
            at(3_513_245.12, 5_403_987.4),
            at(513_164.164_68, 5_402_265.622_953),
        ),
        (
            31_468,
            25_833,
            at(4_468_000.0, 5_335_000.0),
            at(244_794.318_46, 5_338_914.161_455),
        ),
        (
            31_469,
            25_833,
            at(5_410_000.0, 5_655_000.0),
            at(409_899.667_64, 5_653_183.344_924),
        ),
    ];
    // Back again drops the height the shift makes, some tens of metres, which
    // is about a millimetre on the ground.
    for (from, to, point, expected) in cases {
        let shift = DatumShift::Helmert(Helmert::DHDN_TO_ETRS89);
        let there = Reprojector::new(from, to, shift.clone()).expect("a system each");
        let found = there.point(point).expect("inside");
        assert_eq!((found.method, found.accuracy), (Method::Helmert, Some(3.0)));
        assert!(
            (found.point.easting - expected.easting).abs() < 2e-6,
            "{found:?}"
        );
        assert!(
            (found.point.northing - expected.northing).abs() < 2e-6,
            "{found:?}"
        );
        let back = Reprojector::new(to, from, shift).expect("a system each");
        let again = back.point(found.point).expect("inside").point;
        assert!((again.easting - point.easting).abs() < 2e-3, "{again:?}");
        assert!((again.northing - point.northing).abs() < 2e-3, "{again:?}");
    }
    let shift = DatumShift::Helmert(Helmert::DHDN_TO_ETRS89);
    // The other way PROJ transposes the matrix of small angles, which is not its
    // inverse: PROJ's own forward shift misses the point by 0.6 mm. Here it is
    // inverted, so the two differ by that much.
    let to_dhdn = Reprojector::new(25_832, 31_467, shift).expect("a system each");
    let found = to_dhdn
        .point(at(565_000.0, 5_934_000.0))
        .expect("inside")
        .point;
    let off = (found.easting - 3_565_097.056_501).hypot(found.northing - 5_935_935.340_411);
    assert!((1e-4..1e-3).contains(&off), "{off} m from PROJ");
}

/// Little- or big-endian NTv2 bytes.
struct Writer {
    bytes: Vec<u8>,
    big: bool,
}

enum Field<'a> {
    Text(&'a str),
    Real(f64),
    Count(i32),
}

impl Writer {
    fn record(&mut self, name: &str, field: &Field<'_>) {
        self.bytes.extend(format!("{name:<8}").bytes());
        match field {
            Field::Text(text) => self.bytes.extend(format!("{text:<8}").bytes()),
            Field::Real(value) if self.big => self.bytes.extend(value.to_be_bytes()),
            Field::Real(value) => self.bytes.extend(value.to_le_bytes()),
            Field::Count(value) => {
                let word = if self.big {
                    value.to_be_bytes()
                } else {
                    value.to_le_bytes()
                };
                self.bytes.extend(word);
                self.bytes.extend([0; 4]);
            }
        }
    }

    /// `[south, north, east, west, step]` in seconds, longitudes westwards.
    fn grid(&mut self, name: &str, limits: [f64; 5], node: impl Fn(f32, f32) -> [f32; 4]) {
        let [south, north, east, west, step] = limits;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let side = |length: f64| (length / step).round() as u16 + 1;
        let (rows, columns) = (side(north - south), side(west - east));
        self.record("SUB_NAME", &Field::Text(name));
        self.record("PARENT", &Field::Text("NONE"));
        self.record("CREATED", &Field::Text("241224"));
        self.record("UPDATED", &Field::Text("241224"));
        for (name, value) in [
            ("S_LAT", south),
            ("N_LAT", north),
            ("E_LONG", east),
            ("W_LONG", west),
            ("LAT_INC", step),
            ("LONG_INC", step),
        ] {
            self.record(name, &Field::Real(value));
        }
        self.record(
            "GS_COUNT",
            &Field::Count(i32::from(rows) * i32::from(columns)),
        );
        for row in 0..rows {
            for column in 0..columns {
                for value in node(f32::from(row), f32::from(column)) {
                    let word = if self.big {
                        value.to_be_bytes()
                    } else {
                        value.to_le_bytes()
                    };
                    self.bytes.extend(word);
                }
            }
        }
    }
}

/// 50 to 52 degrees north and 8 to 10 east in half degrees, with 50.5 to 51
/// north and 8.5 to 9 east again in quarter degrees.
fn small(big: bool) -> Vec<u8> {
    let mut file = Writer {
        bytes: Vec::new(),
        big,
    };
    file.record("NUM_OREC", &Field::Count(11));
    file.record("NUM_SREC", &Field::Count(11));
    file.record("NUM_FILE", &Field::Count(2));
    for (name, text) in [
        ("GS_TYPE", "SECONDS"),
        ("VERSION", "NTv2.0"),
        ("SYSTEM_F", "DHDN90"),
        ("SYSTEM_T", "ETRS89"),
    ] {
        file.record(name, &Field::Text(text));
    }
    for (name, value) in [
        ("MAJOR_F", 6_377_397.155),
        ("MINOR_F", 6_356_078.963),
        ("MAJOR_T", 6_378_137.0),
        ("MINOR_T", 6_356_752.314),
    ] {
        file.record(name, &Field::Real(value));
    }
    file.grid(
        "OUTER",
        [180_000.0, 187_200.0, -36_000.0, -28_800.0, 1_800.0],
        |i, j| {
            [
                -5.0 + 0.125 * i + 0.0625 * j,
                3.0 + 0.25 * i - 0.125 * j,
                0.0,
                0.0,
            ]
        },
    );
    file.grid(
        "INNER",
        [181_800.0, 183_600.0, -32_400.0, -30_600.0, 900.0],
        |i, j| [-4.0 + 0.5 * i, 2.0 - 0.5 * j, 0.002, 0.003],
    );
    file.bytes
}

#[test]
fn a_grid_agrees_with_proj_nested_and_in_both_byte_orders() {
    let cases = [
        // Outside the inner grid, and inside it, both ways.
        (
            31_467,
            25_832,
            at(3_460_000.0, 5_560_000.0),
            at(459_956.505_955, 5_558_198.870_121),
        ),
        (
            31_467,
            25_832,
            at(3_480_000.0, 5_625_000.0),
            at(479_977.073_422, 5_623_219.605_558),
        ),
        (
            31_467,
            25_832,
            at(3_520_000.0, 5_700_000.0),
            at(519_926.646_004, 5_698_164.570_402),
        ),
        (
            25_832,
            31_467,
            at(470_000.0, 5_630_000.0),
            at(3_470_014.739_6, 5_631_778.574_149),
        ),
        (
            25_832,
            31_467,
            at(530_000.0, 5_700_000.0),
            at(3_530_076.703_907, 5_701_836.530_362),
        ),
    ];
    let little = Ntv2Grid::read(&small(false)).expect("a grid");
    assert_eq!(Ntv2Grid::read(&small(true)).expect("a grid"), little);
    let shift = DatumShift::Ntv2(little.clone());
    check(&cases, &shift, Method::Ntv2, 5e-6);

    // The inner grid's nodes state an accuracy; for the outer the caller does.
    let accuracy = |grid: Ntv2Grid, point| {
        let there = Reprojector::new(31_467, 25_832, DatumShift::Ntv2(grid)).expect("systems");
        there.point(point).expect("inside").accuracy
    };
    assert_eq!(accuracy(little.clone(), cases[0].2), None);
    assert_eq!(
        accuracy(little.clone().with_accuracy(0.9), cases[0].2),
        Some(0.9)
    );
    let stated = accuracy(little.with_accuracy(0.9), cases[1].2).expect("stated");
    // 0.002" of latitude and 0.003" of longitude at 50.7 degrees.
    assert!((stated - 0.085).abs() < 0.002, "{stated}");
}

/// The published grid, when it is at hand.
#[test]
fn beta2007_agrees_with_proj() {
    let Some(path) = std::env::var_os("IFC_BETA2007_GSB") else {
        eprintln!("skipped: IFC_BETA2007_GSB names no file");
        return;
    };
    let grid = Ntv2Grid::read(&std::fs::read(path).expect("readable")).expect("a grid");
    let cases = [
        (
            31_466,
            25_832,
            at(2_560_000.0, 5_650_000.0),
            at(349_350.366_993, 5_650_024.581_779),
        ),
        (
            31_467,
            25_832,
            at(3_513_245.12, 5_403_987.4),
            at(513_164.500_777, 5_402_265.242_343),
        ),
        (
            31_468,
            25_833,
            at(4_468_000.0, 5_335_000.0),
            at(244_794.895_124, 5_338_914.903_719),
        ),
        (
            31_469,
            25_833,
            at(5_410_000.0, 5_655_000.0),
            at(409_898.879_915, 5_653_183.667_868),
        ),
        (
            25_832,
            31_467,
            at(565_000.0, 5_934_000.0),
            at(3_565_096.324_73, 5_935_935.224_877),
        ),
        (
            25_833,
            31_468,
            at(390_000.0, 5_820_000.0),
            at(4_593_696.420_454, 5_821_546.397_874),
        ),
    ];
    check(&cases, &DatumShift::Ntv2(grid), Method::Ntv2, 5e-6);
}

#[test]
fn what_has_no_answer_is_refused() {
    let new = |from, to, shift| Reprojector::new(from, to, shift).map(|_| ());
    assert_eq!(
        new(4326, 25_832, DatumShift::None),
        Err(ReprojectError::UnknownCode(4326))
    );
    assert_eq!(
        new(25_832, 25_831, DatumShift::None),
        Err(ReprojectError::UnknownCode(25_831))
    );
    assert!(matches!(
        new(31_467, 25_832, DatumShift::None),
        Err(ReprojectError::ShiftNeeded { .. })
    ));

    let grid = Ntv2Grid::read(&small(false)).expect("a grid");
    let there = Reprojector::new(31_467, 25_832, DatumShift::Ntv2(grid)).expect("systems");
    for coordinate in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            there.point(at(coordinate, 0.0)),
            Err(ReprojectError::NonFinite)
        );
        assert_eq!(
            there.point(at(0.0, coordinate)),
            Err(ReprojectError::NonFinite)
        );
    }
    // Hamburg, north of the grid.
    let Err(ReprojectError::OutsideGrid {
        latitude,
        longitude,
    }) = there.point(at(3_565_000.0, 5_935_000.0))
    else {
        panic!("outside the grid");
    };
    assert!((latitude - 53.55).abs() < 0.05 && (longitude - 9.98).abs() < 0.05);
    // Millimetres, and swapped axes.
    for slip in [
        at(3_500_000_000.0, 5_600_000_000.0),
        at(5_600_000.0, 25_500_000.0),
    ] {
        assert_eq!(
            there.point(slip),
            Err(ReprojectError::OutsideProjection(slip))
        );
    }
}

#[test]
fn a_damaged_grid_is_refused() {
    let good = small(false);
    let read = |bytes: &[u8]| Ntv2Grid::read(bytes).expect_err("refused");
    assert_eq!(read(b""), Ntv2Error::NotNtv2);
    assert_eq!(read(b"NTv2 GeoTIFF"), Ntv2Error::NotNtv2);
    // Cut anywhere it is refused, never read past its end.
    for length in (8..good.len()).step_by(7) {
        let _ = read(&good[..length]);
    }
    assert_eq!(read(&good[..good.len() - 1]), Ntv2Error::Truncated);
    let with = |at: usize, bytes: &[u8]| {
        let mut file = good.clone();
        file[at..at + bytes.len()].copy_from_slice(bytes);
        file
    };
    assert_eq!(
        read(&with(56, b"MINUTES ")),
        Ntv2Error::Unit("MINUTES".into())
    );
    // Another ellipsoid: a grid between other datums.
    let wgs = 6_378_206.4_f64.to_le_bytes();
    assert_eq!(read(&with(7 * 16 + 8, &wgs)), Ntv2Error::Datum);
    let grid = 11 * 16;
    // A step of zero, a count that is not the nodes', a node that is no number.
    for (at, bytes) in [
        (grid + 8 * 16 + 8, &0.0f64.to_le_bytes()[..]),
        (grid + 10 * 16 + 8, &i32::MAX.to_le_bytes()[..]),
        (2 * grid, &f32::NAN.to_le_bytes()[..]),
    ] {
        assert_eq!(read(&with(at, bytes)), Ntv2Error::Grid("OUTER".into()));
    }
    assert_eq!(
        read(&with(grid, b"NOT_NAME")),
        Ntv2Error::Record {
            expected: "SUB_NAME"
        }
    );
}
