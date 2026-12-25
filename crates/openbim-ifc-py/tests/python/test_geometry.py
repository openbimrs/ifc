"""Geometry from Python (#328, #367): placements in every wheel, graphs and
meshes in a wheel built with the ``graph`` and ``mesh`` features, each
refusal typed per product. Run by scripts/check-python.sh, which builds that
wheel too (``--features mesh,graph``) and runs this file against it with
OPENBIM_IFC_MESH=1."""

import json
import os
import struct
import unittest
from array import array
from typing import Any, Tuple

import openbim_ifc
from openbim_ifc import (
    GEOMETRY_FORMAT,
    GEOMETRY_FORMAT_VERSION,
    IfcError,
    IfcModel,
    LayerMesh,
    Measured,
    ProductCurves,
    ProductGeometry,
    ProductLayers,
    ProductMeasures,
    ProductSection,
    SectionPlane,
    ProductMesh,
    ProductPlacement,
    ProductPolyline,
    SurfaceColour,
)

FIXTURE = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-bindings", "binding_geometry.ifc",
)
# Stations along offsets whose length is a quadrature (#423): RAIL_NEAR
# (#188) and RAIL_EDGE (#199) carry a seam window on a station, DECK (#264)
# and SURFACE (#296) on the sections of a run (#429); GUTTER (#337) is a
# tube along an offset run continued to its basis's ends (#433).
SEAM_WINDOWS = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-lowering", "station_offset_bases_ifc4x3.ifc",
)
# A gable wall clipped by four polygonal bounded half-spaces (#515).
GABLE = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-compile", "gable_wall_polygonal_clip_ifc4.ifc",
)
# Layered walls and slabs (#455); CavityWall (#36) is 5 m x 2.8 m, and
# OPENING voids it by 1 m x 2.1 m.
LAYERS = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-layers", "material_layers.ifc",
)
OPENING = """#1000=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O01',$,'Opening',$,$,#1001,#1004,$,.OPENING.);
#1001=IFCLOCALPLACEMENT(#34,#1002);
#1002=IFCAXIS2PLACEMENT3D(#1003,$,$);
#1003=IFCCARTESIANPOINT((1500.,0.,0.));
#1004=IFCPRODUCTDEFINITIONSHAPE($,$,(#1005));
#1005=IFCSHAPEREPRESENTATION(#7,'Body','SweptSolid',(#1006));
#1006=IFCEXTRUDEDAREASOLID(#1007,#1008,#1010,2100.);
#1007=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,1000.,500.);
#1008=IFCAXIS2PLACEMENT3D(#1009,$,$);
#1009=IFCCARTESIANPOINT((0.,0.,0.));
#1010=IFCDIRECTION((0.,0.,1.));
#1011=IFCRELVOIDSELEMENT('3YvctVUKr0kugbFTf53O02',$,$,$,#36,#1000);
"""
# One cube per colour source (#449).
COLOURS = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-colour", "material_colour.ifc",
)
MESH = os.environ.get("OPENBIM_IFC_MESH") == "1"
# The mesh wheel is built with `graph` too: one opt-in geometry wheel.
GRAPH = MESH


def model() -> IfcModel:
    with open(FIXTURE, "rb") as handle:
        return IfcModel.parse(handle.read())


def _volume(product: ProductLayers, layer: LayerMesh) -> float:
    total = 0.0
    p = product.positions
    span = product.indices[layer.first_index : layer.first_index + layer.index_count]
    for k in range(0, len(span), 3):
        a, b, c = (p[3 * i : 3 * i + 3] for i in span[k : k + 3])
        total += a[0] * (b[1] * c[2] - b[2] * c[1])
        total -= a[1] * (b[0] * c[2] - b[2] * c[0])
        total += a[2] * (b[0] * c[1] - b[1] * c[0])
    return total / 6.0


