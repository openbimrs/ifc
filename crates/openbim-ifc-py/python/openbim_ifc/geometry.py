"""Geometry per product (#328, #367, ADR 0021). All frozen dataclasses.

:meth:`IfcModel.product_placements` gives each product's world placement
and the Body representation a viewer draws;
:meth:`IfcModel.product_geometry` its Body as Axiolid's exact geometry
graph, serialised in Axiolid's wire format 1.0 to 1.5 (JSON ``str`` or CBOR
``bytes``) for a host's own kernel; :meth:`IfcModel.product_meshes`
gives its triangles, from a wheel built with the ``mesh`` feature. A
product that cannot be placed or meshed carries a :class:`GeometryRefusal`
instead of failing the call.

A ``transform`` is a 4x4 column-major matrix in metres, as a tuple of 16
floats: three basis columns, then the origin. A mesh's ``positions`` are
relative to it, so the world position of a vertex is ``transform`` applied
to it; ``numpy.frombuffer(mesh.positions, numpy.float32)`` reads them
without a copy. Each mesh carries its :class:`SurfaceColour` (#449): its
representation item's ``IfcStyledItem``, else its styled presentation
layer, else its material's ``IfcMaterialDefinitionRepresentation``; and its
``closure`` (#458): ``"solid"``, ``"surface"`` or ``"unknown"``.

:meth:`IfcModel.product_curves` gives the curves of a curve representation
(``Axis``, ``FootPrint``, an annotation's) as :class:`ProductCurves` (#458):
one ``array('f')`` of positions relative to ``transform``, every polyline's
vertices in turn, and a :class:`ProductPolyline` per curve naming its slice
and its certified chord bound.
"""

from __future__ import annotations

from array import array
from dataclasses import dataclass
from typing import Any, Dict, Optional, Tuple, Union

Matrix4 = Tuple[float, ...]


@dataclass(frozen=True)
class GeometryRefusal:
    """Why one product has no placement, representation, graph or mesh.

    ``code`` is ``unsupported``, ``invalid-model``, ``missing-reference``
    or ``budget-exceeded``; ``entity`` the entity at fault, if named.
    """

    code: str
    entity: Optional[int]
    message: str


@dataclass(frozen=True)
class SelectedRepresentation:
    """The ``IfcShapeRepresentation`` selected as a product's Body, and its
    context (``ContextOfItems``)."""

    id: int
    identifier: Optional[str]
    representation_type: Optional[str]
    context: Optional[int]
    context_type: Optional[str]
    context_identifier: Optional[str]
    target_view: Optional[str]


@dataclass(frozen=True)
class ProductPlacement:
    """One product's world placement and selected Body.

    ``representation`` is ``None`` for a product with no solid
    representation (an axis only), which is not a refusal.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    transform: Optional[Matrix4]
    representation: Optional[SelectedRepresentation]
    refusal: Optional[GeometryRefusal]


#: The envelope's ``format`` entry.
GEOMETRY_FORMAT = "axiolid-geometry-graph"
#: The newest wire format version this build writes. An envelope's
#: ``version`` is the lowest its content needs: ``"1.0"``; ``"1.1"`` when
#: a station carries a seam-snapping window (#423), ``"1.2"`` when a run's
#: sections do (#429), ``"1.3"`` when an offset run continues to a basis
#: end the kernel measures (#433), ``"1.4"`` when a polygonal bounded
#: half-space clips (#515), ``"1.5"`` when a graph holds a ruled
#: surface (axiolid/kernel#402).
GEOMETRY_FORMAT_VERSION = "1.5"


@dataclass(frozen=True)
class ProductGeometry:
    """One product's Body as Axiolid's neutral geometry graph.

    ``payload`` is the wire envelope, a ``str`` for ``encoding`` ``"json"``
    (``json.loads`` reads it) and ``bytes`` for ``"cbor"``. The graph is in
    world coordinates, metres; ``transform`` is the product's placement,
    already applied, never to be applied again. No payload and no refusal:
    a product with no Body representation.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    transform: Optional[Matrix4]
    encoding: str
    payload_size: int
    refusal: Optional[GeometryRefusal]
    payload: Optional[Union[str, bytes]]


