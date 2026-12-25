//! Measured quantities (#470) against the `Qto_*` values a file states, which
//! are worked out by hand here.
#![cfg(all(feature = "measure", feature = "ifc4", feature = "step"))]

use std::f64::consts::PI;

use ifc::{
    product_measures, Codec, EntityId, LayerBody, MeasureSource, Model, NoVolume, ProductMeasures,
    StepCodec, Value,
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

fn measure(model: &Model, product: u64, body: LayerBody) -> ProductMeasures {
    let mut found = product_measures(model, Some(&[EntityId(product)]), body);
    let (_, found) = found.remove(0);
    found.expect("measures").expect("a Body")
}

/// The value of quantity `id`.
fn stated(model: &Model, id: u64) -> f64 {
    let entity = model.get(EntityId(id)).expect("present");
    entity
        .attributes
        .get(3)
        .and_then(Value::as_f64)
        .expect("a number")
}

#[track_caller]
fn close(found: f64, expected: f64, slack: f64) {
    assert!((found - expected).abs() <= slack, "{found}, not {expected}");
}

/// At the origin and on a national grid, where a volume summed about the
/// world origin loses its digits.
const SITES: [&str; 2] = ["(0.,0.,0.)", "(691000000.,5334000000.,520000.)"];

#[test]
fn measures_match_the_stated_quantities() {
    let net = LayerBody::Net(Default::default());
    for site in SITES {
        let model = model(site);
        let wall = measure(&model, 20, LayerBody::Gross);
        let volume = wall.volume.expect("a solid");
        assert_eq!(volume.source, MeasureSource::Exact);
        close(volume.value, stated(&model, 91), 1e-6);
        close(wall.footprint_area.value, stated(&model, 93), 1e-6);
        // 2 x (4 x 0.3 + 4 x 2.5 + 0.3 x 2.5)
        close(wall.surface_area.value, 23.9, 1e-6);
        assert!(wall.openings.is_empty());

        let wall = measure(&model, 20, net);
        close(
            wall.volume.expect("a solid").value,
            stated(&model, 92),
            1e-6,
        );
        // Two window faces less, four reveals more.
        close(wall.surface_area.value, 23.9 - 2.4 + 1.32, 1e-6);
        // Seen from above the wall over the window still covers it.
        close(wall.footprint_area.value, stated(&model, 93), 1e-6);
        assert_eq!(wall.openings, [EntityId(25)]);

        let slab = measure(&model, 50, LayerBody::Gross);
        close(
            slab.volume.expect("a solid").value,
            stated(&model, 96),
            1e-6,
        );
        close(slab.footprint_area.value, stated(&model, 97), 1e-6);
    }
}

#[test]
fn curved_shapes_are_exact_or_say_how_far_off() {
    for site in SITES {
        let model = model(site);
        let column = measure(&model, 40, LayerBody::Gross);
        let volume = column.volume.expect("a solid");
        assert_eq!(volume.source, MeasureSource::Exact);
        close(volume.value, PI * 0.04 * 3.0, 1e-6);
        close(
            column.surface_area.value,
            PI * (2.0 * 0.04 + 0.4 * 3.0),
            1e-6,
        );
        // The footprint is the mesh's: a polygon in the circle.
        let footprint = column.footprint_area;
        assert_eq!(footprint.source, MeasureSource::Tessellated);
        let deviation = footprint.deviation.expect("certified");
        assert!(footprint.value <= PI * 0.04 + 1e-9);
        close(footprint.value, PI * 0.04, PI * 0.4 * deviation + 1e-6);

        let ball = measure(&model, 70, LayerBody::Gross);
        let volume = ball.volume.expect("a solid");
        let (exact, area) = (PI / 6.0, PI);
        let slack = match volume.source {
            MeasureSource::Exact => 1e-6,
            _ => 1.1 * area * volume.deviation.expect("certified"),
        };
        close(volume.value, exact, slack);
    }
}

#[test]
fn a_footprint_is_the_shape_seen_from_above() {
    let model = model(SITES[0]);
    // 4 x 0.3 x 0.1 tilted: 4 m seen at 0.8, and the plate's edge at 0.6.
    let roof = measure(&model, 60, LayerBody::Gross);
    close(roof.volume.expect("a solid").value, 0.12, 1e-6);
    close(
        roof.footprint_area.value,
        0.3 * (4.0 * 0.8 + 0.1 * 0.6),
        1e-6,
    );
    close(roof.bounds.max.x - roof.bounds.min.x, 3.26, 1e-6);
}

#[test]
fn a_surface_model_has_an_area_and_no_volume() {
    let model = model(SITES[0]);
    let sheet = measure(&model, 80, LayerBody::Gross);
    assert_eq!(sheet.volume, Err(NoVolume::NotASolid { enclosed: None }));
    close(sheet.surface_area.value, 2.0, 1e-9);
    close(sheet.footprint_area.value, 0.0, 1e-12);
}

/// A face set that leaves `Closed` unset and repeats each vertex for each
/// face is no declared solid; what it encloses is offered beside the refusal.
#[test]
fn an_undeclared_solid_says_what_it_encloses() {
    for site in SITES {
        let model = model(site);
        let wedge = measure(&model, 85, LayerBody::Gross);
        let Err(NoVolume::NotASolid {
            enclosed: Some(volume),
        }) = wedge.volume
        else {
            panic!("{:?}", wedge.volume);
        };
        close(volume.value, 0.5, 1e-6);
        close(wedge.footprint_area.value, 0.5, 1e-6);
    }
}

/// A triangle without area, as exporters leave where one face has a point its
/// neighbour does not, keeps a closed face set closed (#763).
#[test]
fn a_triangle_without_area_does_not_hide_the_volume() {
    // The corner of a cube, legs of 1000 mm; #5 halves the edge #1 to #2 in one
    // face, and (1, 2, 5) closes the gap to the other.
    let corner = |closed: &str| {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#12=IFCLOCALPLACEMENT($,#8);
#20=IFCSLAB('0YvctVUKr0kugbFTf53O20',$,'Corner',$,$,#12,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','Tessellation',(#23));
#23=IFCTRIANGULATEDFACESET(#24,$,{closed},((1,3,2),(1,2,5),(1,5,4),(5,2,4),(1,4,3),(2,3,4)),$);
#24=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1000.,0.,0.),(0.,1000.,0.),(0.,0.,1000.),(500.,0.,0.)));
ENDSEC;\nEND-ISO-10303-21;\n"
        );
        let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
        measure(&model, 20, LayerBody::Gross).volume
    };
    for closed in [".T.", "$"] {
        close(corner(closed).expect("a solid").value, 1.0 / 6.0, 1e-9);
    }
}

