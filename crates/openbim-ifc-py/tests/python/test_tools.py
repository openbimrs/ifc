"""The tools that take a whole model (#801). The answers are pinned in
openbim-ifc-binding-core; this checks how they cross into Python."""

import os
import unittest

import openbim_ifc
from openbim_ifc import IfcError, IfcModel, ToolReport

FIXTURES = os.path.join(
    os.path.dirname(__file__), "..", "..", "..", "..", "test", "fixtures", "synthetic-relations"
)


def house() -> IfcModel:
    return openbim_ifc.open(os.path.join(FIXTURES, "cascade_ifc4.ifc"))


class Tools(unittest.TestCase):
    def test_a_dry_run_reports_what_the_run_does(self) -> None:
        model = house()
        before = model.write()
        planned, files = model.run_tool("move", by=[5, 1.5, 0], dry_run=True)
        self.assertIsInstance(planned, ToolReport)
        self.assertEqual((planned.applied, files), (False, {}))
        self.assertEqual(model.write(), before)
        done, _ = model.run_tool("move", by=(5, 1.5, 0))
        self.assertTrue(done.applied)
        self.assertEqual(done.changes, planned.changes)
        self.assertNotEqual(model.write(), before)

    def test_files_and_other_models_cross(self) -> None:
        model = house()
        report, files = model.run_tool("split")
        self.assertEqual(tuple(files), report.files)
        part = IfcModel.parse(files[report.files[0]])
        self.assertGreater(len(part), 0)
        joined, _ = part.run_tool("merge", other=model)
        self.assertEqual(joined.tool, "merge")
        found, _ = model.run_tool("doctor", other=house())
        self.assertEqual(found.notes, ())

    def test_a_table_goes_in_and_costs_come_out(self) -> None:
        model = house()
        table = "Index,Name,Unit,Quantity,Value\n1,Transport,h,2.5,80\n"
        made, _ = model.run_tool("import-costs", data=table, name="Estimate")
        item = made.changes[0].entities[0]
        cost, _ = model.run_tool("cost", item=item)
        self.assertEqual(cost.values[-1].amount, 200.0)
        _, files = model.run_tool("export-cobie", format="csv")
        self.assertEqual(len(files), 15)

    def test_the_documented_calls(self) -> None:
        model = house()
        structure = house()
        costs = b"Index,Name,Unit,Quantity,Value\n1,Transport,h,2.5,80\n"
        print = lambda *_: None  # noqa: A001, E731
        # docs:snippet py-tools
        report, files = model.run_tool("export-cobie", format="xlsx")
        for note in report.notes:  # what the handover still lacks
            print(note.code, note.entities, note.message)
        workbook = files["cobie.xlsx"]

        model.run_tool("import-costs", data=costs, name="Estimate")
        model.run_tool("merge", other=structure)
        report, _ = model.run_tool("migrate", to="ifc4x3")
        # docs:end
        self.assertEqual(workbook[:2], b"PK")
        self.assertTrue(report.applied)
        self.assertEqual(model.schema, "IFC4X3_ADD2")

    def test_refusals_have_their_code(self) -> None:
        model = house()
        for name, arguments, code in (
            ("fly", {}, "invalid-value"),
            ("move", {"speed": 1}, "invalid-value"),
            ("extract", {"include": "!!"}, "invalid-selector"),
            ("cost", {"item": 999999}, "missing-entity"),
        ):
            with self.subTest(name=name), self.assertRaises(IfcError) as refused:
                model.run_tool(name, **arguments)
            self.assertEqual(refused.exception.code, code)


if __name__ == "__main__":
    unittest.main()
