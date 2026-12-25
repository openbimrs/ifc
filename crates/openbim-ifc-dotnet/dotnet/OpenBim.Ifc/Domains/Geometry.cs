// Geometry (#328, #367, ADR 0021), mirroring the shared binding core:
// placements with the selected Body, the metadata of a graph, whose wire
// payload crosses separately (ProductGraph), of a mesh, whose arrays
// cross separately (MeshedProduct), and of a product's polylines (#458),
// whose positions cross separately (CurvedProduct).

namespace OpenBim.Ifc;

/// <summary>Why one product has no placement, representation, graph or mesh.</summary>
/// <param name="Code"><c>unsupported</c>, <c>invalid-model</c>, <c>missing-reference</c> or <c>budget-exceeded</c>.</param>
/// <param name="Entity">The entity at fault, when the refusal names one.</param>
/// <param name="Message">A one-line explanation.</param>
public sealed record GeometryRefusal(
    string Code,
    ulong? Entity,
    string Message);

/// <summary>The <c>IfcShapeRepresentation</c> selected as a product's Body, and its context.</summary>
/// <param name="Id">The representation's entity id.</param>
/// <param name="Identifier"><c>RepresentationIdentifier</c>, e.g. <c>Body</c>.</param>
/// <param name="RepresentationType"><c>RepresentationType</c>, e.g. <c>SweptSolid</c>.</param>
/// <param name="Context"><c>ContextOfItems</c>.</param>
/// <param name="ContextType">The context's <c>ContextType</c>, e.g. <c>Model</c>.</param>
/// <param name="ContextIdentifier">The context's <c>ContextIdentifier</c>, e.g. <c>Body</c>.</param>
/// <param name="TargetView">A sub-context's <c>TargetView</c>, e.g. <c>MODEL_VIEW</c>.</param>
public sealed record SelectedRepresentation(
    ulong Id,
    string? Identifier,
    string? RepresentationType,
    ulong? Context,
    string? ContextType,
    string? ContextIdentifier,
    string? TargetView);

/// <summary>One product's world placement and selected Body representation.</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Transform">The world placement, a column-major 4x4 in metres; null when refused.</param>
/// <param name="Representation">The Body; null for a product with no solid representation (an axis only).</param>
/// <param name="Refusal">Why the placement or the selection was refused.</param>
public sealed record ProductPlacement(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<double>? Transform,
    SelectedRepresentation? Representation,
    GeometryRefusal? Refusal);

/// <summary>One measure of a <see cref="ProductMeasures"/> (#470).</summary>
/// <param name="Value">Square or cubic metres.</param>
/// <param name="Source"><c>exact</c> (the exact boundary) or <c>tessellated</c> (its triangles).</param>
/// <param name="Deviation">The certified distance in metres within which the authored surface lies of what was measured; null when none is certified.</param>
public sealed record Measured(
    double Value,
    string Source,
    double? Deviation);

/// <summary>What one product's Body measures (#470), in metres. A product without a Body has no measures and no refusal.</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Volume">The enclosed volume; null for a shape that is no declared solid.</param>
/// <param name="UndeclaredVolume">What such a shape encloses, when its triangles happen to close.</param>
/// <param name="SurfaceArea">The area of its surface.</param>
/// <param name="FootprintArea">The area seen from above, along world Z.</param>
/// <param name="BoundsMin">The lower corner of the world bounds, x, y and z.</param>
/// <param name="BoundsMax">The upper corner.</param>
/// <param name="Openings">The openings subtracted; empty for gross measures.</param>
/// <param name="Refusal">Why there are no measures.</param>
public sealed record ProductMeasures(
    ulong Id,
    string? GlobalId,
    string TypeName,
    Measured? Volume,
    Measured? UndeclaredVolume,
    Measured? SurfaceArea,
    Measured? FootprintArea,
    EquatableList<double>? BoundsMin,
    EquatableList<double>? BoundsMax,
    EquatableList<ulong> Openings,
    GeometryRefusal? Refusal);

/// <summary>A cutting plane in world metres (#818). Seen against <paramref name="Normal"/>, <paramref name="XAxis"/> points right.</summary>
/// <param name="Origin">A point of the plane, the origin of the outlines' coordinates: x, y and z.</param>
/// <param name="Normal">Its normal, of any length.</param>
/// <param name="XAxis">The direction of the outlines' x axis; its part along the normal is taken off.</param>
public sealed record SectionPlane(
    EquatableList<double> Origin,
    EquatableList<double> Normal,
    EquatableList<double> XAxis)
{
    /// <summary>The horizontal plane at <paramref name="elevation"/>, seen from above, with the world's x and y axes: a floor plan.</summary>
    public static SectionPlane Horizontal(double elevation) => new(
        new EquatableList<double>(new[] { 0.0, 0.0, elevation }),
        new EquatableList<double>(new[] { 0.0, 0.0, 1.0 }),
        new EquatableList<double>(new[] { 1.0, 0.0, 0.0 }));
}

