// The tools that take a whole model through the WASM binding (#801). The
// answers are pinned in openbim-ifc-binding-core; this checks how they cross.
//
// Usage: IFC_WASM_PKG=<package-dir> node --test tools.mjs
//
// With IFC_WASM_MESH=1 the package must be a `--features tools` build (the
// npm package's mesh entry); without it `runTool` must throw
// `feature-disabled`, as the default entry does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const pkg = path.resolve(process.env.IFC_WASM_PKG ?? "pkg");
const { IfcModel } = createRequire(import.meta.url)(path.join(pkg, "openbim_ifc_wasm.js"));
const enabled = process.env.IFC_WASM_MESH === "1";

const here = path.dirname(fileURLToPath(import.meta.url));
const bytes = readFileSync(
  path.resolve(here, "../../../../test/fixtures/synthetic-relations/cascade_ifc4.ifc"),
);

const throwsCode = (call, code) =>
  assert.throws(call, (error) => {
    assert.equal(error.code, code, error.message);
    return true;
  });

test("a build without the tools says so", { skip: enabled }, () => {
  throwsCode(() => IfcModel.parse(bytes).runTool("split"), "feature-disabled");
});

test("a dry run reports what the run does", { skip: !enabled }, () => {
  const model = IfcModel.parse(bytes);
  const before = model.write();
  const by = [5, 1.5, 0];
  const planned = model.runTool("move", { by, dryRun: true });
  assert.equal(planned.report.applied, false);
  assert.deepEqual(planned.files, []);
  assert.deepEqual(model.write(), before);
  const done = model.runTool("move", { by });
  assert.equal(done.report.applied, true);
  assert.deepEqual(done.report.changes, planned.report.changes);
  assert.equal(typeof done.report.changes[0].entities[0], "bigint");
});

test("files, data and other models cross", { skip: !enabled }, () => {
  const model = IfcModel.parse(bytes);
  const split = model.runTool("split");
  assert.deepEqual(split.files.map((file) => file.name), split.report.files);
  const part = IfcModel.parse(split.files[0].data);
  assert.equal(part.runToolWith("merge", model).report.tool, "merge");

  const table = new TextEncoder().encode("Index,Name,Unit,Quantity,Value\n1,Transport,h,2.5,80\n");
  const made = model.runTool("import-costs", { name: "Estimate", decimalComma: false }, table);
  const item = made.report.changes[0].entities[0];
  assert.equal(model.runTool("cost", { item }).report.values.at(-1).amount, 200);
  assert.equal(model.runTool("export-cobie", { format: "csv" }).files.length, 15);
  const plan = `<Project xmlns="http://schemas.microsoft.com/project"><Title>P</Title>
<StartDate>2026-01-05T08:00:00</StartDate><Tasks><Task><UID>1</UID><Name>A</Name>
<OutlineLevel>1</OutlineLevel><Start>2026-01-05T08:00:00</Start><Finish>2026-01-06T17:00:00</Finish>
</Task></Tasks></Project>`;
  // The time of creation comes from the page's clock.
  const added = model.runTool("import-plan", undefined, new TextEncoder().encode(plan));
  assert.equal(added.report.applied, true);
});

test("tables cross as XLSX", { skip: !enabled }, () => {
  const model = IfcModel.parse(bytes);
  const table = model.exportTable("IfcWall", ["Name"], { format: "xlsx" });
  assert.equal(new TextDecoder().decode(table.slice(0, 2)), "PK");
  const read = model.importTable(table, { format: "xlsx", dryRun: true });
  assert.deepEqual([read.changes, read.refusals], [[], []]);
});

test("the documented calls", { skip: !enabled }, () => {
  const model = IfcModel.parse(bytes);
  const structure = IfcModel.parse(bytes);
  const costs = new TextEncoder().encode(
    "Index,Name,Unit,Quantity,Value\n1,Transport,h,2.5,80\n",
  );
  const console = { log() {} };
  // docs:snippet js-tools
  const handover = model.runTool("export-cobie", { format: "xlsx" });
  for (const note of handover.report.notes) {
    console.log(note.code, note.entities, note.message); // what it still lacks
  }
  const workbook = handover.files[0].data; // a Uint8Array

  model.runTool("import-costs", { name: "Estimate" }, costs);
  model.runToolWith("merge", structure);
  const { report } = model.runTool("migrate", { to: "ifc4x3" });
  // docs:end
  assert.equal(new TextDecoder().decode(workbook.slice(0, 2)), "PK");
  assert.equal(report.applied, true);
  assert.equal(model.schema, "IFC4X3_ADD2");
});

test("refusals have their code", { skip: !enabled }, () => {
  const model = IfcModel.parse(bytes);
  throwsCode(() => model.runTool("fly"), "invalid-value");
  throwsCode(() => model.runTool("move", { speed: 1 }), "invalid-value");
  throwsCode(() => model.runTool("extract", { include: "!!" }), "invalid-selector");
  throwsCode(() => model.runTool("cost", { item: 999999n }), "missing-entity");
});
