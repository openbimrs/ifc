//! Bodies cut by a plane (#513), against outlines worked out by hand.
#![cfg(all(feature = "section", feature = "ifc4", feature = "step"))]

use std::f64::consts::PI;

use ifc::geometry::GeometryError;
use ifc::{
    product_sections, Codec, EntityId, LayerBody, Model, ProductSection, SectionPlane, StepCodec,
};

/// In millimetres: a wall 4000 x 300 x 2500 with a 1000 x 1200 window opening,
/// a round column of radius 200 and height 3000, an L-shaped slab, a tilted
/// roof plate, a sphere-topped post and an open sheet.
fn model(site: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4,#5,#6));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#5=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#6=IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#10=IFCCARTESIANPOINT({site});
#11=IFCAXIS2PLACEMENT3D(#10,$,$);
#12=IFCLOCALPLACEMENT($,#11);
#20=IFCWALL('0YvctVUKr0kugbFTf53O20',$,'Wall',$,$,#12,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#23));
#23=IFCEXTRUDEDAREASOLID(#24,#8,#9,2500.);
#24=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,4000.,300.);
#25=IFCOPENINGELEMENT('0YvctVUKr0kugbFTf53O25',$,'Window',$,$,#26,#27,$,.OPENING.);
#26=IFCLOCALPLACEMENT(#12,#29);
#27=IFCPRODUCTDEFINITIONSHAPE($,$,(#28));
#28=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#30));
#29=IFCAXIS2PLACEMENT3D(#32,$,$);
#30=IFCEXTRUDEDAREASOLID(#31,#8,#9,1200.);
#31=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1000.,600.);
#32=IFCCARTESIANPOINT((0.,0.,800.));
#33=IFCRELVOIDSELEMENT('0YvctVUKr0kugbFTf53O33',$,$,$,#20,#25);
#40=IFCCOLUMN('0YvctVUKr0kugbFTf53O40',$,'Column',$,$,#12,#41,$,$);
#41=IFCPRODUCTDEFINITIONSHAPE($,$,(#42));
#42=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#43));
#43=IFCEXTRUDEDAREASOLID(#44,#8,#9,3000.);
#44=IFCCIRCLEPROFILEDEF(.AREA.,$,$,200.);
#50=IFCSLAB('0YvctVUKr0kugbFTf53O50',$,'Slab',$,$,#12,#51,$,$);
#51=IFCPRODUCTDEFINITIONSHAPE($,$,(#52));
#52=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#53));
#53=IFCEXTRUDEDAREASOLID(#54,#8,#9,200.);
#54=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#55);
#55=IFCINDEXEDPOLYCURVE(#56,$,$);
#56=IFCCARTESIANPOINTLIST2D(((0.,0.),(6000.,0.),(6000.,2000.),(3000.,2000.),(3000.,5000.),(0.,5000.),(0.,0.)));
#60=IFCROOF('0YvctVUKr0kugbFTf53O60',$,'Roof',$,$,#61,#64,$,$);
#61=IFCLOCALPLACEMENT(#12,#62);
#62=IFCAXIS2PLACEMENT3D(#7,#63,#67);
#63=IFCDIRECTION((0.6,0.,0.8));
#64=IFCPRODUCTDEFINITIONSHAPE($,$,(#65));
#65=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#66));
#66=IFCEXTRUDEDAREASOLID(#24,#8,#9,100.);
#67=IFCDIRECTION((0.8,0.,-0.6));
#70=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O70',$,'Ball',$,$,#12,#71,$,$);
#71=IFCPRODUCTDEFINITIONSHAPE($,$,(#72));
#72=IFCSHAPEREPRESENTATION(#3,'Body','CSG',(#73));
#73=IFCSPHERE(#8,500.);
#80=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O80',$,'Sheet',$,$,#12,#81,$,$);
#81=IFCPRODUCTDEFINITIONSHAPE($,$,(#82));
#82=IFCSHAPEREPRESENTATION(#3,'Body','Tessellation',(#83));
#83=IFCTRIANGULATEDFACESET(#84,$,.F.,((1,2,3),(1,3,4)),$);
#84=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(2000.,0.,0.),(2000.,0.,1000.),(0.,0.,1000.)));
#85=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O85',$,'Wedge',$,$,#12,#86,$,$);
#86=IFCPRODUCTDEFINITIONSHAPE($,$,(#87));
#87=IFCSHAPEREPRESENTATION(#3,'Body','Tessellation',(#88));
#88=IFCTRIANGULATEDFACESET(#89,$,$,((1,2,3),(4,5,6),(7,8,9),(10,11,12)),$);
#89=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(0.,1000.,0.),(1000.,0.,0.),(0.,0.,0.),(1000.,0.,0.),(0.,0.,3000.),(1000.,0.,0.),(0.,1000.,0.),(0.,0.,3000.),(0.,1000.,0.),(0.,0.,0.),(0.,0.,3000.)));
#90=IFCELEMENTQUANTITY('0YvctVUKr0kugbFTf53O90',$,'Qto_WallBaseQuantities',$,$,(#91,#92,#93));
#91=IFCQUANTITYVOLUME('GrossVolume',$,$,3.,$);
#92=IFCQUANTITYVOLUME('NetVolume',$,$,2.64,$);
#93=IFCQUANTITYAREA('GrossFootprintArea',$,$,1.2,$);
#94=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O94',$,$,$,(#20),#90);
#95=IFCELEMENTQUANTITY('0YvctVUKr0kugbFTf53O95',$,'Qto_SlabBaseQuantities',$,$,(#96,#97));
#96=IFCQUANTITYVOLUME('GrossVolume',$,$,4.2,$);
#97=IFCQUANTITYAREA('GrossArea',$,$,21.,$);
#98=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O98',$,$,$,(#50),#95);
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

const SITES: [[f64; 3]; 2] = [[0.0; 3], [691_000.0, 5_334_000.0, 520.0]];

fn at(site: [f64; 3]) -> Model {
    let [x, y, z] = site.map(|metres| metres * 1000.0);
    model(&format!("({x:?},{y:?},{z:?})"))
}

fn cut(model: &Model, product: u64, body: LayerBody, plane: &SectionPlane) -> ProductSection {
    let (_, found) = product_sections(model, Some(&[EntityId(product)]), body, plane).remove(0);
    found.expect("cut").expect("a Body")
}

fn plan(site: [f64; 3], height: f64) -> SectionPlane {
    SectionPlane::new(
        [site[0], site[1], site[2] + height],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
    )
    .expect("a plane")
}

fn net() -> LayerBody {
    LayerBody::Net(Default::default())
}

/// `[min x, min y, max x, max y]` of a ring.
fn extent(ring: &[[f64; 2]]) -> [f64; 4] {
    ring.iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |e, p| {
            [
                e[0].min(p[0]),
                e[1].min(p[1]),
                e[2].max(p[0]),
                e[3].max(p[1]),
            ]
        })
}

