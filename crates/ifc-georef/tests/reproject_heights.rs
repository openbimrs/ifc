//! Heights and geocentric coordinates (#724) against PROJ 9.6.0 (`cct -d 6`):
//! `+proj=cart +ellps=GRS80`, `+proj=vgridshift +multiplier=1` over the same
//! GTX bytes this test writes, and `+proj=utm`.

use ifc_georef::reproject::{
    DatumShift, GeoidError, GeoidGrid, HeightReference, Helmert, Method, ReprojectError,
    SpatialReprojector, SpatialSystem,
};
use HeightReference::{Ellipsoid, Geoid};

/// 47 to 55 degrees north and 5 to 16 east in half degrees; the north-east
/// node has no value.
fn grid() -> Vec<u8> {
    let (rows, columns) = (17u8, 23u8);
    let mut bytes = Vec::new();
    for value in [47.0f64, 5.0, 0.5, 0.5] {
        bytes.extend(value.to_be_bytes());
    }
    bytes.extend(i32::from(rows).to_be_bytes());
    bytes.extend(i32::from(columns).to_be_bytes());
    for row in 0..rows {
        for column in 0..columns {
            let node = if (row, column) == (16, 22) {
                -88.8888
            } else {
                45.0 + 0.5 * f32::from(row) - 0.25 * f32::from(column)
            };
            bytes.extend(node.to_be_bytes());
        }
    }
    bytes
}

fn geoid() -> GeoidGrid {
    GeoidGrid::read(&grid()).expect("a grid")
}

fn utm(zone: u32, heights: HeightReference) -> SpatialSystem {
    SpatialSystem::from_epsg(25_800 + zone, heights).expect("a system")
}

const EARTH: SpatialSystem = SpatialSystem::GEOCENTRIC;

#[test]
fn heights_and_geocentric_points_agree_with_proj() {
    let earth = [3_993_000.0, 700_500.0, 4_907_000.0];
    for (from, to, point, expected, methods, accuracy) in [
        (
            EARTH,
            utm(32, Ellipsoid),
            earth,
            [567_212.530_992, 5_608_735.630_108, -387.698_829],
            vec![Method::Wgs84AsEtrs89],
            1.0,
        ),
        (
            EARTH,
            utm(32, Geoid),
            earth,
            [567_212.530_992, 5_608_735.630_108, -433.850_317],
            vec![Method::Wgs84AsEtrs89, Method::Geoid],
            1.02,
        ),
        (
            utm(33, Geoid),
            EARTH,
            [390_000.0, 5_820_000.0, 34.5],
            [3_783_790.936_989, 899_947.604_495, 5_038_215.213_884],
            vec![Method::Wgs84AsEtrs89, Method::Geoid],
            1.02,
        ),
        (
            utm(32, Ellipsoid),
            utm(33, Geoid),
            [691_000.0, 5_334_000.0, 560.25],
            [244_580.985_372, 5_336_514.093_373, 517.402_956],
            vec![Method::Geoid],
            0.02,
        ),
    ] {
        let grid = Some(geoid().with_accuracy(0.02));
        let there = SpatialReprojector::new(from, to, DatumShift::None, grid.clone());
        let found = there.expect("systems").point(point).expect("inside");
        for (a, b) in found.point.iter().zip(expected) {
            assert!((a - b).abs() < 2e-6, "{found:?}, not {expected:?}");
        }
        assert_eq!(found.methods, methods);
        assert!((found.accuracy.expect("stated") - accuracy).abs() < 1e-12);
        let back = SpatialReprojector::new(to, from, DatumShift::None, grid).expect("systems");
        let again = back.point(found.point).expect("inside").point;
        for (a, b) in again.iter().zip(point) {
            assert!((a - b).abs() < 2e-6, "{again:?}, not {point:?}");
        }
    }
}

/// Gauß-Krüger with national heights: the plan crosses the datum, the height
/// only where its reference changes.
#[test]
fn a_gauss_krueger_point_keeps_its_national_height() {
    let kruger = SpatialSystem::projected(31_467, Geoid).expect("a system");
    let shift = || DatumShift::Helmert(Helmert::DHDN_TO_ETRS89);
    let point = [3_513_245.12, 5_403_987.4, 312.75];
    let there = SpatialReprojector::new(kruger, utm(32, Geoid), shift(), None).expect("systems");
    let found = there.point(point).expect("inside");
    assert!((found.point[0] - 513_164.164_68).abs() < 2e-6, "{found:?}");
    assert!((found.point[2] - 312.75).abs() < 1e-12);
    assert_eq!(
        (found.methods, found.accuracy),
        (vec![Method::Helmert], Some(3.0))
    );

    // On to the earth's centre by way of ETRS89, and the same in two steps.
    let grid = || Some(geoid());
    let one = SpatialReprojector::new(kruger, EARTH, shift(), grid()).expect("systems");
    let two = SpatialReprojector::new(utm(32, Geoid), EARTH, DatumShift::None, grid());
    let (one, two) = (
        one.point(point).expect("inside"),
        two.expect("systems").point(found.point).expect("inside"),
    );
    for (a, b) in one.point.iter().zip(two.point) {
        assert!((a - b).abs() < 2e-6, "{one:?}, not {two:?}");
    }
    assert_eq!(
        one.methods,
        [Method::Wgs84AsEtrs89, Method::Helmert, Method::Geoid]
    );
    // The geoid grid states no accuracy, so the whole has none.
    assert_eq!(one.accuracy, None);
}

