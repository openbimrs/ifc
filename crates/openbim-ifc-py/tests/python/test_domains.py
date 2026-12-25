"""The domain views from Python (#123): property sets and units, the spatial
tree, classification, materials, systems, cost and georeferencing, as frozen
dataclasses. Run by scripts/check-python.sh."""

import contextlib
import dataclasses
import io
import os
import unittest

import openbim_ifc
from openbim_ifc import (
    Bool,
    IfcError,
    IfcModel,
    MaterialAssignment,
    ObjectPropertySets,
    PropertySet,
    Real,
    Text,
    Typed,
    Unknown,
)

FIXTURES = os.path.join(os.path.dirname(__file__), "..", "..", "..", "..", "test", "fixtures")

# A wall classified directly, with a type that holds a property set and a
# layer set: no shipped fixture states classification or layered materials.
CLASSIFIED = b"""ISO-10303-21;
HEADER;FILE_DESCRIPTION((''),'2;1');FILE_NAME('','',(''),(''),'','','');FILE_SCHEMA(('IFC4'));ENDSEC;
DATA;
#2=IFCWALLTYPE('1YvctVUKr0kugbFTf53O9L',$,'WT',$,$,(#30),$,$,$,.SOLIDWALL.);
#3=IFCWALL('2YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,$,$,$,.STANDARD.);
#4=IFCRELDEFINESBYTYPE('3YvctVUKr0kugbFTf53O9L',$,$,$,(#3),#2);
#10=IFCCLASSIFICATION('CSI',$,$,'Uniclass 2015',$,$,$);
#12=IFCCLASSIFICATIONREFERENCE($,'Ss_25_10','Wall systems',#10,$,$);
#13=IFCRELASSOCIATESCLASSIFICATION('0ZvctVUKr0kugbFTf53O9L',$,$,$,(#3),#12);
#20=IFCMATERIAL('Concrete',$,$);
#22=IFCMATERIALLAYER(#20,0.2,.U.,'Core',$,$,$);
#24=IFCMATERIALLAYERSET((#22),'WT-200',$);
#26=IFCRELASSOCIATESMATERIAL('2ZvctVUKr0kugbFTf53O9L',$,$,$,(#2),#24);
#30=IFCPROPERTYSET('3ZvctVUKr0kugbFTf53O9L',$,'Pset_WallCommon',$,(#31));
#31=IFCPROPERTYSINGLEVALUE('IsExternal',$,IFCBOOLEAN(.T.),$);
ENDSEC;
END-ISO-10303-21;
"""


def fixture(name):
    return IfcModel.open(os.path.join(FIXTURES, name))