@dataclass(frozen=True)
class SurfaceColour:
    """The surface colour a mesh is painted with (#449).

    ``red``, ``green`` and ``blue`` are in ``[0, 1]``; ``transparency`` too,
    0 opaque, and ``None`` when the file states none (which the standard
    reads as opaque). ``source`` is ``item``, ``layer``, ``material`` or
    ``materialSet``, in that precedence; ``source_entity`` the
    ``IfcStyledItem``, the layer assignment, the ``IfcMaterial`` or, for
    ``materialSet``, the layer, profile, constituent set or material list
    (or a usage of one) whose materials all state the colour (#603);
    ``surface_style`` the ``IfcSurfaceStyle``; ``source_materials`` the
    materials of that set that colour the item, every one or the
    constituents its shape aspects name (ascending id, distinct), else
    ``()``.
    """

    red: float
    green: float
    blue: float
    transparency: Optional[float]
    source: str
    source_entity: int
    surface_style: int
    source_materials: Tuple[int, ...]


@dataclass(frozen=True)
class ProductMesh:
    """One product's Body as triangles.

    ``positions`` holds ``x, y, z`` per vertex (``array('f')``, metres,
    relative to ``transform``), ``indices`` three vertex indices per
    triangle (``array('I')``). Empty arrays and no refusal: a product with
    no Body representation.

    ``colour`` is the colour the Body's items agree on (#449), ``None``
    when nothing colours the product or ``colour_refusal`` says why it is
    not resolved: code ``ambiguous`` (two styled items or two colours at
    one level, a layer or profile set of several materials, a constituent
    set no shape aspect resolves, or Body items of different colours) or a
    shared geometry code. A colour never refuses the mesh.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    transform: Optional[Matrix4]
    vertex_count: int
    triangle_count: int
    refusal: Optional[GeometryRefusal]
    positions: "array[float]"
    indices: "array[int]"
    colour: Optional[SurfaceColour] = None
    colour_refusal: Optional[GeometryRefusal] = None
    closure: str = "unknown"


@dataclass(frozen=True)
class ProductPolyline:
    """One curve of a :class:`ProductCurves`, as a slice of its positions:
    vertices ``first_vertex`` to ``first_vertex + vertex_count``, in the
    curve's direction. ``closed``: the last vertex repeats the first.
    ``chord_bound`` is the certified bound, in metres, on how far the exact
    curve lies from the polyline (``0.0`` for a polyline the file authored);
    ``chord_requested`` the budget, one millimetre. ``curve`` is the IFC
    curve, when the lowering names one."""

    curve: Optional[int]
    first_vertex: int
    vertex_count: int
    closed: bool
    chord_bound: float
    chord_requested: float


@dataclass(frozen=True)
class ProductCurves:
    """One product's curves as polylines (#458).

    ``positions`` holds ``x, y, z`` per vertex (``array('f')``, metres,
    relative to ``transform``), every polyline's vertices in turn; each of
    ``polylines`` names its slice. No polylines and no refusal: a product
    without the representation, or one with no curves. ``skipped`` lists
    the representation's text literals and annotation fill areas by entity
    id: not drawn, and not a refusal (#512).
    """

    id: int
    global_id: Optional[str]
    type_name: str
    transform: Optional[Matrix4]
    vertex_count: int
    polylines: Tuple[ProductPolyline, ...]
    refusal: Optional[GeometryRefusal]
    skipped: Tuple[int, ...]
    positions: "array[float]"


@dataclass(frozen=True)
class Measured:
    """One measure of a :class:`ProductMeasures`: ``value`` in square or cubic
    metres, measured on the ``exact`` boundary or a ``tessellated`` one
    (``source``), and the certified distance in metres within which the authored
    surface lies of it (``deviation``; ``None`` when none is certified)."""

    value: float
    source: str
    deviation: Optional[float]


@dataclass(frozen=True)
class ProductMeasures:
    """What one product's Body measures (#470), in metres.

    ``volume`` is ``None`` for a shape the file does not declare a solid;
    ``undeclared_volume`` says what that one encloses when its triangles happen
    to close. ``footprint_area`` is the area seen from above, along world Z.
    ``openings`` are those subtracted from a net Body. A product without a Body
    has no measures and no ``refusal``.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    volume: Optional[Measured]
    undeclared_volume: Optional[Measured]
    surface_area: Optional[Measured]
    footprint_area: Optional[Measured]
    bounds_min: Optional[Tuple[float, float, float]]
    bounds_max: Optional[Tuple[float, float, float]]
    openings: Tuple[int, ...]
    refusal: Optional[GeometryRefusal]


@dataclass(frozen=True)
class SectionPlane:
    """A cutting plane in world metres (#818): a point of it, its ``normal`` and
    the direction of the outlines' x axis, which points right seen against the
    normal. :meth:`horizontal` is a floor plan's."""

    origin: Tuple[float, float, float]
    normal: Tuple[float, float, float]
    x_axis: Tuple[float, float, float]

    @staticmethod
    def horizontal(elevation: float) -> "SectionPlane":
        """The horizontal plane at ``elevation``, seen from above, with the
        world's x and y axes."""
        return SectionPlane((0.0, 0.0, elevation), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0))