/// <summary>One connected piece of a cut. A ring is a list of points, each x and y in the plane in metres, and does not repeat the first.</summary>
/// <param name="Item">The representation item it was cut from; a style or material is found by it.</param>
/// <param name="Outer">Its outline, counter-clockwise.</param>
/// <param name="Holes">Its holes, clockwise.</param>
public sealed record SectionRegion(
    ulong Item,
    EquatableList<EquatableList<double>> Outer,
    EquatableList<EquatableList<EquatableList<double>>> Holes);

/// <summary>One product's Body cut by a plane (#513). A product without a Body has no regions and no refusal.</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Regions">The pieces; empty when the plane misses the Body or only touches it.</param>
/// <param name="Openings">The openings subtracted; empty for a gross cut.</param>
/// <param name="Undeclared">The items cut although the file does not declare them solids, as their faces close.</param>
/// <param name="Refusal">Why it could not be cut.</param>
public sealed record ProductSection(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<SectionRegion> Regions,
    EquatableList<ulong> Openings,
    EquatableList<ulong> Undeclared,
    GeometryRefusal? Refusal);

/// <summary>One product's geometry graph, without its payload (<see cref="ProductGraph"/> carries it).</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Transform">The world placement, a column-major 4x4 in metres. The graph already has it applied: never apply it again. Null when refused.</param>
/// <param name="Encoding"><c>json</c> or <c>cbor</c>.</param>
/// <param name="PayloadSize">Bytes of the wire payload; 0 without one.</param>
/// <param name="Refusal">Why there is no graph. No payload and no refusal: a product with no Body representation.</param>
public sealed record ProductGeometry(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<double>? Transform,
    string Encoding,
    long PayloadSize,
    GeometryRefusal? Refusal);

/// <summary>The surface colour a mesh is painted with (#449): its representation item's <c>IfcStyledItem</c>, else its styled presentation layer, else its material's <c>IfcMaterialDefinitionRepresentation</c>.</summary>
/// <param name="Red">Red, in [0, 1].</param>
/// <param name="Green">Green, in [0, 1].</param>
/// <param name="Blue">Blue, in [0, 1].</param>
/// <param name="Transparency">In [0, 1], 0 opaque; null when the file states none, which the standard reads as opaque.</param>
/// <param name="Source">Which assignment supplied it, in that precedence: <c>item</c>, <c>layer</c>, <c>material</c> or <c>materialSet</c> (#603).</param>
/// <param name="SourceEntity">The <c>IfcStyledItem</c>, the layer assignment, the <c>IfcMaterial</c> or, for <c>materialSet</c>, the layer, profile, constituent set or material list (or a usage of one) whose materials all state the colour.</param>
/// <param name="SurfaceStyle">The <c>IfcSurfaceStyle</c> the colour is read from.</param>
/// <param name="SourceMaterials">For <c>materialSet</c>, the materials of the set that colour the item: every one, or the constituents its shape aspects name (ascending id, distinct); empty otherwise.</param>
public sealed record SurfaceColour(
    double Red,
    double Green,
    double Blue,
    double? Transparency,
    string Source,
    ulong SourceEntity,
    ulong SurfaceStyle,
    EquatableList<ulong> SourceMaterials);

/// <summary>One product's mesh, without its arrays (<see cref="MeshedProduct"/> carries them).</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Transform">The world placement, a column-major 4x4 in metres: a vertex's world position is this matrix applied to it. Null when refused.</param>
/// <param name="VertexCount">Vertices: a third of the positions.</param>
/// <param name="TriangleCount">Triangles: a third of the indices.</param>
/// <param name="Refusal">Why there is no mesh. No vertices and no refusal: a product with no Body representation.</param>
/// <param name="Colour">The surface colour the Body's items agree on; null when nothing colours the product or its colour is refused.</param>
/// <param name="ColourRefusal">Why the colour could not be resolved: <c>ambiguous</c> (two styled items or two colours at one level, a layer or profile set of several materials, a constituent set no shape aspect resolves, or Body items of different colours), or a shared geometry code. Never refuses the mesh itself.</param>
/// <param name="Closure"><c>solid</c> when the mesh bounds a volume the file declared, <c>surface</c> for a surface (an area, no volume), <c>unknown</c> for an empty or refused mesh (#458).</param>
public sealed record ProductMesh(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<double>? Transform,
    long VertexCount,
    long TriangleCount,
    GeometryRefusal? Refusal,
    SurfaceColour? Colour,
    GeometryRefusal? ColourRefusal,
    string Closure);