#[track_caller]
fn close<const N: usize>(found: [f64; N], expected: [f64; N], slack: f64) {
    assert!(
        found
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() <= slack),
        "{found:?} is not {expected:?}"
    );
}

#[test]
fn a_plan_of_a_wall_shows_its_window() {
    for site in SITES {
        let model = at(site);
        let plane = plan(site, 1.0);
        let gross = cut(&model, 20, LayerBody::Gross, &plane);
        assert_eq!(gross.regions.len(), 1);
        assert_eq!(gross.regions[0].item, EntityId(23));
        assert_eq!(gross.regions[0].outer.len(), 4, "corners only");
        close(
            extent(&gross.regions[0].outer),
            [-2.0, -0.15, 2.0, 0.15],
            1e-8,
        );

        let mut net = cut(&model, 20, net(), &plane);
        assert_eq!(net.openings, [EntityId(25)]);
        net.regions
            .sort_by(|a, b| a.outer[0][0].total_cmp(&b.outer[0][0]));
        let [left, right] = &net.regions[..] else {
            panic!("two pieces beside the window: {:?}", net.regions)
        };
        close(extent(&left.outer), [-2.0, -0.15, -0.5, 0.15], 1e-8);
        close(extent(&right.outer), [0.5, -0.15, 2.0, 0.15], 1e-8);
        // Below the sill the wall is whole.
        let sill = cut(&model, 20, self::net(), &plan(site, 0.5));
        assert_eq!(sill.regions.len(), 1);
    }
}

/// Along the wall's axis the window is a hole; the ring runs clockwise.
#[test]
fn an_elevation_cut_has_the_window_as_a_hole() {
    for site in SITES {
        let plane = SectionPlane::new(site, [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]).expect("a plane");
        let found = cut(&at(site), 20, net(), &plane);
        let [region] = &found.regions[..] else {
            panic!("one piece: {:?}", found.regions)
        };
        close(extent(&region.outer), [-2.0, 0.0, 2.0, 2.5], 1e-8);
        assert_eq!(region.holes.len(), 1);
        close(extent(&region.holes[0]), [-0.5, 0.8, 0.5, 2.0], 1e-8);
        assert!((region.area() - (10.0 - 1.2)).abs() < 1e-7);
        // Back in the world, on the wall's axis.
        let corner = plane.to_world([2.0, 2.5]);
        close(corner, [site[0] + 2.0, site[1], site[2] + 2.5], 1e-9);
    }
}