/// A tube bent into a full ring and cut in half, and two equal round bars that
/// cross at 60 degrees: the shapes of two exact-boolean defects of the kernel
/// (axiolid/kernel#137, #121).
#[test]
fn cut_rings_and_crossing_bars_have_their_volume() {
    let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O01',$,'P',$,$,$,$,(#3),#2);
#2=IFCUNITASSIGNMENT((#4,#5));
#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#8,$);
#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#5=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#7=IFCCARTESIANPOINT((0.,0.,0.));
#8=IFCAXIS2PLACEMENT3D(#7,$,$);
#9=IFCDIRECTION((0.,0.,1.));
#12=IFCLOCALPLACEMENT($,#8);
#20=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O20',$,'Ring',$,$,#12,#21,$,$);
#21=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));
#22=IFCSHAPEREPRESENTATION(#3,'Body','CSG',(#23));
#23=IFCBOOLEANRESULT(.DIFFERENCE.,#24,#30);
#24=IFCREVOLVEDAREASOLID(#25,#8,#28,6.283185307179586);
#25=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,#26,0.4,0.4,0.05,$,$);
#26=IFCAXIS2PLACEMENT2D(#27,$);
#27=IFCCARTESIANPOINT((2.,0.));
#28=IFCAXIS1PLACEMENT(#7,#29);
#29=IFCDIRECTION((0.,1.,0.));
#30=IFCBLOCK(#31,10.,10.,10.);
#31=IFCAXIS2PLACEMENT3D(#32,$,$);
#32=IFCCARTESIANPOINT((-5.,-5.,0.));
#40=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O40',$,'Bars',$,$,#12,#41,$,$);
#41=IFCPRODUCTDEFINITIONSHAPE($,$,(#42));
#42=IFCSHAPEREPRESENTATION(#3,'Body','CSG',(#43));
#43=IFCBOOLEANRESULT(.INTERSECTION.,#44,#47);
#44=IFCEXTRUDEDAREASOLID(#45,#46,#9,10.);
#45=IFCCIRCLEPROFILEDEF(.AREA.,$,$,0.5);
#46=IFCAXIS2PLACEMENT3D(#50,$,$);
#47=IFCEXTRUDEDAREASOLID(#45,#48,#9,10.);
#48=IFCAXIS2PLACEMENT3D(#51,#49,#29);
#49=IFCDIRECTION((0.8660254037844386,0.,0.5));
#60=IFCBUILDINGELEMENTPROXY('0YvctVUKr0kugbFTf53O60',$,'Half ring',$,$,#12,#61,$,$);
#61=IFCPRODUCTDEFINITIONSHAPE($,$,(#62));
#62=IFCSHAPEREPRESENTATION(#3,'Body','CSG',(#63));
#63=IFCBOOLEANRESULT(.INTERSECTION.,#64,#68);
#68=IFCEXTRUDEDAREASOLID(#69,#8,#9,10.);
#69=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,10.,10.);
#64=IFCREVOLVEDAREASOLID(#65,#8,#28,6.283185307179586);
#65=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,#66,1.,1.,0.2,$,$);
#66=IFCAXIS2PLACEMENT2D(#67,$);
#67=IFCCARTESIANPOINT((3.,0.));
#50=IFCCARTESIANPOINT((0.,0.,-5.));
#51=IFCCARTESIANPOINT((-4.330127018922193,0.,-2.5));
ENDSEC;\nEND-ISO-10303-21;\n";
    let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
    // Pappus: the section times the way of its centroid, half a turn.
    let ring = measure(&model, 20, LayerBody::Gross);
    let ring = ring.volume.expect("a volume");
    close(ring.value, 0.07 * 2.0 * PI, 1e-3);
    // Cut by an extrusion.
    let half = measure(&model, 60, LayerBody::Gross)
        .volume
        .expect("a volume");
    assert_eq!(half.source, MeasureSource::Exact);
    close(half.value, 0.64 * 3.0 * PI, 1e-6);
    // Two cylinders of radius r crossing at an angle share 16 r^3 / (3 sin).
    let bars = measure(&model, 40, LayerBody::Gross);
    let bars = bars.volume.expect("a volume");
    close(bars.value, 16.0 * 0.125 / (3.0 * 3f64.sqrt() / 2.0), 1e-2);
}