/// <summary>One curve of a <see cref="ProductCurves"/>, as a slice of its positions (#458).</summary>
/// <param name="Curve">The IFC curve it was compiled from, when the lowering names one.</param>
/// <param name="FirstVertex">Its first vertex in the product's positions.</param>
/// <param name="VertexCount">How many vertices it has.</param>
/// <param name="Closed">Whether it is closed: its last vertex repeats its first.</param>
/// <param name="ChordBound">The certified bound, metres, on how far the exact curve lies from the polyline: 0 for a polyline the file authored.</param>
/// <param name="ChordRequested">The chord budget, metres: one millimetre.</param>
public sealed record ProductPolyline(
    ulong? Curve,
    long FirstVertex,
    long VertexCount,
    bool Closed,
    double ChordBound,
    double ChordRequested);

/// <summary>One product's curves, without their positions (<see cref="CurvedProduct"/> carries them).</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Transform">The world placement, a column-major 4x4 in metres: a vertex's world position is this matrix applied to it. Null when refused.</param>
/// <param name="VertexCount">Vertices of every polyline together: a third of the positions.</param>
/// <param name="Polylines">The curves in authored order. Empty with no refusal: a product without the representation, or with no curves.</param>
/// <param name="Refusal">Why there are no polylines: a curve the reference compiler has no certified polyline for (an implicit curve, an offset of an offset) is <c>unsupported</c>, naming the product; trimmed, composite, offset and intrinsic curves compile (#506).</param>
/// <param name="Skipped">The representation's text literals and annotation fill areas, by entity id in authored order: not drawn, and not a refusal (#512).</param>
public sealed record ProductCurves(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<double>? Transform,
    long VertexCount,
    EquatableList<ProductPolyline> Polylines,
    GeometryRefusal? Refusal,
    EquatableList<ulong> Skipped);

/// <summary>One material layer of a <see cref="ProductLayers"/>, as a range of its arrays (#700).</summary>
/// <param name="Index">Its place in <c>IfcMaterialLayerSet.MaterialLayers</c>.</param>
/// <param name="Layer">The <c>IfcMaterialLayer</c>.</param>
/// <param name="Material">Its <c>IfcMaterial</c>; null for an air gap.</param>
/// <param name="Thickness">Its thickness, metres.</param>
/// <param name="FirstVertex">Its first vertex in the product's positions.</param>
/// <param name="VertexCount">How many vertices it has.</param>
/// <param name="FirstIndex">Its first entry in the product's indices.</param>
/// <param name="IndexCount">How many entries it has, three per triangle.</param>
/// <param name="Closure"><c>solid</c>, <c>surface</c>, or <c>unknown</c> for a layer of no thickness, whose ranges are empty.</param>
public sealed record LayerMesh(
    long Index,
    ulong Layer,
    ulong? Material,
    double Thickness,
    long FirstVertex,
    long VertexCount,
    long FirstIndex,
    long IndexCount,
    string Closure);

/// <summary>One product's Body split by material layer, without its arrays (<see cref="LayeredProduct"/> carries them).</summary>
/// <param name="Id">The product's entity id.</param>
/// <param name="GlobalId">Its <c>GlobalId</c>.</param>
/// <param name="TypeName">Its entity type, upper-case.</param>
/// <param name="Transform">The world transform, a column-major 4x4 in metres, of the frame the positions, the normal and the boundaries are in. Null when refused.</param>
/// <param name="Usage">The <c>IfcMaterialLayerSetUsage</c>.</param>
/// <param name="LayerSet">The <c>IfcMaterialLayerSet</c>.</param>
/// <param name="Normal">The unit normal of the planes between the layers.</param>
/// <param name="Boundaries">The signed distances of those planes along the normal, metres, one more than there are layers.</param>
/// <param name="Layers">The layers, in the order of the set. Empty with no refusal: a product without a layer set usage, or without a Body.</param>
/// <param name="Openings">The openings subtracted; empty for a gross Body.</param>
/// <param name="TakenAsApplied">The openings the Body is taken to carry already.</param>
/// <param name="Refusal">Why there are no layers.</param>
/// <param name="RefusedLayer">The index of the layer that could not be split off, when that is why.</param>
public sealed record ProductLayers(
    ulong Id,
    string? GlobalId,
    string TypeName,
    EquatableList<double>? Transform,
    ulong? Usage,
    ulong? LayerSet,
    EquatableList<double>? Normal,
    EquatableList<double> Boundaries,
    EquatableList<LayerMesh> Layers,
    EquatableList<ulong> Openings,
    EquatableList<ulong> TakenAsApplied,
    GeometryRefusal? Refusal,
    long? RefusedLayer);