class Domains(unittest.TestCase):
    def assertCode(self, code, call, *args):
        with self.assertRaises(IfcError) as caught:
            call(*args)
        self.assertEqual(caught.exception.code, code, str(caught.exception))

    def test_property_sets_resolve_type_inheritance_with_typed_values(self):
        model = fixture("synthetic-properties/synthetic_properties.ifc")
        sets = model.property_sets(30)
        self.assertTrue(all(isinstance(s, PropertySet) for s in sets))
        self.assertEqual(
            [(s.name, s.source, s.source_id) for s in sets],
            [
                ("Pset_WallCommon", "occurrence", None),
                ("Qto_WallBaseQuantities", "occurrence", None),
                ("Pset_WallCommon", "type", 29),
            ],
        )
        self.assertEqual(sets[0].properties[0].value, Typed("IFCBOOLEAN", Bool(False)))
        width = sets[1].properties[0]
        self.assertEqual((width.type_name, width.unit), ("IFCQUANTITYLENGTH", 7))
        self.assertEqual(width.value, Typed("IFCLENGTHMEASURE", Real(200.0)))
        unit = model.resolve_unit("IFCLENGTHMEASURE", width.unit)
        self.assertFalse(unit.from_project)
        self.assertAlmostEqual(unit.scale, 0.001)
        with self.assertRaises(dataclasses.FrozenInstanceError):
            sets[0].name = "changed"

    def test_property_sets_many_answer_as_one_object_each(self):
        model = fixture("synthetic-properties/synthetic_properties.ifc")
        # docs:snippet py-property-sets-many
        every = model.property_sets_many()  # every object definition, one pass
        walls = model.property_sets_many([30, 31])  # or the ids given, in order
        external = {
            answer.object: [p.value for s in answer.sets for p in s.properties if p.name == "IsExternal"]
            for answer in walls
        }
        # docs:end
        self.assertTrue(all(isinstance(a, ObjectPropertySets) for a in every))
        self.assertEqual([a.object for a in every], model.ids_of_type_including_subtypes("IfcObjectDefinition"))
        self.assertEqual(sorted(external), [30, 31])
        ids = model.ids() + [9999]
        for answer, id in zip(model.property_sets_many(reversed(ids)), reversed(ids)):
            self.assertEqual(answer.object, id)
            try:
                expected = model.property_sets(id)
            except IfcError as error:
                self.assertEqual(answer.sets, ())
                self.assertEqual((answer.refusal.code, answer.refusal.message), (error.code, str(error)))
            else:
                self.assertIsNone(answer.refusal)
                self.assertEqual(list(answer.sets), expected)
        self.assertEqual(model.property_sets_many([]), [])
        ifc4x1 = IfcModel.parse(
            open(os.path.join(FIXTURES, "synthetic-properties/synthetic_properties.ifc"), "rb")
            .read()
            .replace(b"FILE_SCHEMA(('IFC4'))", b"FILE_SCHEMA(('IFC4X1'))")
        )
        self.assertCode("unsupported-schema", ifc4x1.property_sets_many)

    def test_approvals_constraints_and_controls(self):
        model = fixture("synthetic-governance/governance_ifc4.ifc")
        concept, facade = model.approvals()
        self.assertEqual((concept.status, concept.objects), ("Approved", (10, 11)))
        self.assertEqual(concept.time_of_approval, Text("2027-02-01T09:00:00"))
        self.assertIsNone(facade.level)
        width, _, quality = model.constraints()
        self.assertEqual(width.data_value, Typed("IFCPOSITIVELENGTHMEASURE", Real(0.4)))
        self.assertEqual((quality.benchmark_values, quality.benchmark), ((31, 30), None))
        permit, order = model.controls()
        self.assertEqual((permit.identification, order.objects), ("P-7", (11, 10)))

    def test_resources_and_inventories(self):
        model = fixture("synthetic-resources/resources_ifc4.ifc")
        crew, mason, mixer = model.resources()
        self.assertEqual((crew.children, crew.objects), ((22, 21), (10,)))
        self.assertEqual((mason.parent, mason.usage.schedule_work), (20, "PT64H"))
        self.assertIsNone(mixer.usage)
        (furniture,) = model.inventories()
        self.assertEqual(furniture.last_update_date, Text("2027-02-01"))
        self.assertEqual(furniture.items, (11,))

    def test_structural_analysis(self):
        found = fixture("synthetic-structural/structural_ifc4.ifc").structural_analysis()
        self.assertEqual(found.models[0].items, (20, 21, 22, 23))
        self.assertIsNone(found.models[0].orientation_of_2d_plane)
        pin, spring = (c.applied_condition for c in found.connections)
        self.assertEqual((pin.translational_z, pin.rotational_y), (Bool(True), None))
        self.assertEqual(spring.translational_z, Real(5000000.0))
        snow, crane, reaction = found.activities
        self.assertEqual((snow.target, reaction.is_reaction), (20, True))
        loads = {load.id: load for load in found.loads}
        self.assertEqual(
            [(c.name, c.value) for c in loads[snow.load].components], [("LinearForceZ", -1500.0)]
        )
        self.assertEqual([at.coordinates for at in loads[crane.load].locations], [(1.0,), (3.5,)])

    def test_styles_and_layers(self):
        styles = fixture("synthetic-styles/styles_ifc4.ifc").styles()
        self.assertEqual(styles.styled_items[0].styles, (22, 30))
        glass = styles.surface_styles[0]
        self.assertEqual((glass.colour.rgb, glass.transparency), ((0.5, 0.75, 1.0), 0.6))
        self.assertEqual(glass.rendering.diffuse.factor, 0.8)
        self.assertIsNone(glass.rendering.reflection)
        self.assertEqual(styles.curve_styles[0].colour.name, "red")
        self.assertEqual(styles.fill_styles[0].colour.rgb, ())
        self.assertEqual(styles.text_styles[0].font_family, ("Arial", "sans-serif"))
        self.assertEqual([layer.is_on for layer in styles.layers], [None, True])

    def test_alignments(self):
        railway, track = fixture("synthetic-alignments/alignments_ifc4x3.ifc").alignments()
        line, curve, _ = railway.horizontal
        self.assertEqual((line.predefined_type, curve.start_point), ("LINE", (0.0, 100.0)))
        self.assertAlmostEqual(line.start_direction, 1.5707963267948966)
        self.assertAlmostEqual(railway.rail_head_distance, 1.5)
        self.assertIsNone(railway.stations[0].incoming_station)
        self.assertEqual((track.parent, track.horizontal_layout, track.horizontal), (20, 30, ()))

    def test_schedules_working_days_and_the_critical_path(self):
        printed = []
        print = printed.append  # noqa: A001
        path = os.path.join(FIXTURES, "synthetic-schedule", "schedule_ifc4.ifc")
        # docs:snippet py-schedule
        model = openbim_ifc.open(path)
        schedule = model.schedule()
        names = {task.id: task.name for task in schedule.tasks}
        plan = model.critical_path("2027-01-04", schedule.controls[0].id)
        for task in plan.tasks:
            mark = "critical" if task.is_critical else f"{task.total_float} days of float"
            print(f"{names[task.task]}: {task.early_start} to {task.early_finish}, {mark}")
        calendar = schedule.calendars[0].id
        print(model.offset_working_days(calendar, "2027-01-05", 1))
        # docs:end
        self.assertIn("Excavate: 2027-01-04 to 2027-01-11, critical", printed)
        self.assertIn("Order windows: 2027-01-04 to 2027-01-07, 9 days of float", printed)
        self.assertEqual(printed[-1], "2027-01-07")
        self.assertEqual(plan.finish, "2027-01-20")
        excavate = next(task for task in schedule.tasks if task.id == 20)
        self.assertEqual(excavate.times[0].schedule_duration, Text("P5D"))
        self.assertIsNone(excavate.times[0].early_start)
        days = model.working_days(calendar, "2027-01-04", "2027-01-08")
        self.assertEqual([day.date[-2:] for day in days], ["04", "05", "07", "08"])
        self.assertEqual(days[0].periods, (28800.0, 43200.0, 46800.0, 61200.0))
        with self.assertRaises(IfcError) as raised:
            model.critical_path("soon")
        self.assertEqual(raised.exception.code, "invalid-value")

    def test_spatial_tree_systems_cost_and_georeferencing(self):
        tree = fixture("synthetic-properties/synthetic_properties.ifc").spatial_tree()
        self.assertEqual(
            [(n.id, n.kind) for n in tree.nodes],
            [(22, "project"), (23, "site"), (24, "building"), (25, "storey")],
        )
        self.assertEqual(tree.nodes[3].elements, (30, 31))

        systems = fixture("synthetic-systems/synthetic_systems.ifc").systems()
        heating = next(s for s in systems.systems if s.id == 14)
        self.assertEqual(heating.predefined_type, "HEATING")
        self.assertEqual(systems.anomalies[0].kind, "not-a-system")

        cost = fixture("synthetic-cost-schedule/synthetic_cost_schedule.ifc").cost()
        self.assertEqual(cost.schedules[0].items, (38, 42, 44))
        setup = next(i for i in cost.items if i.id == 44).values[0]
        self.assertEqual(setup.operator, "ADD")
        self.assertEqual(
            setup.components[0].applied_value, Typed("IFCMONETARYMEASURE", Real(320.0))
        )

        (conversion,) = fixture(
            "synthetic-surfaces/synthetic_conic_offset_bounded.ifc"
        ).georeferencing()
        self.assertEqual(conversion.target_crs.name, "EPSG:25832")
        self.assertEqual(conversion.translation, (1.0, 2.0, 0.01))

    def test_documented_example(self):
        data = CLASSIFIED
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            self._documented(data)
        self.assertEqual(
            printed.getvalue(),
            "Pset_WallCommon IsExternal Typed(type='IFCBOOLEAN', value=Bool(value=True))\n",
        )

    def _documented(self, data):
        # docs:snippet py-domain-views
        from openbim_ifc import IfcModel

        model = IfcModel.parse(data)
        (wall,) = model.ids_of_type("IfcWall")

        # Property sets: the wall's own first, then its type's; values typed.
        for pset in model.property_sets(wall):
            for prop in pset.properties:
                print(pset.name, prop.name, prop.value)

        classes = model.classifications(wall)  # (Classification(identification=...), ...)
        material = model.material(wall)  # MaterialAssignment(kind="layer-set", layers=(...))
        tree = model.spatial_tree()  # SpatialTree(nodes=(SpatialNode(kind=...), ...))
        # docs:end
        self.assertEqual(classes[0].identification, "Ss_25_10")
        self.assertEqual(classes[0].system.name, "Uniclass 2015")
        self.assertIsInstance(material, MaterialAssignment)
        self.assertEqual((material.kind, material.source), ("layer-set", "type"))
        self.assertEqual(material.layers[0].is_ventilated, Unknown())
        self.assertEqual(tree.nodes, ())
        inherited = model.property_sets(wall)[0]
        self.assertEqual((inherited.source, inherited.source_id), ("type", 2))

    def test_domain_refusals_carry_the_shared_codes(self):
        model = IfcModel.parse(CLASSIFIED)
        self.assertCode("missing-entity", model.property_sets, 999)
        # IFC2X3 is read through ePSet_MapConversion (#451): none here.
        ifc2x3 = IfcModel.parse(CLASSIFIED.replace(b"'IFC4'", b"'IFC2X3'"))
        self.assertEqual(ifc2x3.georeferencing(), [])
        ifc4x1 = IfcModel.parse(CLASSIFIED.replace(b"'IFC4'", b"'IFC4X1'"))
        self.assertCode("unsupported-schema", ifc4x1.georeferencing)
        self.assertCode("unsupported-schema", ifc4x1.property_sets, 3)


if __name__ == "__main__":
    unittest.main()