#[test]
fn curves_are_cut_within_a_millimetre() {
    for site in SITES {
        let model = at(site);
        let column = cut(&model, 40, LayerBody::Gross, &plan(site, 1.2));
        let radius = |point: &[f64; 2]| point[0].hypot(point[1]);
        assert_eq!(column.regions.len(), 1);
        for point in &column.regions[0].outer {
            assert!((radius(point) - 0.2).abs() < 1e-3);
        }
        assert!((column.regions[0].area() - PI * 0.04).abs() < 2.0 * PI * 0.2 * 1e-3);
        // A ball of 0.5 m, 0.3 m above its centre.
        let ball = cut(&model, 70, LayerBody::Gross, &plan(site, 0.3));
        assert!((ball.regions[0].area() - PI * 0.16).abs() < 2.0 * PI * 0.4 * 2e-3);
    }
}

/// The L of the slab, concave, and the plate of the roof in its own slope.
#[test]
fn concave_and_tilted_shapes_keep_their_outline() {
    for site in SITES {
        let model = at(site);
        let slab = cut(&model, 50, LayerBody::Gross, &plan(site, 0.1));
        assert_eq!(slab.regions[0].outer.len(), 6);
        assert!((slab.regions[0].area() - 21.0).abs() < 1e-7);
        // Half way through its 100 mm, along its normal.
        let normal = [0.6, 0.0, 0.8];
        let middle = [0, 1, 2].map(|axis| site[axis] + 0.05 * normal[axis]);
        let plane = SectionPlane::new(middle, normal, [0.8, 0.0, -0.6]).expect("a plane");
        let roof = cut(&model, 60, LayerBody::Gross, &plane);
        close(
            extent(&roof.regions[0].outer),
            [-2.0, -0.15, 2.0, 0.15],
            1e-8,
        );
    }
}

/// A face in the plane has material on one side only.
#[test]
fn a_plane_that_only_touches_cuts_nothing() {
    let model = at(SITES[0]);
    for height in [0.0, 0.2, 7.0] {
        let slab = cut(&model, 50, LayerBody::Gross, &plan(SITES[0], height));
        assert!(slab.regions.is_empty(), "{height}");
    }
}

/// The wedge closes without a `Closed`; the sheet does not close.
#[test]
fn what_the_file_calls_no_solid_is_cut_only_when_it_closes() {
    let model = at(SITES[0]);
    let wedge = cut(&model, 85, LayerBody::Gross, &plan(SITES[0], 1.5));
    assert_eq!(wedge.undeclared, [EntityId(88)]);
    assert!((wedge.regions[0].area() - 0.125).abs() < 1e-9);
    let sheet = product_sections(
        &model,
        Some(&[EntityId(80)]),
        LayerBody::Gross,
        &plan(SITES[0], 0.5),
    );
    assert!(matches!(
        sheet[0].1,
        Err(GeometryError::NotASolid {
            entity: EntityId(83),
            ..
        })
    ));
}

#[test]
fn a_plane_needs_two_directions() {
    let up = [0.0, 0.0, 1.0];
    assert!(SectionPlane::new([0.0; 3], up, [0.0, 0.0, -2.0]).is_none());
    assert!(SectionPlane::new([0.0; 3], [0.0; 3], [1.0, 0.0, 0.0]).is_none());
    assert!(SectionPlane::horizontal(f64::NAN).is_none());
    // The x axis is squared to the normal.
    let plane = SectionPlane::new([0.0; 3], up, [3.0, 0.0, 4.0]).expect("a plane");
    close(plane.to_world([2.0, 1.0]), [2.0, 1.0, 0.0], 1e-15);
}

/// A weld's centre line beside its solid has nothing to cut.
#[test]
fn a_curve_in_the_body_is_left_out() {
    let text = StepCodec.write_bytes(&at(SITES[0])).expect("writes");
    let text = String::from_utf8(text).expect("text").replace(
        "'CSG',(#73))",
        "'CSG',(#900,#73));\n#900=IFCPOLYLINE((#7,#32))",
    );
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    for body in [LayerBody::Gross, net()] {
        let ball = cut(&model, 70, body, &plan(SITES[0], 0.1));
        assert_eq!(ball.regions.len(), 1);
        assert_eq!(ball.regions[0].item, EntityId(73));
    }
}
