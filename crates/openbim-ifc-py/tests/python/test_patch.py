"""Patches between copies of a model (#708): the change as bytes, applied to
another copy, and what does not fit."""

import os
import unittest

import openbim_ifc
from openbim_ifc import IfcError, IfcModel

FIXTURE = os.path.join(
    os.path.dirname(__file__),
    "..", "..", "..", "..", "test", "fixtures", "synthetic-relations", "cascade_ifc4.ifc",
)


class Patches(unittest.TestCase):
    def test_a_change_reaches_another_copy(self) -> None:
        path = FIXTURE
        # docs:snippet py-patch
        before = openbim_ifc.open(path)
        model = openbim_ifc.open(path)
        model.remove_product(20, rebase_placements=True)
        patch = model.patch_from(before)  # bytes: send these, not the file

        copy = openbim_ifc.open(path)  # the receiver's
        copy.apply_patch(patch)
        assert copy.write() == model.write()
        # docs:end
        self.assertLess(len(patch), len(model.write()))
        self.assertEqual(copy.write(), model.write())
        self.assertNotEqual(copy.write(), before.write(), "the base is left alone")

    def test_another_version_and_noise_are_refused_unchanged(self) -> None:
        before, model = openbim_ifc.open(FIXTURE), openbim_ifc.open(FIXTURE)
        model.remove_with_relationships(173)
        other = openbim_ifc.open(FIXTURE)
        other.remove_with_relationships(170)
        written = other.write()
        for patch, code in (
            (model.patch_from(before), "patch-mismatch"),
            (model.patch_from(before, touched_only=True), "patch-mismatch"),
            (b"noise", "parse"),
        ):
            with self.assertRaises(IfcError) as raised:
                other.apply_patch(patch)
            self.assertEqual(raised.exception.code, code)
        self.assertEqual(other.write(), written)
        self.assertEqual(IfcModel.parse(before.write()).write(), before.write())


if __name__ == "__main__":
    unittest.main()