/// Primitives and cuts from them are exact (axiolid/kernel#559), at the origin
/// and at the coordinates of a map.
#[test]
fn primitives_are_exact() {
    // The ball reaches 0.4 m into the block.
    let lens = PI * 0.4 * 0.4 * (3.0 * 0.5 - 0.4) / 3.0;
    let shapes = [
        ("IFCBLOCK(#8,1000.,2000.,3000.)", 6.0),
        ("IFCRIGHTCIRCULARCYLINDER(#8,3000.,200.)", PI * 0.04 * 3.0),
        ("IFCRIGHTCIRCULARCONE(#8,3000.,200.)", PI * 0.04),
        ("IFCRECTANGULARPYRAMID(#8,1000.,2000.,3000.)", 2.0),
        ("IFCSPHERE(#8,500.)", PI / 6.0),
        // A block less the part of a ball that is in it.
        ("IFCBOOLEANRESULT(.DIFFERENCE.,#900,#901)", 8.0 - lens),
    ];
    for site in SITES {
        for (shape, volume) in &shapes {
            let text = String::from_utf8(StepCodec.write_bytes(&model(site)).expect("writes"));
            let text = text.expect("text").replace(
                "#73=IFCSPHERE(#8,500.);",
                &format!(
                    "#73={shape};
#900=IFCBLOCK(#902,2000.,2000.,2000.);
#901=IFCSPHERE(#904,500.);
#902=IFCAXIS2PLACEMENT3D(#903,$,$);
#903=IFCCARTESIANPOINT((-1000.,-1000.,100.));
#904=IFCAXIS2PLACEMENT3D(#905,$,$);
#905=IFCCARTESIANPOINT((0.,0.,0.));"
                ),
            );
            let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
            let found = measure(&model, 70, LayerBody::Gross)
                .volume
                .expect("a volume");
            assert_eq!(found.source, MeasureSource::Exact, "{shape}");
            close(found.value, *volume, 1e-6);
        }
    }
}

