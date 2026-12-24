"""Shape representations (#481) from Python: assemble, assign, copy,
unassign and remove over the IFC2X3, IFC4 and IFC4X3 cascade fixtures. The
operations are pinned in openbim-ifc; this checks how they cross."""

import os
import unittest

import openbim_ifc
from openbim_ifc import AuthorOp, Bool, Enum, IfcError, IfcModel, List, Null, Real, Ref, RemovalReport, Text, handle

FIXTURES = os.path.join(
    os.path.dirname(__file__), "..", "..", "..", "..", "test", "fixtures", "synthetic-relations"
)
RELEASES = ("cascade_ifc2x3.ifc", "cascade_ifc4.ifc", "cascade_ifc4x3.ifc")


def fixture(name: str) -> IfcModel:
    return openbim_ifc.open(os.path.join(FIXTURES, name))


def reals(*values):
    return List(tuple(Real(value) for value in values))


def extrusion():
    """Ops 0..=3; op 3 is a 1.2 x 0.1 x 1.0 extrusion."""
    h = handle
    return [
        AuthorOp.create("IfcCartesianPoint", {"Coordinates": reals(0.6, 0.05)}),
        AuthorOp.create("IfcAxis2Placement2D", {"Location": Ref(h(0))}),
        AuthorOp.create(
            "IfcRectangleProfileDef",
            {"ProfileType": Enum("AREA"), "Position": Ref(h(1)), "XDim": Real(1.2), "YDim": Real(0.1)},
        ),
        AuthorOp.create(
            "IfcExtrudedAreaSolid",
            {"SweptArea": Ref(h(2)), "Position": Ref(9), "ExtrudedDirection": Ref(31), "Depth": Real(1.0)},
        ),
    ]


