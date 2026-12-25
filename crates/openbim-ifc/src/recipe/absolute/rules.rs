//! What a shape is made of, and which of it is in the coordinates of the
//! product.

/// `(class, attributes in the same coordinates, attributes with coordinates of
/// their own)`. All rules of the supertypes of an entity apply. A class without
/// a rule is not moved.
pub(super) const RULES: &[(&str, &[&str], &[&str])] = &[
    ("IfcShapeModel", &["Items"], &[]),
    // Solids.
    ("IfcExtrudedAreaSolid", &["Position"], &["SweptArea"]),
    // `Axis` is relative to `Position`.
    ("IfcRevolvedAreaSolid", &["Position"], &["SweptArea"]),
    ("IfcSweptDiskSolid", &["Directrix"], &[]),
    ("IfcManifoldSolidBrep", &["Outer"], &[]),
    ("IfcFacetedBrepWithVoids", &["Voids"], &[]),
    ("IfcAdvancedBrepWithVoids", &["Voids"], &[]),
    ("IfcBooleanResult", &["FirstOperand", "SecondOperand"], &[]),
    ("IfcCsgSolid", &["TreeRootExpression"], &[]),
    ("IfcCsgPrimitive3D", &["Position"], &[]),
    ("IfcHalfSpaceSolid", &["BaseSurface"], &[]),
    (
        "IfcPolygonalBoundedHalfSpace",
        &["Position"],
        &["PolygonalBoundary"],
    ),
    ("IfcBoxedHalfSpace", &["Enclosure"], &[]),
    ("IfcBoundingBox", &["Corner"], &[]),
    // Maps: only where they are put.
    ("IfcMappedItem", &["MappingTarget"], &["MappingSource"]),
    ("IfcCartesianTransformationOperator", &["LocalOrigin"], &[]),
    // Faces and edges.
    ("IfcShellBasedSurfaceModel", &["SbsmBoundary"], &[]),
    ("IfcFaceBasedSurfaceModel", &["FbsmFaces"], &[]),
    ("IfcConnectedFaceSet", &["CfsFaces"], &[]),
    ("IfcFace", &["Bounds"], &[]),
    ("IfcFaceSurface", &["FaceSurface"], &[]),
    ("IfcFaceBound", &["Bound"], &[]),
    ("IfcPolyLoop", &["Polygon"], &[]),
    ("IfcEdgeLoop", &["EdgeList"], &[]),
    ("IfcOrientedEdge", &["EdgeElement"], &[]),
    ("IfcEdge", &["EdgeStart", "EdgeEnd"], &[]),
    ("IfcEdgeCurve", &["EdgeGeometry"], &[]),
    ("IfcVertexPoint", &["VertexGeometry"], &[]),
    ("IfcTessellatedFaceSet", &["Coordinates"], &[]),
    // Its corners are numbers of points.
    ("IfcIndexedPolygonalFace", &[], &[]),
    // Curves.
    ("IfcGeometricSet", &["Elements"], &[]),
    ("IfcPolyline", &["Points"], &[]),
    ("IfcIndexedPolyCurve", &["Points"], &[]),
    ("IfcTrimmedCurve", &["BasisCurve", "Trim1", "Trim2"], &[]),
    ("IfcConic", &["Position"], &[]),
    ("IfcLine", &["Pnt"], &[]),
    ("IfcCompositeCurve", &["Segments"], &[]),
    ("IfcCompositeCurveSegment", &["ParentCurve"], &[]),
    ("IfcBSplineCurve", &["ControlPointsList"], &[]),
    // Surfaces.
    ("IfcElementarySurface", &["Position"], &[]),
    (
        "IfcCurveBoundedPlane",
        &["BasisSurface"],
        &["OuterBoundary", "InnerBoundaries"],
    ),
    ("IfcBSplineSurface", &["ControlPointsList"], &[]),
    // Annotations.
    ("IfcTextLiteral", &["Placement"], &[]),
    (
        "IfcAnnotationFillArea",
        &["OuterBoundary", "InnerBoundaries"],
        &[],
    ),
    ("IfcPlacement", &["Location"], &[]),
];

/// The solids whose position may be left out, and that attribute.
pub(super) const OPTIONAL_POSITION: (&str, &str) = ("IfcSweptAreaSolid", "Position");

/// Points and placements, which files share between unrelated things.
pub(super) const PLACES: [&str; 3] = [
    "IfcCartesianPoint",
    "IfcPlacement",
    "IfcCartesianTransformationOperator",
];

/// Users of a shape that say nothing about where it is.
pub(super) const HARMLESS: [&str; 7] = [
    "IfcProductDefinitionShape",
    "IfcShapeAspect",
    "IfcStyledItem",
    "IfcPresentationLayerAssignment",
    "IfcIndexedColourMap",
    "IfcTextureCoordinate",
    "IfcConnectionGeometry",
];

/// Products other things are placed or loaded by, through more than their
/// placement.
pub(super) const ANCHORS: [&str; 6] = [
    "IfcGrid",
    "IfcAlignment",
    "IfcPositioningElement",
    "IfcLinearPositioningElement",
    "IfcStructuralItem",
    "IfcStructuralActivity",
];