/// A bent handrail has triangles seen nearly edge-on (axiolid/kernel#564). Its
/// footprint is what is seen of it, and its volume does not depend on that.
#[test]
fn a_bent_bar_has_a_footprint() {
    let mut measured = 0;
    for site in SITES {
        for radius in [0.02, 0.025, 0.04, 0.06, 0.11] {
            for rise in [0.0, 0.5, 1.0] {
                let text = StepCodec.write_bytes(&model(site)).expect("writes");
                let text = String::from_utf8(text).expect("text").replace(
                    "#73=IFCSPHERE(#8,500.);",
                    &format!(
                        "#73=IFCSWEPTDISKSOLID(#900,{:?},$,$,$);
#900=IFCPOLYLINE((#7,#901,#902));
#901=IFCCARTESIANPOINT((2000.,0.,{rise:?}));
#902=IFCCARTESIANPOINT((2000.,2000.,{rise:?}));",
                        radius * 1000.0,
                        rise = rise * 1000.0
                    ),
                );
                let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
                let found = measure(&model, 70, LayerBody::Gross).footprint_area;
                // Two strips as wide as the bar, their corner once; the end of
                // a rising one is seen too.
                let strips = 2.0 * radius * 4.0;
                let slack = 0.02 * strips + 2.0 * radius * radius * rise + 0.01;
                close(found.value, strips, slack);
                measured += 1;
            }
        }
    }
    assert_eq!(measured, 30);
}

/// Pipes and bent bars are exact too (`axiolid-mesh-compile` 0.3.67).
#[test]
fn pipes_and_bent_bars_are_exact() {
    let round = |radius: f64| PI * radius * radius;
    let ring = round(0.1) - round(0.08);
    // A bar of 1 m, a quarter turn of radius 0.5 m and 2 m more.
    let bent = 3.0 + PI / 4.0;
    let shapes = [
        ("IFCEXTRUDEDAREASOLID(#900,#8,#9,3000.)", ring * 3.0),
        ("IFCSWEPTDISKSOLID(#901,100.,80.,$,$)", ring * bent),
        ("IFCSWEPTDISKSOLID(#901,20.,$,$,$)", round(0.02) * bent),
        ("IFCSWEPTDISKSOLID(#902,100.,80.,$,$)", ring * 3.0),
    ];
    for site in SITES {
        for (shape, volume) in &shapes {
            let text = StepCodec.write_bytes(&model(site)).expect("writes");
            let text = String::from_utf8(text).expect("text").replace(
                "#73=IFCSPHERE(#8,500.);",
                &format!(
                    "#73={shape};
#900=IFCCIRCLEHOLLOWPROFILEDEF(.AREA.,$,$,100.,20.);
#901=IFCINDEXEDPOLYCURVE(#903,(IFCLINEINDEX((1,2)),IFCARCINDEX((2,3,4)),IFCLINEINDEX((4,5))),$);
#902=IFCPOLYLINE((#7,#904));
#903=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1000.,0.,0.),(1353.5533905932738,146.44660940672625,0.),(1500.,500.,0.),(1500.,2500.,0.)),$);
#904=IFCCARTESIANPOINT((0.,1800.,2400.));"
                ),
            );
            let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
            let found = measure(&model, 70, LayerBody::Gross)
                .volume
                .expect("a volume");
            assert_eq!(found.source, MeasureSource::Exact, "{shape}");
            close(found.value, *volume, 1e-6);
        }
    }
}