class PlacementTests(unittest.TestCase):
    def test_every_product_with_a_shape_is_placed_and_its_body_selected(self) -> None:
        printed = []
        print = printed.append  # noqa: A001 - keeps the snippet's output in the test
        path = FIXTURE
        # docs:snippet py-geometry-placements
        model = openbim_ifc.open(path)
        for product in model.product_placements():
            if product.refusal is not None:
                print((product.id, product.refusal.code, product.refusal.message))
                continue
            # A column-major 4x4 in metres: the origin is its last column.
            x, y, z = product.transform[12:15]
            body = product.representation  # None for an axis-only product
            print((product.type_name, (x, y, z), body and body.representation_type))
        # docs:end
        self.assertEqual(len(printed), 4)

        placements = model.product_placements()
        self.assertEqual([p.id for p in placements], [36, 46, 53, 65])
        wall, _, axis_only, _ = placements
        self.assertIsInstance(wall, ProductPlacement)
        self.assertEqual(wall.type_name, "IFCWALL")
        self.assertEqual(wall.global_id, "2nR5uK8Lw3eT6yH1aJ9sD0")
        expected = (0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 512002, 5403001, 3, 1)
        self.assertIsNotNone(wall.transform)
        for got, want in zip(wall.transform or (), expected):
            self.assertAlmostEqual(got, want, places=6)
        body = wall.representation
        assert body is not None
        self.assertEqual((body.id, body.identifier, body.representation_type), (30, "Body", "SweptSolid"))
        self.assertEqual((body.context, body.context_type, body.target_view), (7, "Model", "MODEL_VIEW"))
        self.assertIsNone(axis_only.representation)
        self.assertIsNone(axis_only.refusal)

    def test_a_selection_and_a_missing_id(self) -> None:
        text, missing = model().product_placements([65, 9999])
        assert text.representation is not None
        self.assertEqual(text.representation.id, 63)
        assert missing.refusal is not None
        self.assertEqual(missing.refusal.code, "missing-reference")


def decode_cbor(data: bytes) -> Any:
    """Decode one CBOR item (RFC 8949) of the kinds the geometry wire format
    writes: integers, text, arrays, maps, floats of every width, null and
    booleans. Test-only, so the CBOR payload can be compared with the JSON."""

    def item(at: int) -> Tuple[Any, int]:
        head = data[at]
        major, info = head >> 5, head & 0x1F
        at += 1
        if major == 7:
            simple = {20: False, 21: True, 22: None}
            if info in simple:
                return simple[info], at
            width, fmt = {25: (2, ">e"), 26: (4, ">f"), 27: (8, ">d")}[info]
            return struct.unpack_from(fmt, data, at)[0], at + width
        if info < 24:
            n = info
        else:
            width = {24: 1, 25: 2, 26: 4, 27: 8}[info]
            n = int.from_bytes(data[at : at + width], "big")
            at += width
        if major == 0:
            return n, at
        if major == 1:
            return -1 - n, at
        if major == 3:
            return data[at : at + n].decode("utf-8"), at + n
        if major == 4:
            out = []
            for _ in range(n):
                value, at = item(at)
                out.append(value)
            return out, at
        if major == 5:
            mapping = {}
            for _ in range(n):
                key, at = item(at)
                mapping[key], at = item(at)
            return mapping, at
        raise ValueError(f"CBOR major type {major} is not in the wire format")

    value, end = item(0)
    assert end == len(data), "one item, no trailing bytes"
    return value