#[test]
fn what_is_missing_or_outside_is_refused() {
    let new =
        |from, to, grid| SpatialReprojector::new(from, to, DatumShift::None, grid).map(|_| ());
    assert_eq!(
        new(EARTH, utm(32, Geoid), None),
        Err(ReprojectError::GeoidNeeded)
    );
    assert_eq!(new(EARTH, utm(32, Ellipsoid), None), Ok(()));
    let kruger = SpatialSystem::projected(31_467, Geoid).expect("a system");
    assert!(matches!(
        new(kruger, utm(32, Geoid), None),
        Err(ReprojectError::ShiftNeeded { .. })
    ));
    assert_eq!(
        SpatialSystem::projected(31_467, Ellipsoid),
        Err(ReprojectError::EllipsoidalHeight(31_467))
    );
    assert_eq!(
        SpatialSystem::projected(4978, Ellipsoid),
        Err(ReprojectError::UnknownCode(4978))
    );
    assert_eq!(SpatialSystem::from_epsg(4978, Geoid), Ok(EARTH));
    assert_eq!(
        SpatialSystem::from_epsg(4326, Geoid),
        Err(ReprojectError::UnknownCode(4326))
    );

    let there = SpatialReprojector::new(
        utm(32, Ellipsoid),
        utm(32, Geoid),
        DatumShift::None,
        Some(geoid()),
    )
    .expect("systems");
    for axis in 0..3 {
        let mut point = [500_000.0, 5_600_000.0, 0.0];
        point[axis] = f64::NAN;
        assert_eq!(there.point(point), Err(ReprojectError::NonFinite));
    }
    // South of the grid, and in the cell of the node without a value.
    for (point, latitude) in [
        ([500_000.0, 5_100_000.0, 0.0], 46.05),
        ([945_000.0, 6_090_000.0, 0.0], 54.8),
    ] {
        let Err(ReprojectError::OutsideGrid {
            latitude: found, ..
        }) = there.point(point)
        else {
            panic!("{point:?} has no geoid height");
        };
        assert!((found - latitude).abs() < 0.1, "{found}");
    }
    let from_earth = SpatialReprojector::new(EARTH, utm(32, Ellipsoid), DatumShift::None, None)
        .expect("systems");
    // Millimetres, kilometres and nothing.
    for point in [
        [3.993e9, 7.005e8, 4.907e9],
        [3993.0, 700.5, 4907.0],
        [0.0; 3],
    ] {
        assert_eq!(
            from_earth.point(point),
            Err(ReprojectError::NotOnEarth(point))
        );
    }
    // On the other side of the earth, far from the zone.
    assert!(matches!(
        from_earth.point([-3_993_000.0, 700_500.0, 4_907_000.0]),
        Err(ReprojectError::OutsideZone { longitude, .. }) if longitude > 160.0
    ));
}

#[test]
fn a_damaged_geoid_grid_is_refused() {
    let good = grid();
    let read = |bytes: &[u8]| GeoidGrid::read(bytes).expect_err("refused");
    for length in (0..good.len()).step_by(11) {
        assert_eq!(read(&good[..length]), GeoidError::Truncated);
    }
    let with = |at: usize, bytes: &[u8]| {
        let mut file = good.clone();
        file[at..at + bytes.len()].copy_from_slice(bytes);
        file
    };
    for (at, bytes) in [
        (0, &f64::NAN.to_be_bytes()[..]),
        (0, &447.0f64.to_be_bytes()[..]),
        (16, &0.0f64.to_be_bytes()[..]),
        (32, &(-17i32).to_be_bytes()[..]),
        (32, &i32::MAX.to_be_bytes()[..]),
    ] {
        assert_eq!(read(&with(at, bytes)), GeoidError::Header, "{at}");
    }
    assert_eq!(
        read(b"NUM_OREC\x0b\0\0\0\0\0\0\0NUM_SREC\x0b\0\0\0\0\0\0\0NUM_FILE"),
        GeoidError::Header
    );
    for node in [f32::NAN, 1e9] {
        assert_eq!(read(&with(40, &node.to_be_bytes())), GeoidError::Node);
    }
}