/// Every triangle of a small, finely faceted part is smaller than the
/// tolerance squared, and the projection leaves such triangles out: the
/// footprint would be a part of it, or nothing, without an error.
#[test]
fn a_finely_faceted_small_part_keeps_its_footprint() {
    // A bolt of 8 mm across and 20 mm long, its caps fans of `sides`.
    for site in SITES {
        for sides in [12_u32, 60, 360] {
            let ring = |z: f64| {
                (0..sides).map(move |i| {
                    let angle = f64::from(i) * 2.0 * PI / f64::from(sides);
                    format!("({:?},{:?},{z:?})", 4.0 * angle.cos(), 4.0 * angle.sin())
                })
            };
            let points: Vec<String> = ["(0.,0.,0.)".into(), "(0.,0.,20.)".into()]
                .into_iter()
                .chain(ring(0.0))
                .chain(ring(20.0))
                // Half a micrometre beside the first corner: a sliver.
                .chain(["(4.,0.0005,0.)".to_owned()])
                .collect();
            let faces: Vec<String> = (0..sides)
                .flat_map(|i| {
                    let (a, b) = (3 + i, 3 + (i + 1) % sides);
                    let (c, d) = (a + sides, b + sides);
                    [[1, b, a], [2, c, d], [a, b, d], [a, d, c]]
                })
                .chain([[1, 3 + 2 * sides, 3]])
                .map(|[a, b, c]| format!("({a},{b},{c})"))
                .collect();
            let text = StepCodec.write_bytes(&model(site)).expect("writes");
            let text = String::from_utf8(text).expect("text").replace(
                "#73=IFCSPHERE(#8,500.);",
                &format!(
                    "#73=IFCTRIANGULATEDFACESET(#900,$,.T.,({}),$);
#900=IFCCARTESIANPOINTLIST3D(({}));",
                    faces.join(","),
                    points.join(",")
                ),
            );
            let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
            let found = measure(&model, 70, LayerBody::Gross).footprint_area.value;
            let sides = f64::from(sides);
            let polygon = sides / 2.0 * 0.004 * 0.004 * (2.0 * PI / sides).sin();
            close(found, polygon, polygon * 1e-4);
        }
    }
}

/// A step in the outline shorter than the tolerance is not merged away: two
/// plates of 10 mm, one shifted by 0.9 mm both ways.
#[test]
fn a_small_step_in_the_outline_counts() {
    for site in SITES {
        let text = StepCodec.write_bytes(&model(site)).expect("writes");
        let text = String::from_utf8(text).expect("text").replace(
            "#73=IFCSPHERE(#8,500.);",
            "#73=IFCTRIANGULATEDFACESET(#900,$,.F.,((1,2,3),(1,3,4),(5,6,7),(5,7,8)),$);
#900=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(10.,0.,0.),(10.,10.,0.),(0.,10.,0.),\
(0.9,0.9,5.),(10.9,0.9,5.),(10.9,10.9,5.),(0.9,10.9,5.)));",
        );
        let model = StepCodec.read_bytes(text.as_bytes()).expect("parses");
        let found = measure(&model, 70, LayerBody::Gross).footprint_area.value;
        close(found, (200.0 - 9.1 * 9.1) * 1e-6, 1e-10);
    }
}