class GraphTests(unittest.TestCase):
    @unittest.skipIf(GRAPH, "this wheel was built with the graph feature")
    def test_graphs_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_geometry()
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(GRAPH, "needs a wheel built with --features graph")
    def test_graphs_come_in_axiolids_wire_format(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = FIXTURE
        # docs:snippet py-geometry-graphs
        import json

        model = openbim_ifc.open(path)
        for product in model.product_geometry():
            if product.refusal is not None:
                print((product.id, product.refusal.code))  # (65, 'unsupported')
                continue
            if product.payload is None:
                continue  # no Body: an axis-only product
            # {"format": "axiolid-geometry-graph", "version": "1.0", "graph":
            # {"nodes": [...], "roots": [...]}}, exact, in world metres.
            envelope = json.loads(product.payload)
            print((product.type_name, envelope["version"], len(envelope["graph"]["nodes"])))
        # docs:end
        # The lowest version the content needs: no station carries a seam
        # window, so 1.0 (axiolid/kernel#297).
        self.assertEqual(printed[0], ("IFCWALL", "1.0", 3))
        self.assertEqual(printed[2], (65, "unsupported"))

        wall, _, axis_only, text = model.product_geometry()
        self.assertIsInstance(wall, ProductGeometry)
        self.assertEqual((wall.encoding, type(wall.payload)), ("json", str))
        assert isinstance(wall.payload, str)
        self.assertEqual(wall.payload_size, len(wall.payload.encode("utf-8")))
        envelope = json.loads(wall.payload)
        self.assertEqual(envelope["format"], GEOMETRY_FORMAT)
        self.assertEqual(envelope["version"], "1.0")
        self.assertEqual((GEOMETRY_FORMAT, GEOMETRY_FORMAT_VERSION), ("axiolid-geometry-graph", "1.5"))
        nodes = envelope["graph"]["nodes"]
        self.assertEqual(envelope["graph"]["roots"], [len(nodes) - 1])
        self.assertEqual(list(nodes[-1]), ["Instance"])
        self.assertEqual(nodes[-1]["Instance"]["transform"][9:], [512002.0, 5403001.0, 3.0])
        self.assertEqual(wall.transform, model.product_placements([36])[0].transform)
        self.assertIsNone(axis_only.payload)
        self.assertIsNone(axis_only.refusal)
        assert text.refusal is not None
        self.assertEqual((text.refusal.code, text.refusal.entity), ("unsupported", 62))

    @unittest.skipUnless(GRAPH, "needs a wheel built with --features graph")
    def test_a_seam_window_is_labelled_wire_format_1_1(self) -> None:
        # The lowest version that holds a seam window (axiolid/kernel#297):
        # 1.1 on a station, 1.2 on a run's sections (#429), 1.3 on an offset
        # run continued to its basis's ends (#433).
        with open(SEAM_WINDOWS, "rb") as handle:
            m = IfcModel.parse(handle.read())
        products = m.product_geometry([188, 199, 264, 296, 337])
        self.assertEqual([p.id for p in products], [188, 199, 264, 296, 337])
        for product, version in zip(products, ["1.1", "1.1", "1.2", "1.2", "1.3"]):
            self.assertIsNone(product.refusal)
            assert isinstance(product.payload, str)
            envelope = json.loads(product.payload)
            self.assertEqual(envelope["version"], version)
            self.assertIn('"seam_window"', product.payload)
            self.assertEqual('"basis_end"' in product.payload, version == "1.3")

    @unittest.skipUnless(GRAPH, "needs a wheel built with --features graph")
    def test_a_polygonal_bounded_clip_is_labelled_wire_format_1_4(self) -> None:
        # A half-space bounded along its Position's Z (#515,
        # axiolid/kernel#321): a wall without a ruled surface keeps the lowest version it needs.
        with open(GABLE, "rb") as handle:
            m = IfcModel.parse(handle.read())
        (wall,) = m.product_geometry([9031])
        self.assertIsNone(wall.refusal)
        assert isinstance(wall.payload, str)
        self.assertEqual(json.loads(wall.payload)["version"], "1.4")
        self.assertIn('"BoundedHalfSpaceAlongZ"', wall.payload)
        self.assertEqual(GEOMETRY_FORMAT_VERSION, "1.5")

    @unittest.skipUnless(GRAPH, "needs a wheel built with --features graph")
    def test_the_cbor_payload_decodes_to_the_json_envelope(self) -> None:
        m = model()
        for as_json, as_cbor in zip(m.product_geometry([36, 46]), m.product_geometry([36, 46], "cbor")):
            self.assertEqual(as_cbor.encoding, "cbor")
            assert isinstance(as_cbor.payload, bytes) and isinstance(as_json.payload, str)
            self.assertEqual(as_cbor.payload_size, len(as_cbor.payload))
            self.assertLess(len(as_cbor.payload), as_json.payload_size)
            self.assertEqual(decode_cbor(as_cbor.payload), json.loads(as_json.payload))
        with self.assertRaises(ValueError):
            m.product_geometry(encoding="xml")


class MeshTests(unittest.TestCase):
    @unittest.skipIf(MESH, "this wheel was built with the mesh feature")
    def test_meshes_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_meshes()
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_meshes_come_as_arrays_relative_to_each_product(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = FIXTURE
        # docs:snippet py-geometry-meshes
        model = openbim_ifc.open(path)
        for mesh in model.product_meshes():
            if mesh.refusal is not None:
                print((mesh.id, mesh.refusal.code))  # (65, 'unsupported')
                continue
            # positions: array('f'), x y z per vertex in metres relative to
            # mesh.transform; indices: array('I'), three per triangle.
            print((mesh.type_name, len(mesh.positions) // 3, len(mesh.indices) // 3))
        # docs:end
        self.assertEqual(printed[3], (65, "unsupported"))
        self.assertEqual(printed[2], ("IFCBUILDINGELEMENTPROXY", 0, 0))

        (wall,) = model.product_meshes([36])
        self.assertIsInstance(wall, ProductMesh)
        self.assertIsInstance(wall.positions, array)
        self.assertEqual(wall.positions.typecode, "f")
        self.assertEqual(wall.indices.typecode, "I")
        self.assertEqual(len(wall.positions), wall.vertex_count * 3)
        self.assertEqual(len(wall.indices), wall.triangle_count * 3)
        self.assertGreaterEqual(wall.triangle_count, 12)
        extent = [max(wall.positions[axis::3]) for axis in range(3)]
        for got, want in zip(extent, (2.0, 0.1, 2.8)):
            self.assertAlmostEqual(got, want, places=4)
        # By context (#457): the fixture's Body, and none of a type it lacks.
        (same,) = model.product_meshes([36], contexts=["Plan", "Model"])
        self.assertEqual(same, wall)
        (none,) = model.product_meshes([36], contexts=["Plan"])
        self.assertEqual((len(none.indices), none.refusal), (0, None))
        with self.assertRaises(IfcError) as raised:
            model.product_meshes([36], contexts=["/"])
        self.assertEqual(raised.exception.code, "invalid-value")
        self.assertEqual(wall.transform, model.product_placements([36])[0].transform)
        # The binding fixture states no style and no material.
        self.assertIsNone(wall.colour)
        self.assertIsNone(wall.colour_refusal)

    @unittest.skipIf(MESH, "this wheel was built with the mesh feature")
    def test_measures_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_measures()
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_measures_are_metres_with_their_source(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = FIXTURE
        # docs:snippet py-geometry-measures
        model = openbim_ifc.open(path)
        for product in model.product_measures():
            if product.volume is None:
                continue  # no solid, or refused
            # source: "exact" from the boundary itself, or "tessellated" with
            # the certified deviation of its triangles in metres.
            print(f"#{product.id} {product.volume.value:.3f} m³ {product.volume.source}")
        # Less the openings that void it.
        (wall,) = model.product_measures([36], net=True)
        print(f"{wall.footprint_area.value:.3f} m² seen from above")
        # docs:end
        self.assertEqual(printed[0], "#36 2.240 m³ exact")
        self.assertEqual(printed[-1], "0.800 m² seen from above")
        self.assertIsInstance(wall, ProductMeasures)
        self.assertIsInstance(wall.volume, Measured)
        self.assertEqual((wall.openings, wall.refusal, wall.undeclared_volume), ((), None, None))
        assert wall.bounds_min is not None and wall.bounds_max is not None
        self.assertAlmostEqual(wall.bounds_max[2] - wall.bounds_min[2], 2.8, places=6)

    @unittest.skipIf(MESH, "this wheel was built with the mesh feature")
    def test_sections_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_sections(SectionPlane.horizontal(1.0))
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_a_plan_is_a_horizontal_cut(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = FIXTURE
        # docs:snippet py-geometry-sections
        model = openbim_ifc.open(path)
        # A floor plan: every Body, less its openings, cut 1 m above the floor.
        floor = 3.0
        for product in model.product_sections(SectionPlane.horizontal(floor + 1.0), net=True):
            for region in product.regions:
                # Rings of (x, y) in metres; `item` leads to the style or material.
                print(f"{product.type_name} #{region.item}: {len(region.outer)} corners")
        # A cross-section looks along any other normal.
        across = SectionPlane((512002.0, 5403001.0, 3.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))
        (wall,) = model.product_sections(across, [36])
        # docs:end
        self.assertTrue(printed[0].startswith("IFCWALL #"))
        self.assertTrue(printed[0].endswith(": 4 corners"))
        self.assertIsInstance(wall, ProductSection)
        self.assertEqual((wall.id, wall.refusal, wall.undeclared), (36, None, ()))
        with self.assertRaises(IfcError) as raised:
            model.product_sections(SectionPlane((0, 0, 0), (0, 0, 1), (0, 0, 1)))
        self.assertEqual(raised.exception.code, "invalid-value")

    @unittest.skipIf(MESH, "this wheel was built with the mesh feature")
    def test_layers_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_layer_meshes()
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_a_layered_wall_has_a_range_per_material_layer(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = LAYERS
        # docs:snippet py-geometry-layers
        model = openbim_ifc.open(path)
        for product in model.product_layer_meshes():
            if product.refusal is not None:
                continue  # refusal.code; refused_layer when one layer is why
            for layer in product.layers:
                # This layer's triangles, as indices into product.positions.
                end = layer.first_index + layer.index_count
                triangles = product.indices[layer.first_index : end]
                print((product.id, layer.material, layer.thickness, len(triangles) // 3))
        # docs:end
        wall = [row[1:3] for row in printed if row[0] == 36]
        self.assertEqual([m for m, _ in wall], [10, 12, None, 10])
        for (_, thickness), expected in zip(wall, (0.115, 0.1, 0.04, 0.115)):
            self.assertAlmostEqual(thickness, expected)

        with open(LAYERS, encoding="utf-8") as file:
            text = file.read().replace("ENDSEC;\nEND-ISO", OPENING + "ENDSEC;\nEND-ISO")
        voided = IfcModel.parse(text.encode())
        for net, area in ((False, 14.0), (True, 14.0 - 2.1)):
            (product,) = voided.product_layer_meshes([36], net=net)
            self.assertIsInstance(product, ProductLayers)
            self.assertEqual(product.openings, (1000,) if net else ())
            for layer in product.layers:
                self.assertIsInstance(layer, LayerMesh)
                self.assertAlmostEqual(_volume(product, layer), area * layer.thickness, places=4)
        with self.assertRaises(IfcError) as raised:
            voided.product_layer_meshes(reference_only_applied=True)
        self.assertEqual(raised.exception.code, "invalid-value")

    @unittest.skipIf(MESH, "this wheel was built with the mesh feature")
    def test_curves_are_opt_in(self) -> None:
        with self.assertRaises(IfcError) as raised:
            model().product_curves()
        self.assertEqual(raised.exception.code, "feature-disabled")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_axis_curves_come_as_polylines_relative_to_each_product(self) -> None:
        printed = []
        print = printed.append  # noqa: A001
        path = FIXTURE
        # docs:snippet py-geometry-curves
        model = openbim_ifc.open(path)
        for product in model.product_curves(representation="Axis"):
            for line in product.polylines:
                # positions: array('f'), x y z per vertex in metres relative
                # to product.transform; this curve is a slice of them.
                start = 3 * line.first_vertex
                xyz = product.positions[start : start + 3 * line.vertex_count]
                print((product.id, len(xyz) // 3, line.closed, line.chord_bound))
        # docs:end
        self.assertEqual(printed, [(36, 2, False, 0.0), (53, 2, False, 0.0)])

        wall, slab, proxy, text = model.product_curves(representation="Axis")
        self.assertIsInstance(wall, ProductCurves)
        self.assertIsInstance(wall.polylines[0], ProductPolyline)
        self.assertEqual(wall.positions.typecode, "f")
        self.assertEqual(len(wall.positions), wall.vertex_count * 3)
        for got, want in zip(wall.positions, (-2.0, 0.0, 0.0, 2.0, 0.0, 0.0)):
            self.assertAlmostEqual(got, want, places=5)
        self.assertEqual(wall.polylines[0].curve, 33)
        self.assertEqual(wall.polylines[0].chord_requested, 0.001)
        self.assertEqual(wall.transform, model.product_placements([36])[0].transform)
        self.assertEqual((slab.polylines, slab.refusal), ((), None))
        self.assertEqual((text.polylines, text.refusal), ((), None))
        self.assertEqual(wall.skipped, ())
        # Its Body is a text literal alone: skipped by id, not refused (#512).
        (body,) = model.product_curves([65], representation="Body")
        self.assertEqual((body.polylines, body.refusal, body.skipped), ((), None, (62,)))
        # Plan, the default, picks the same Axis.
        self.assertEqual(model.product_curves([36]), [wall])
        with self.assertRaises(IfcError) as raised:
            model.product_curves(representation="Centreline")
        self.assertEqual(raised.exception.code, "invalid-value")

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_meshes_report_their_closure_and_select_a_representation(self) -> None:
        m = model()
        closures = [mesh.closure for mesh in m.product_meshes()]
        self.assertEqual(closures, ["solid", "solid", "unknown", "unknown"])
        for mesh in m.product_meshes(representation="Axis"):
            self.assertEqual((len(mesh.indices), mesh.refusal), (0, None))

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_a_material_set_that_agrees_on_a_colour_names_its_materials(self) -> None:
        with open(COLOURS, "rb") as handle:
            text = handle.read().decode()
        twin = (
            "#900=IFCMATERIAL('Red twin',$,$);\n"
            "#901=IFCSTYLEDITEM($,(#27),$);\n"
            "#902=IFCSTYLEDREPRESENTATION(#6,'Style','Material',(#901));\n"
            "#903=IFCMATERIALDEFINITIONREPRESENTATION($,$,(#902),#900);\n"
        )
        text = text.replace(
            "#127=IFCMATERIALLAYER(#31,", "#127=IFCMATERIALLAYER(#900,"
        ).replace("ENDSEC;\nEND-ISO", twin + "ENDSEC;\nEND-ISO")
        material, multi = IfcModel.parse(text.encode()).product_meshes([58, 125])
        self.assertEqual(material.colour.source, "material")
        self.assertEqual(material.colour.source_materials, ())
        self.assertEqual(multi.colour.source, "materialSet")
        self.assertEqual(len(multi.colour.source_materials), 2)
        hash(multi.colour)
        self.assertIsNone(multi.colour_refusal)

    @unittest.skipUnless(MESH, "needs a wheel built with --features mesh")
    def test_meshes_carry_the_item_layer_or_material_colour(self) -> None:
        with open(COLOURS, "rb") as handle:
            coloured = IfcModel.parse(handle.read())
        # MATERIAL, ITEM_OVER_MATERIAL, LAYER_OVER_MATERIAL, MULTI_LAYER
        material, item, layer, multi = coloured.product_meshes([58, 89, 107, 125])
        self.assertIsInstance(material.colour, SurfaceColour)
        self.assertEqual(
            (material.colour.red, material.colour.green, material.colour.blue),
            (0.8, 0.1, 0.1),
        )
        self.assertEqual(material.colour.transparency, 0.25)
        self.assertEqual(material.colour.source, "material")
        self.assertEqual(material.colour.source_materials, ())
        self.assertIsNone(material.colour_refusal)
        self.assertEqual(item.colour.source, "item")
        self.assertEqual(item.colour.blue, 0.9)
        self.assertEqual(layer.colour.source, "layer")
        self.assertIsNone(multi.colour)
        self.assertEqual(multi.colour_refusal.code, "ambiguous")
        self.assertGreater(len(multi.indices), 0)


if __name__ == "__main__":
    unittest.main()