class Representation(unittest.TestCase):
    def test_assemble_and_assign_infers_the_type(self) -> None:
        for name in RELEASES:
            with self.subTest(name):
                model = fixture(name)
                result = model.author(
                    extrusion()
                    + [
                        AuthorOp.shape_representation(11, [handle(3)]),
                        AuthorOp.assign_representation(handle(4), 130),
                    ]
                )
                representation, shape = result.ids[4], result.ids[5]
                self.assertEqual(model.attribute_by_name(representation, "RepresentationType"), Text("SweptSolid"))
                self.assertEqual(model.attribute_by_name(representation, "RepresentationIdentifier"), Text("Body"))
                self.assertEqual(model.attribute_by_name(130, "Representation"), Ref(shape))
                self.assertEqual(model.dangling_references(), [])

    def test_copy_unassign_and_remove_in_one_batch(self) -> None:
        model = fixture("cascade_ifc4.ifc")
        result = model.author(
            [
                AuthorOp.copy_representation(25),
                AuthorOp.unassign_representation(25, 20),
                AuthorOp.remove_representation(25),
                AuthorOp.assign_representation(handle(0), 20),
            ]
        )
        copy = result.ids[0]
        self.assertIn(25, result.removed)
        shape = model.attribute_by_name(20, "Representation")
        self.assertEqual(model.attribute_by_name(shape.id, "Representations"), List((Ref(copy),)))

    def test_refusals_have_their_codes(self) -> None:
        model = fixture("cascade_ifc4.ifc")
        cases = (
            (extrusion() + [AuthorOp.shape_representation(11, [handle(3)], representation_type="Brep")], "invalid-value"),
            ([AuthorOp.assign_representation(25, 130)], "invalid-model"),
            ([AuthorOp.unassign_representation(45, 20)], "invalid-model"),
        )
        for ops, code in cases:
            with self.assertRaises(IfcError) as raised:
                model.author(ops)
            self.assertEqual(raised.exception.code, code)

    def test_reassign_class_and_remove_relationship(self) -> None:
        model = fixture("cascade_ifc4.ifc")
        op = AuthorOp.reassign_class(
            20,
            "IfcBuildingElementProxy",
            attributes={"PredefinedType": Enum("NOTDEFINED")},
        )
        with self.assertRaises(IfcError) as raised:
            model.author([op])  # its IfcWallType types no proxy
        self.assertEqual(raised.exception.code, "invalid-model")
        op = AuthorOp.reassign_class(
            20,
            "IfcBuildingElementProxy",
            attributes={"PredefinedType": Enum("NOTDEFINED")},
            remove_relationships=True,
        )
        fills = model.ids_of_type("IfcRelFillsElement")[0]
        result = model.author([op, AuthorOp.remove_relationship(fills)])
        self.assertEqual(result.ids[0], 20)
        self.assertEqual(model.type_of(20), "IFCBUILDINGELEMENTPROXY")
        self.assertIn(fills, result.removed)

    def test_nest_members_survey_point_placing_and_removing_many(self) -> None:
        model = fixture("cascade_ifc4.ifc")
        # A quarter turn about Z at (10, 20, 3); the file is in metres.
        matrix = (0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 10, 20, 3, 1)
        context = model.ids_of_type("IfcGeometricRepresentationContext")[0]

        def task(name: str) -> AuthorOp:
            return AuthorOp.create("IfcTask", {"Name": Text(name), "IsMilestone": Bool(False)})

        result = model.author([
            task("Whole"),
            task("A"),
            task("B"),
            AuthorOp.nest(openbim_ifc.handle(0), [openbim_ifc.handle(1)]),
            AuthorOp.nest(
                openbim_ifc.handle(0), [openbim_ifc.handle(2)], into=openbim_ifc.handle(3)
            ),
            AuthorOp.reorder_nesting(
                openbim_ifc.handle(3), [openbim_ifc.handle(2), openbim_ifc.handle(1)]
            ),
            AuthorOp.survey_point(context, (1.0, 2.0, 3.0), attributes={"Name": Text("P1")}),
            AuthorOp.place_product(40, matrix),
        ])
        first, second = result.ids[1], result.ids[2]
        nests = model.attribute_by_name(result.ids[3], "RelatedObjects")
        self.assertEqual(nests, List((Ref(second), Ref(first))))
        self.assertEqual(model.type_of(result.ids[6]), "IFCANNOTATION")
        (placed,) = model.product_placements([40])
        for found, expected in zip(placed.transform, matrix):
            self.assertAlmostEqual(found, expected)
        for wrong in (matrix[:12], (2,) + matrix[1:]):
            with self.assertRaises(IfcError) as raised:
                model.author([AuthorOp.place_product(40, wrong)])
            self.assertEqual(raised.exception.code, "invalid-value")

        units = model.ids_of_type("IfcUnitAssignment")[0]
        angle = AuthorOp.create(
            "IfcSIUnit", {"UnitType": Enum("TIMEUNIT"), "Name": Enum("SECOND")}
        )
        added = model.author([angle, AuthorOp.add_members(units, [openbim_ifc.handle(0)])])
        self.assertEqual(added.ids[1], units)

        with self.assertRaises(IfcError) as raised:
            model.author([AuthorOp.remove_products([20, 40])])
        self.assertEqual(raised.exception.code, "still-referenced")
        gone = model.author([AuthorOp.remove_products([20, 40], rebase_placements=True)])
        self.assertLessEqual({20, 40}, set(gone.removed))

    def test_remove_representation_reports(self) -> None:
        for name in RELEASES:
            with self.subTest(name):
                model = fixture(name)
                # The door type's map is still mapped by the door.
                with self.assertRaises(IfcError) as raised:
                    model.remove_representation(114)
                self.assertEqual(raised.exception.code, "still-referenced")
                before = len(model)
                dry = model.remove_representation(105, dry_run=True)
                self.assertIsInstance(dry, RemovalReport)
                self.assertFalse(dry.applied)
                self.assertEqual([e.id for e in dry.removed], [104, 105, 106, 107, 108])
                done = model.remove_representation(105)
                self.assertTrue(done.applied)
                self.assertEqual(len(model), before - 5)
                self.assertEqual(model.attribute_by_name(100, "Representation"), Null())


if __name__ == "__main__":
    unittest.main()