@dataclass(frozen=True)
class SectionRegion:
    """One connected piece of a cut: the representation ``item`` it was cut
    from, its ``outer`` ring counter-clockwise and its ``holes`` clockwise. A
    ring is ``(x, y)`` points in the plane, metres, the first not repeated."""

    item: int
    outer: Tuple[Tuple[float, float], ...]
    holes: Tuple[Tuple[Tuple[float, float], ...], ...]


@dataclass(frozen=True)
class ProductSection:
    """One product's Body cut by a plane (#513).

    ``regions`` is empty when the plane misses the Body or only touches it.
    ``openings`` are those subtracted from a net Body, ``undeclared`` the items
    cut although the file does not declare them solids, because their faces
    close.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    regions: Tuple[SectionRegion, ...]
    openings: Tuple[int, ...]
    undeclared: Tuple[int, ...]
    refusal: Optional[GeometryRefusal]


@dataclass(frozen=True)
class LayerMesh:
    """One material layer of a :class:`ProductLayers`, as a range of its arrays:
    vertices ``first_vertex`` to ``first_vertex + vertex_count`` and ``indices``
    ``first_index`` to ``first_index + index_count``. ``index`` is its place in
    ``IfcMaterialLayerSet.MaterialLayers``, ``material`` its ``IfcMaterial``
    (``None`` for an air gap), ``thickness`` in metres. A layer of no thickness,
    or one the Body does not reach, has an empty range."""

    index: int
    layer: int
    material: Optional[int]
    thickness: float
    first_vertex: int
    vertex_count: int
    first_index: int
    index_count: int
    closure: str


@dataclass(frozen=True)
class ProductLayers:
    """One layered product's Body, split by material layer (#700).

    ``positions`` holds ``x, y, z`` per vertex (``array('f')``, metres, relative
    to ``transform``) and ``indices`` three vertex indices per triangle
    (``array('I')``), every layer's in turn. ``boundaries`` are the signed
    distances along ``normal`` of the planes between the layers, one more than
    there are layers. ``openings`` were subtracted; ``taken_as_applied`` the Body
    already carries. No layers and no refusal: a product without a layer set
    usage, or without a Body.
    """

    id: int
    global_id: Optional[str]
    type_name: str
    transform: Optional[Matrix4]
    usage: Optional[int]
    layer_set: Optional[int]
    normal: Optional[Tuple[float, float, float]]
    boundaries: Tuple[float, ...]
    layers: Tuple[LayerMesh, ...]
    openings: Tuple[int, ...]
    taken_as_applied: Tuple[int, ...]
    refusal: Optional[GeometryRefusal]
    refused_layer: Optional[int]
    positions: "array[float]"
    indices: "array[int]"


def _refusal(data: Optional[Dict[str, Any]]) -> Optional[GeometryRefusal]:
    if data is None:
        return None
    return GeometryRefusal(data["code"], data["entity"], data["message"])


def _colour(data: Optional[Dict[str, Any]]) -> Optional[SurfaceColour]:
    if data is None:
        return None
    fields = {k: v for k, v in data.items() if k != "_record"}
    fields["source_materials"] = tuple(fields["source_materials"])
    return SurfaceColour(**fields)


def _matrix(data: Optional[Any]) -> Optional[Matrix4]:
    return None if data is None else tuple(data)


def _placement(data: Dict[str, Any]) -> ProductPlacement:
    body = data["representation"]
    return ProductPlacement(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        transform=_matrix(data["transform"]),
        representation=None
        if body is None
        else SelectedRepresentation(**{k: v for k, v in body.items() if k != "_record"}),
        refusal=_refusal(data["refusal"]),
    )


def _measured(data: Optional[Dict[str, Any]]) -> Optional[Measured]:
    if data is None:
        return None
    return Measured(data["value"], data["source"], data["deviation"])


def _corner(data: Optional[Any]) -> Optional[Tuple[float, float, float]]:
    return None if data is None else (data[0], data[1], data[2])


def _measures(data: Dict[str, Any]) -> ProductMeasures:
    return ProductMeasures(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        volume=_measured(data["volume"]),
        undeclared_volume=_measured(data["undeclared_volume"]),
        surface_area=_measured(data["surface_area"]),
        footprint_area=_measured(data["footprint_area"]),
        bounds_min=_corner(data["bounds_min"]),
        bounds_max=_corner(data["bounds_max"]),
        openings=tuple(data["openings"]),
        refusal=_refusal(data["refusal"]),
    )


def _ring(points: Any) -> Tuple[Tuple[float, float], ...]:
    return tuple((point[0], point[1]) for point in points)


def _section(data: Dict[str, Any]) -> ProductSection:
    return ProductSection(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        regions=tuple(
            SectionRegion(
                item=region["item"],
                outer=_ring(region["outer"]),
                holes=tuple(_ring(hole) for hole in region["holes"]),
            )
            for region in data["regions"]
        ),
        openings=tuple(data["openings"]),
        undeclared=tuple(data["undeclared"]),
        refusal=_refusal(data["refusal"]),
    )


def _graph(data: Dict[str, Any]) -> ProductGeometry:
    return ProductGeometry(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        transform=_matrix(data["transform"]),
        encoding=data["encoding"],
        payload_size=data["payload_size"],
        refusal=_refusal(data["refusal"]),
        payload=data["payload"],
    )


def _mesh(data: Dict[str, Any]) -> ProductMesh:
    positions = array("f")
    positions.frombytes(data["positions"])
    indices = array("I")
    indices.frombytes(data["indices"])
    return ProductMesh(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        transform=_matrix(data["transform"]),
        vertex_count=data["vertex_count"],
        triangle_count=data["triangle_count"],
        refusal=_refusal(data["refusal"]),
        positions=positions,
        indices=indices,
        colour=_colour(data["colour"]),
        colour_refusal=_refusal(data["colour_refusal"]),
        closure=data["closure"],
    )


def _layers(data: Dict[str, Any]) -> ProductLayers:
    positions = array("f")
    positions.frombytes(data["positions"])
    indices = array("I")
    indices.frombytes(data["indices"])
    return ProductLayers(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        transform=_matrix(data["transform"]),
        usage=data["usage"],
        layer_set=data["layer_set"],
        normal=_corner(data["normal"]),
        boundaries=tuple(data["boundaries"]),
        layers=tuple(
            LayerMesh(**{k: v for k, v in row.items() if k != "_record"})
            for row in data["layers"]
        ),
        openings=tuple(data["openings"]),
        taken_as_applied=tuple(data["taken_as_applied"]),
        refusal=_refusal(data["refusal"]),
        refused_layer=data["refused_layer"],
        positions=positions,
        indices=indices,
    )


def _curves(data: Dict[str, Any]) -> ProductCurves:
    positions = array("f")
    positions.frombytes(data["positions"])
    return ProductCurves(
        id=data["id"],
        global_id=data["global_id"],
        type_name=data["type_name"],
        transform=_matrix(data["transform"]),
        vertex_count=data["vertex_count"],
        polylines=tuple(
            ProductPolyline(**{k: v for k, v in row.items() if k != "_record"})
            for row in data["polylines"]
        ),
        refusal=_refusal(data["refusal"]),
        skipped=tuple(data["skipped"]),
        positions=positions,
    )


__all__ = [
    "GEOMETRY_FORMAT",
    "GEOMETRY_FORMAT_VERSION",
    "GeometryRefusal",
    "LayerMesh",
    "Measured",
    "ProductCurves",
    "ProductGeometry",
    "ProductLayers",
    "ProductMeasures",
    "ProductMesh",
    "ProductPlacement",
    "ProductPolyline",
    "ProductSection",
    "SectionPlane",
    "SectionRegion",
    "SelectedRepresentation",
    "SurfaceColour",
]
