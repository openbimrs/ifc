// Round-trip smoke test for the openbim-ifc-wasm Node package (#34).
//
// Proves the binding is not just a build artifact: parse a small IFC file,
// read entities, edit one, add one, write the file, parse it back, and check
// every error path throws an `IfcError` with a stable `code`.
//
// Usage: IFC_WASM_PKG=<package-dir> node --test smoke.mjs
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const pkg = path.resolve(process.env.IFC_WASM_PKG ?? "pkg");
const { IfcModel } = createRequire(import.meta.url)(
  path.join(pkg, "openbim_ifc_wasm.js"),
);

const FILE = `ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');
FILE_NAME('smoke.ifc','2026-09-23T00:00:00',('a'),('o'),'p','s','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'Project',*,$,$,$,$,$);
#2=IFCPROPERTYSINGLEVALUE('Flags',$,IFCLOGICAL(.U.),$);
#3=IFCPROPERTYSINGLEVALUE('Count',$,IFCINTEGER(9007199254740993),$);
#5=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,$,$,$,.STANDARD.);
#6=IFCRELDEFINESBYPROPERTIES('2YvctVUKr0kugbFTf53O9L',$,$,$,(#5),#1);
ENDSEC;
END-ISO-10303-21;
`;

const bytes = new TextEncoder().encode(FILE);
const parse = () => IfcModel.parse(bytes);

/** `fn` must throw an IfcError with this code. */
function throwsCode(fn, code) {
  assert.throws(fn, (error) => {
    assert.equal(error.name, "IfcError");
    assert.equal(error.code, code, error.message);
    return true;
  });
}

test("parse reads the header and every entity in file order", () => {
  const model = parse();
  assert.equal(model.schema, "IFC4");
  assert.equal(model.size, 5);
  assert.deepEqual(model.ids(), [1n, 2n, 3n, 5n, 6n]);
  assert.deepEqual(model.diagnostics(), []);
  assert.equal(model.typeOf(5n), "IFCWALL");
  assert.deepEqual(model.idsOfType("ifcWall"), [5n]);
  assert.deepEqual(model.idsOfTypeIncludingSubtypes("IfcBuildingElement"), [5n]);
  assert.deepEqual(model.idsOfType("IfcBuildingElement"), [], "exact query");
});

test("values keep the distinctions a naive binding would lose", () => {
  const model = parse();
  assert.deepEqual(model.attribute(1n, 1), { kind: "null" });
  assert.deepEqual(model.attribute(1n, 3), { kind: "derived" });
  assert.deepEqual(model.attribute(2n, 2), {
    kind: "typed",
    type: "IFCLOGICAL",
    value: { kind: "unknown" },
  });
  // 2^53 + 1: a JS number would round this to 2^53.
  assert.deepEqual(model.attribute(3n, 2), {
    kind: "typed",
    type: "IFCINTEGER",
    value: { kind: "integer", value: 9007199254740993n },
  });
  assert.deepEqual(model.attribute(5n, 8), { kind: "enum", value: "STANDARD" });
  assert.deepEqual(model.attribute(6n, 4), {
    kind: "list",
    items: [{ kind: "ref", id: 5n }],
  });
});

test("an edit and an added entity survive write and re-parse", () => {
  const model = parse();
  const previous = model.setAttribute(5n, 2, { kind: "text", value: "Renamed" });
  assert.deepEqual(previous, { kind: "text", value: "Wall" });
  const point = model.add("IfcCartesianPoint", [
    { kind: "list", items: [{ kind: "real", value: 1.5 }, { kind: "real", value: 0 }] },
  ]);
  assert.equal(point, 7n);

  const reparsed = IfcModel.parse(model.write());
  assert.deepEqual(reparsed.attribute(5n, 2), { kind: "text", value: "Renamed" });
  assert.equal(reparsed.typeOf(point), "IFCCARTESIANPOINT");
  assert.deepEqual(reparsed.attribute(point, 0), {
    kind: "list",
    items: [{ kind: "real", value: 1.5 }, { kind: "real", value: 0 }],
  });
  // Untouched values round-trip exactly, including the 64-bit integer.
  for (const id of model.ids()) {
    if (id === 5n) continue;
    assert.deepEqual(reparsed.attributes(id), model.attributes(id), `#${id}`);
  }
});

test("removing an entity leaves reported dangling references", () => {
  const model = parse();
  model.remove(5n);
  assert.deepEqual(model.danglingReferences(), [[6n, 5n]]);
});

test("every failure is an IfcError with a stable code", () => {
  const model = parse();
  throwsCode(() => IfcModel.parse(new TextEncoder().encode("nope")), "parse");
  throwsCode(() => model.typeOf(99n), "missing-entity");
  throwsCode(
    () => IfcModel.parse(new TextEncoder().encode(FILE.replace("'IFC4'", "'IFC9'")))
      .idsOfTypeIncludingSubtypes("IfcWall"),
    "unsupported-schema",
  );
  throwsCode(() => model.setAttribute(5n, 0, { kind: "bogus" }), "invalid-value");
  throwsCode(() => model.setAttribute(5n, 0, { kind: "real", value: NaN }), "invalid-value");
  throwsCode(() => model.setAttribute(5n, 0, { kind: "enum", value: "A B" }), "invalid-value");
  throwsCode(() => model.setAttribute(5n, 0, "plain string"), "invalid-value");
  throwsCode(() => model.add("Ifc Wall", []), "invalid-value");
  throwsCode(
    () => model.setAttribute(5n, 0, { kind: "integer", value: 2n ** 64n }),
    "out-of-range",
  );
  // An integral number beyond 2^53 may already be rounded, so it is refused.
  throwsCode(
    () => model.setAttribute(5n, 0, { kind: "integer", value: 2 ** 60 }),
    "invalid-value",
  );
  // A refused edit leaves the model unchanged.
  assert.deepEqual(model.attribute(5n, 0), {
    kind: "text",
    value: "1YvctVUKr0kugbFTf53O9L",
  });
});

test("an empty model can be built from scratch and written", () => {
  const model = new IfcModel();
  const id = model.add("IFCCARTESIANPOINT", [
    { kind: "list", items: [{ kind: "real", value: 0 }] },
  ]);
  assert.equal(id, 1n);
  const text = new TextDecoder().decode(model.write());
  assert.match(text, /#1=IFCCARTESIANPOINT\(\(0\.\)\);/);
});

test("documented example: read, edit and write a file", () => {
  // docs:snippet js-read-edit-write
  const model = IfcModel.parse(bytes); // bytes: the .ifc file as a Uint8Array
  const schema = model.schema; // "IFC4"

  for (const wall of model.idsOfType("IfcWall")) {
    // Names resolve against the release the header declares.
    const name = model.attributeByName(wall, "Name"); // { kind: "text", value: "Wall" }
    // A plain value is coerced against the declared type (IfcLabel: text).
    model.setAttributeByName(wall, "Name", `${name.value} (checked)`);
    // An IfcWallTypeEnum item, in any case; an IfcValue is written exactly.
    model.setAttributeByName(wall, "PredefinedType", "partitioning");
  }

  const out = model.write(); // a Uint8Array, ready to save
  // docs:end
  assert.equal(schema, "IFC4");
  assert.deepEqual(IfcModel.parse(out).attribute(5n, 2), {
    kind: "text",
    value: "Wall (checked)",
  });
});

// --- #326: attributes by name ----------------------------------------------

test("attributes resolve by name against the declared release", () => {
  const model = parse();
  const names = model.attributeNames(5n);
  assert.deepEqual(names[0], {
    name: "GlobalId",
    index: 0,
    typeName: "IfcGloballyUniqueId",
    optional: false,
    aggregate: false,
    derived: false,
    declaredBy: "IfcRoot",
  });
  assert.deepEqual(names.map((attribute) => attribute.name).slice(-2), ["Tag", "PredefinedType"]);
  assert.deepEqual(model.attributeByName(5n, "predefinedtype"), { kind: "enum", value: "STANDARD" });
  const previous = model.setAttributeByName(5n, "Name", { kind: "text", value: "Renamed" });
  assert.deepEqual(previous, { kind: "text", value: "Wall" });
  assert.deepEqual(model.attribute(5n, 2), { kind: "text", value: "Renamed" });

  // The IFC2X3 task keeps Status one slot earlier than IFC4's.
  const task = (schema, data) =>
    IfcModel.parse(new TextEncoder().encode(FILE.replace("'IFC4'", `'${schema}'`).replace(
      "#1=IFCPROJECT", `${data}\n#1=IFCPROJECT`,
    )));
  const ifc2x3 = task("IFC2X3", "#9=IFCTASK('3YvctVUKr0kugbFTf53O9L',$,'T',$,$,'T1','Planned','W',.F.,1);");
  const ifc4 = task("IFC4", "#9=IFCTASK('3YvctVUKr0kugbFTf53O9L',$,'T',$,$,'T1',$,'Planned','W',.F.,1,$,$);");
  for (const [model, slot] of [[ifc2x3, 6], [ifc4, 7]]) {
    assert.deepEqual(model.attributeByName(9n, "Status"), { kind: "text", value: "Planned" });
    assert.equal(model.attributeNames(9n).find((a) => a.name === "Status").index, slot);
  }

  const before = model.write();
  assert.deepEqual(model.attributeByName(5n, "IsDefinedBy"), {
    kind: "list",
    items: [{ kind: "ref", id: 6n }],
  });
  throwsCode(() => model.setAttributeByName(5n, "Nmae", { kind: "null" }), "unknown-attribute");
  throwsCode(() => model.attributeNames(99n), "missing-entity");
  throwsCode(() => ifc4.attributeByName(9n, "TaskId"), "unknown-attribute");
  const unit = model.add("IfcSIUnit", [
    { kind: "derived" },
    { kind: "enum", value: "LENGTHUNIT" },
    { kind: "null" },
    { kind: "enum", value: "METRE" },
  ]);
  assert.equal(model.attributeNames(unit)[0].derived, true);
  const withUnit = model.write();
  throwsCode(() => model.setAttributeByName(unit, "Dimensions", { kind: "null" }), "derived-attribute");
  assert.deepEqual(model.write(), withUnit, "a refused write changes nothing");
  assert.notDeepEqual(before, withUnit);
  throwsCode(
    () => IfcModel.parse(new TextEncoder().encode(FILE.replace("'IFC4'", "'IFC9'")))
      .attributeByName(5n, "Name"),
    "unsupported-schema",
  );
});

// --- #342: plain values coerced against the declared type ------------------

test("plain values are coerced against the declared type", () => {
  const model = parse();
  model.setAttributeByName(5n, "Name", "W");
  assert.deepEqual(model.attributeByName(5n, "Name"), { kind: "text", value: "W" });
  model.setAttributeByName(5n, "PredefinedType", "Shear");
  assert.deepEqual(model.attributeByName(5n, "PredefinedType"), { kind: "enum", value: "SHEAR" });
  model.setAttributeByName(5n, "Description", null);
  assert.deepEqual(model.attributeByName(5n, "Description"), { kind: "null" });
  const point = model.add("IfcCartesianPoint", [{ kind: "list", items: [{ kind: "real", value: 0 }] }]);
  model.setAttributeByName(point, "Coordinates", [1, 2.5, 3n]);
  assert.deepEqual(model.attributeByName(point, "Coordinates"), {
    kind: "list",
    items: [{ kind: "real", value: 1 }, { kind: "real", value: 2.5 }, { kind: "real", value: 3 }],
  });
  const style = model.add("IfcCurveStyle", [{ kind: "text", value: "c" }]);
  model.setAttributeByName(style, "CurveWidth", "by layer");
  assert.deepEqual(model.attributeByName(style, "CurveWidth"), {
    kind: "typed",
    type: "IFCDESCRIPTIVEMEASURE",
    value: { kind: "text", value: "by layer" },
  });
  // An IfcValue in an array is exact; a tagged object as before.
  model.setAttributeByName(point, "Coordinates", [{ kind: "real", value: 4 }, 5]);
  assert.deepEqual(model.attributeByName(point, "Coordinates").items[1], { kind: "real", value: 5 });

  const before = model.write();
  throwsCode(() => model.setAttributeByName(5n, "Name", 1), "type-mismatch");
  throwsCode(() => model.setAttributeByName(5n, "PredefinedType", "CURVED"), "type-mismatch");
  throwsCode(() => model.setAttributeByName(style, "CurveWidth", 2.5), "ambiguous-value");
  throwsCode(() => model.setAttributeByName(2n, "NominalValue", "x"), "ambiguous-value");
  throwsCode(() => model.setAttributeByName(point, "Coordinates", [Number.NaN]), "invalid-value");
  throwsCode(() => model.setAttributeByName(5n, "Name", undefined), "invalid-value");
  assert.deepEqual(model.write(), before, "a refused write changes nothing");
  assert.match(new TextDecoder().decode(before), /IFCDESCRIPTIVEMEASURE\('by layer'\)/);
});

// --- #244: lenient reads, header, validation, ifcXML, reachability --------

const DAMAGED = FILE.replace(
  "#6=IFCRELDEFINESBYPROPERTIES",
  "#4=IFCWALL('x',,;\n#6=IFCRELDEFINESBYPROPERTIES",
);
const damagedBytes = new TextEncoder().encode(DAMAGED);

test("a lenient read skips a damaged record and reports it", () => {
  throwsCode(() => IfcModel.parse(damagedBytes), "parse");
  throwsCode(() => IfcModel.parseWithOptions(damagedBytes, {}), "parse");
  const model = IfcModel.parseWithOptions(damagedBytes, { onMalformed: "skip" });
  assert.deepEqual(model.ids(), [1n, 2n, 3n, 5n, 6n]);
  assert.equal(model.diagnostics().length, 1);
  throwsCode(
    () => IfcModel.parseWithOptions(damagedBytes, { onMalformed: "drop" }),
    "invalid-value",
  );
  throwsCode(
    () => IfcModel.parseWithOptions(damagedBytes, { checkReferences: 1 }),
    "invalid-value",
  );
});

test("the header reads every field and a replacement is written", () => {
  const model = parse();
  const header = model.header();
  assert.deepEqual(header, {
    description: ["ViewDefinition [CoordinationView]"],
    implementationLevel: "2;1",
    name: "smoke.ifc",
    timeStamp: "2026-09-23T00:00:00",
    author: ["a"],
    organization: ["o"],
    preprocessorVersion: "p",
    originatingSystem: "s",
    authorization: "",
    schema: ["IFC4"],
  });
  model.setHeader({ ...header, name: "edited.ifc", author: ["Zoë"] });
  const reparsed = IfcModel.parse(model.write());
  assert.equal(reparsed.header().name, "edited.ifc");
  assert.deepEqual(reparsed.header().author, ["Zoë"]);
  throwsCode(() => model.setHeader({ ...header, name: 3 }), "invalid-value");
  throwsCode(() => model.setHeader({ name: "x" }), "invalid-value");
  assert.equal(model.header().name, "edited.ifc", "a refused header changes nothing");
});

test("validation returns structured findings", () => {
  const model = parse();
  model.remove(1n); // #6 now references a missing #1
  const report = model.validate();
  assert.equal(report.conformant, false);
  assert.equal(report.truncated, false);
  const finding = report.findings.find(
    (f) => f.severity === "error" && f.entity === 6n,
  );
  assert.ok(finding, JSON.stringify(report.findings.map((f) => f.path)));
  assert.equal(typeof finding.rule, "string");
  assert.equal(typeof finding.message, "string");
  assert.equal(report.errors, report.findings.filter((f) => f.severity === "error").length);
  const capped = model.validate(1);
  assert.equal(capped.findings.length, 1);
  assert.equal(capped.truncated, true);
  throwsCode(
    () => IfcModel.parse(new TextEncoder().encode(FILE.replace("'IFC4'", "'IFC9'"))).validate(),
    "unsupported-schema",
  );
});

test("ifcXML round-trips in both layouts", () => {
  const model = parse();
  const native = IfcModel.parseIfcXml(model.writeIfcXml());
  assert.deepEqual(native.ids(), model.ids());
  for (const id of model.ids()) {
    assert.deepEqual(native.attributes(id), model.attributes(id), `#${id}`);
  }
  // The XSD layout refuses what it cannot carry: `*` in IfcProject.Description.
  throwsCode(() => model.writeIfcXml("IFC4"), "write");
  const person = IfcModel.parse(
    new TextEncoder().encode(
      FILE.replace(/DATA;[\s\S]*ENDSEC;\nEND/, "DATA;\n#1=IFCPERSON($,'Doe',$,$,$,$,$,$);\nENDSEC;\nEND"),
    ),
  );
  const xsd = person.writeIfcXml("IFC4");
  assert.match(new TextDecoder().decode(xsd), /IFC4\/ADD2_TC1\/XML/);
  const back = IfcModel.parseIfcXml(xsd, "IFC4");
  assert.deepEqual(back.attributes(1n), person.attributes(1n));
  throwsCode(() => model.writeIfcXml("IFC2X3"), "unsupported-profile");
  throwsCode(() => IfcModel.parseIfcXml(new TextEncoder().encode("<a><b></a>")), "parse");
});

test("ifcZIP is read by parse and written by writeIfcZip", () => {
  const model = parse();
  const zipped = model.writeIfcZip();
  assert.deepEqual([...zipped.slice(0, 4)], [0x50, 0x4b, 0x03, 0x04]);
  assert.deepEqual(IfcModel.parse(zipped).write(), model.write());
  const xml = IfcModel.parse(model.writeIfcZip("ifcxml"));
  assert.deepEqual(xml.ids(), model.ids());
  for (const id of model.ids()) {
    assert.deepEqual(xml.attributes(id), model.attributes(id), `#${id}`);
  }
  throwsCode(() => model.writeIfcZip("json"), "invalid-value");
  throwsCode(() => model.writeIfcZip(undefined, "IFC4"), "invalid-value");
  const empty = new Uint8Array(22);
  empty.set([0x50, 0x4b, 0x05, 0x06]);
  throwsCode(() => IfcModel.parse(empty), "parse");
});

test("unreachable products carry a stable reason", () => {
  const file = FILE.replace(
    "#5=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,$,$,$,.STANDARD.);",
    "#10=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,$,$);\n" +
      "#11=IFCSHAPEREPRESENTATION(#10,'Body','SweptSolid',());\n" +
      "#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#11));\n" +
      "#5=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,$,#12,$,.STANDARD.);",
  );
  const model = IfcModel.parse(new TextEncoder().encode(file));
  const [product, ...rest] = model.unreachableProducts();
  assert.equal(rest.length, 0);
  assert.equal(product.id, 5n);
  assert.equal(product.reason, "not-contained-in-spatial-structure");
  assert.deepEqual(product.foundViews, []);
  assert.equal(typeof product.message, "string");
});

test("documented example: lenient read, header, validation and ifcXML", () => {
  const bytes = damagedBytes;
  // docs:snippet js-beyond-records
  // A damaged export: skip what cannot be read, and say what was skipped.
  const model = IfcModel.parseWithOptions(bytes, { onMalformed: "skip" });
  const skipped = model.diagnostics(); // one message per dropped record

  const header = model.header(); // { name, timeStamp, author, schema, ... }
  model.setHeader({ ...header, author: ["Reviewer"] });

  const report = model.validate(); // { conformant, errors, findings, ... }
  const errors = report.findings.filter((f) => f.severity === "error");
  // each finding: { rule, entity, attributeName, path, message, ... }

  const xml = model.writeIfcXml(); // lossless ifcXML; or writeIfcXml("IFC4")
  const fromXml = IfcModel.parseIfcXml(xml);
  // docs:end
  assert.equal(skipped.length, 1);
  assert.deepEqual(fromXml.header().author, ["Reviewer"]);
  assert.equal(errors.length, report.errors);
  assert.deepEqual(fromXml.ids(), model.ids());
});

// --- Domain views (#123) ----------------------------------------------------

const fixtures = path.resolve(
  path.dirname(new URL(import.meta.url).pathname),
  "../../../../test/fixtures",
);
const openFixture = (name) =>
  IfcModel.parse(readFileSync(path.join(fixtures, name)));

/** A wall classified directly and through its type, with a layered type. */
const CLASSIFIED = `ISO-10303-21;
HEADER;FILE_DESCRIPTION((''),'2;1');FILE_NAME('','',(''),(''),'','','');FILE_SCHEMA(('IFC4'));ENDSEC;
DATA;
#2=IFCWALLTYPE('1YvctVUKr0kugbFTf53O9L',$,'WT',$,$,(#30),$,$,$,.SOLIDWALL.);
#3=IFCWALL('2YvctVUKr0kugbFTf53O9L',$,'Wall',$,$,$,$,$,.STANDARD.);
#30=IFCPROPERTYSET('3ZvctVUKr0kugbFTf53O9L',$,'Pset_WallCommon',$,(#31));
#31=IFCPROPERTYSINGLEVALUE('IsExternal',$,IFCBOOLEAN(.T.),$);
#4=IFCRELDEFINESBYTYPE('3YvctVUKr0kugbFTf53O9L',$,$,$,(#3),#2);
#10=IFCCLASSIFICATION('CSI',$,$,'Uniclass 2015',$,$,$);
#12=IFCCLASSIFICATIONREFERENCE($,'Ss_25_10','Wall systems',#10,$,$);
#13=IFCRELASSOCIATESCLASSIFICATION('0ZvctVUKr0kugbFTf53O9L',$,$,$,(#3),#12);
#20=IFCMATERIAL('Concrete',$,$);
#22=IFCMATERIALLAYER(#20,0.2,.U.,'Core',$,$,$);
#24=IFCMATERIALLAYERSET((#22),'WT-200',$);
#26=IFCRELASSOCIATESMATERIAL('2ZvctVUKr0kugbFTf53O9L',$,$,$,(#2),#24);
ENDSEC;
END-ISO-10303-21;
`;

test("property sets resolve type inheritance with typed values", () => {
  const model = openFixture("synthetic-properties/synthetic_properties.ifc");
  const sets = model.propertySets(30n);
  assert.deepEqual(
    sets.map((set) => [set.name, set.source, set.sourceId]),
    [
      ["Pset_WallCommon", "occurrence", undefined],
      ["Qto_WallBaseQuantities", "occurrence", undefined],
      ["Pset_WallCommon", "type", 29n],
    ],
  );
  assert.equal(sets[0].globalId, "0Mz9fPfwfBYBYTYsJjiw_L");
  assert.deepEqual(sets[0].properties[0].value, {
    kind: "typed",
    type: "IFCBOOLEAN",
    value: { kind: "bool", value: false },
  });
  const width = sets[1].properties[0];
  assert.equal(width.typeName, "IFCQUANTITYLENGTH");
  assert.equal(width.unit, 7n);
  assert.deepEqual(width.value, {
    kind: "typed",
    type: "IFCLENGTHMEASURE",
    value: { kind: "real", value: 200 },
  });
  const unit = model.resolveUnit("IFCLENGTHMEASURE", width.unit);
  assert.equal(unit.fromProject, false);
  assert.ok(Math.abs(unit.scale - 0.001) < 1e-15);
  assert.equal(model.resolveUnit("IFCLENGTHMEASURE").fromProject, true);
});

test("the spatial tree, systems, cost and georeferencing cross as records", () => {
  const tree = openFixture("synthetic-properties/synthetic_properties.ifc").spatialTree();
  assert.deepEqual(
    tree.nodes.map((node) => [node.id, node.kind]),
    [[22n, "project"], [23n, "site"], [24n, "building"], [25n, "storey"]],
  );
  assert.deepEqual(tree.nodes[3].elements, [30n, 31n]);

  const { systems } = openFixture("synthetic-systems/synthetic_systems.ifc").systems();
  const heating = systems.find((system) => system.id === 14n);
  assert.equal(heating.predefinedType, "HEATING");
  assert.deepEqual(heating.servicedBuildings, [12n]);

  const cost = openFixture("synthetic-cost-schedule/synthetic_cost_schedule.ifc").cost();
  assert.deepEqual(cost.schedules[0].items, [38n, 42n, 44n]);
  const setup = cost.items.find((item) => item.id === 44n).values[0];
  assert.equal(setup.operator, "ADD");
  assert.deepEqual(setup.components[0].appliedValue, {
    kind: "typed",
    type: "IFCMONETARYMEASURE",
    value: { kind: "real", value: 320 },
  });

  const [map] = openFixture("synthetic-surfaces/synthetic_conic_offset_bounded.ifc").georeferencing();
  assert.equal(map.kind, "map-conversion");
  assert.equal(map.targetCrs.name, "EPSG:25832");
  assert.deepEqual(map.translation, [1, 2, 0.01]);
});

test("approvals, constraints and controls cross as records (#491)", () => {
  const model = openFixture("synthetic-governance/governance_ifc4.ifc");
  const [concept, facade] = model.approvals();
  assert.deepEqual(concept.objects, [10n, 11n]);
  assert.deepEqual(concept.timeOfApproval, { kind: "text", value: "2027-02-01T09:00:00" });
  assert.equal(facade.level, undefined);
  const [width, , quality] = model.constraints();
  assert.equal(width.dataValue.type, "IFCPOSITIVELENGTHMEASURE");
  assert.deepEqual(quality.benchmarkValues, [31n, 30n]);
  const [permit, order] = model.controls();
  assert.equal(permit.identification, "P-7");
  assert.deepEqual(order.objects, [11n, 10n]);
});

test("resources and inventories cross as records (#491)", () => {
  const model = openFixture("synthetic-resources/resources_ifc4.ifc");
  const [crew, mason, mixer] = model.resources();
  assert.deepEqual([crew.children, crew.objects], [[22n, 21n], [10n]]);
  assert.deepEqual([mason.parent, mason.usage.scheduleWork], [20n, "PT64H"]);
  assert.equal(mixer.usage, undefined);
  const [furniture] = model.inventories();
  assert.deepEqual(furniture.items, [11n]);
});

test("structural analysis crosses as one record (#491)", () => {
  const found = openFixture("synthetic-structural/structural_ifc4.ifc").structuralAnalysis();
  const [model] = found.models;
  assert.deepEqual(model.items, [20n, 21n, 22n, 23n]);
  assert.ok("orientationOf2dPlane" in model, Object.keys(model).join());
  const [pin, spring] = found.connections.map((c) => c.appliedCondition);
  assert.deepEqual(pin.translationalZ, { kind: "bool", value: true });
  assert.equal(pin.rotationalY, undefined);
  assert.deepEqual(spring.translationalZ, { kind: "real", value: 5000000 });
  const [snow, crane, reaction] = found.activities;
  assert.deepEqual([snow.target, reaction.isReaction], [20n, true]);
  const load = (id) => found.loads.find((l) => l.id === id);
  assert.deepEqual(load(snow.load).components, [{ name: "LinearForceZ", value: -1500 }]);
  assert.deepEqual(load(crane.load).locations.map((at) => at.coordinates), [[1], [3.5]]);
});

test("styles and layers cross as one record (#491)", () => {
  const styles = openFixture("synthetic-styles/styles_ifc4.ifc").styles();
  assert.deepEqual(styles.styledItems[0].styles, [22n, 30n]);
  const [glass] = styles.surfaceStyles;
  assert.deepEqual([glass.colour.rgb, glass.transparency], [[0.5, 0.75, 1], 0.6]);
  assert.equal(glass.rendering.diffuse.factor, 0.8);
  assert.equal(glass.rendering.reflection, undefined);
  assert.equal(styles.curveStyles[0].colour.name, "red");
  assert.deepEqual(styles.textStyles[0].fontFamily, ["Arial", "sans-serif"]);
  assert.deepEqual(styles.layers.map((layer) => layer.isOn), [undefined, true]);
});

test("alignments cross as records in metres and radians (#491)", () => {
  const [railway, track] = openFixture("synthetic-alignments/alignments_ifc4x3.ifc").alignments();
  const [line, curve] = railway.horizontal;
  assert.deepEqual([line.predefinedType, curve.startPoint], ["LINE", [0, 100]]);
  assert.ok(Math.abs(line.startDirection - Math.PI / 2) < 1e-12);
  assert.ok(Math.abs(railway.railHeadDistance - 1.5) < 1e-12);
  assert.equal(railway.stations[0].incomingStation, undefined);
  assert.deepEqual([track.parent, track.horizontalLayout, track.horizontal], [20n, 30n, []]);
});

test("schedules, working days and the critical path (#491)", () => {
  const file = path.resolve(
    path.dirname(fileURLToPath(import.meta.url)),
    "../../../../test/fixtures/synthetic-schedule/schedule_ifc4.ifc",
  );
  const bytes = readFileSync(file);
  const log = [];
  const console = { log: (...args) => log.push(args) };
  // docs:snippet js-schedule
  const model = IfcModel.parse(bytes);
  const schedule = model.schedule();
  const names = new Map(schedule.tasks.map((task) => [task.id, task.name]));
  const plan = model.criticalPath("2027-01-04", schedule.controls[0].id);
  for (const task of plan.tasks) {
    console.log(names.get(task.task), task.earlyStart, task.earlyFinish, task.isCritical);
  }
  const calendar = schedule.calendars[0].id;
  console.log(model.offsetWorkingDays(calendar, "2027-01-05", 1));
  // docs:end
  assert.deepEqual(log[0].length, 4);
  assert.ok(log.some((row) => row.join() === "Excavate,2027-01-04,2027-01-11,true"));
  assert.deepEqual(log.at(-1), ["2027-01-07"]);
  assert.equal(plan.finish, "2027-01-20");
  const { times } = schedule.tasks.find((task) => task.id === 20n);
  assert.deepEqual(times[0].scheduleDuration, { kind: "text", value: "P5D" });
  assert.equal(times[0].earlyStart, undefined);
  assert.equal(model.workingDays(calendar, "2027-01-04", "2027-01-11").length, 5);
  assert.equal(model.criticalPath("2027-01-04").tasks.length, plan.tasks.length);
  throwsCode(() => model.criticalPath("soon"), "invalid-value");
  throwsCode(() => model.offsetWorkingDays(calendar, "2027-01-04", -5), "out-of-range");
});

test("classification and material read through the type object", () => {
  const bytes = new TextEncoder().encode(CLASSIFIED);
  const log = [];
  const console = { log: (...args) => log.push(args) };
  // docs:snippet js-domain-views
  const model = IfcModel.parse(bytes);
  const [wall] = model.idsOfType("IfcWall");

  // Property sets: the wall's own first, then its type's; values typed.
  for (const set of model.propertySets(wall)) {
    for (const p of set.properties) console.log(set.name, p.name, p.value);
  }
  const classes = model.classifications(wall); // [{ identification, system, ... }]
  const material = model.material(wall); // { kind: "layer-set", layers, ... }
  const tree = model.spatialTree(); // { nodes: [{ kind: "storey", elements }] }
  // docs:end
  assert.equal(classes[0].identification, "Ss_25_10");
  assert.equal(classes[0].system.name, "Uniclass 2015");
  assert.equal(material.kind, "layer-set");
  assert.equal(material.source, "type");
  assert.deepEqual(material.layers[0].isVentilated, { kind: "unknown" });
  assert.equal(material.layers[0].material.name, "Concrete");
  assert.equal(tree.nodes.length, 0);
  assert.deepEqual(log, [
    ["Pset_WallCommon", "IsExternal", { kind: "typed", type: "IFCBOOLEAN", value: { kind: "bool", value: true } }],
  ]);
});

test("property sets of many objects answer as one object each", () => {
  const model = openFixture("synthetic-properties/synthetic_properties.ifc");
  // docs:snippet js-property-sets-many
  const every = model.propertySetsMany(); // every object definition, one pass
  const walls = model.propertySetsMany([30n, 31n]); // or the ids given, in order
  for (const { object, sets, refusal } of walls) {
    // refusal: the code and message propertySets(object) would throw
    console.log(object, refusal?.code ?? sets.map((set) => set.name));
  }
  // docs:end
  assert.deepEqual(walls[0].sets, model.propertySets(30n));
  assert.deepEqual(
    every.map((answer) => answer.object),
    model.idsOfTypeIncludingSubtypes("IfcObjectDefinition"),
  );
  const ids = [...model.ids(), 9999n].reverse();
  const many = model.propertySetsMany(BigUint64Array.from(ids));
  assert.equal(many.length, ids.length);
  for (const [i, answer] of many.entries()) {
    assert.equal(answer.object, ids[i]);
    try {
      assert.deepEqual(answer.sets, model.propertySets(ids[i]));
      assert.equal(answer.refusal, undefined);
    } catch (error) {
      if (error.name !== "IfcError") throw error;
      assert.deepEqual(answer.refusal, { code: error.code, message: error.message });
      assert.deepEqual(answer.sets, []);
    }
  }
  assert.deepEqual(model.propertySetsMany([]), []);
  throwsCode(() => model.propertySetsMany(["x"]), "invalid-value");
});

test("domain refusals carry the shared codes", () => {
  const model = IfcModel.parse(new TextEncoder().encode(CLASSIFIED));
  throwsCode(() => model.propertySets(999n), "missing-entity");
  const ifc2x3 = IfcModel.parse(
    new TextEncoder().encode(CLASSIFIED.replace("'IFC4'", "'IFC2X3'")),
  );
  // IFC2X3 is read through ePSet_MapConversion (#451): none here.
  assert.deepEqual(ifc2x3.georeferencing(), []);
  const ifc4x1 = IfcModel.parse(
    new TextEncoder().encode(CLASSIFIED.replace("'IFC4'", "'IFC4X1'")),
  );
  throwsCode(() => ifc4x1.georeferencing(), "unsupported-schema");
  throwsCode(() => ifc4x1.propertySets(3n), "unsupported-schema");
});

test("property sets are written as one checked transaction", async () => {
  const model = openFixture("synthetic-properties/synthetic_properties.ifc");
  const unchecked = { object: 31n, set: "Pset_WallCommon", name: "FireRating", value: { kind: "typed", type: "IFCLABEL", value: { kind: "text", value: "F60" } } };
  // Before its release's catalog is loaded, a Pset_/Qto_ write is refused
  // (#318) and the model is unchanged; other sets need no catalog.
  const unloaded = model.write();
  assert.equal(IfcModel.catalogLoaded("IFC4"), false);
  assert.throws(
    () => model.setProperties([unchecked]),
    (error) => error.code === "catalog-not-loaded" && /loadCatalog/.test(error.message),
  );
  assert.deepEqual(model.write(), unloaded);
  // docs:snippet js-catalog-load
  // The module embeds no PSD/QTO catalog: load the release's edition once,
  // before the first write to a Pset_ or Qto_ set.
  await IfcModel.loadCatalog(model.schema); // reads catalog/ifc4-add2-tc1.bin
  // docs:end
  assert.equal(IfcModel.catalogLoaded("IFC4"), true);
  assert.equal(IfcModel.catalogLoaded("IFC4X3"), false, "only the edition asked for");
  // docs:snippet js-domain-write
  const label = (value) => ({ kind: "typed", type: "IFCLABEL", value: { kind: "text", value } });
  // Wall #31 inherits FireRating from its type: the write overrides it on
  // the wall and never changes the type's shared set.
  const result = model.setProperties([
    { object: 31n, set: "Pset_WallCommon", name: "FireRating", value: label("F60") },
    {
      object: 30n,
      set: "Qto_WallBaseQuantities",
      name: "Width",
      value: { kind: "typed", type: "IFCLENGTHMEASURE", value: { kind: "real", value: 250 } },
    },
    { object: 30n, set: "Pset_WallCommon", name: "IsExternal", remove: true },
  ]);
  // result.properties: per edit, the entity now holding the value
  const fireRating = model
    .propertySets(31n)
    .find((set) => set.source === "occurrence" && set.name === "Pset_WallCommon")
    .properties.find((p) => p.name === "FireRating");
  // docs:end
  assert.equal(result.properties.length, 3);
  assert.equal(result.properties[2], undefined);
  assert.deepEqual(fireRating.value, label("F60"));
  assert.deepEqual(model.attribute(35n, 2), label("F30"), "the type's value is unchanged");

  // The values read back identically through STEP and ifcXML.
  const values = (m) =>
    m.propertySets(31n).flatMap((set) => set.properties.map((p) => [set.source, set.name, p.name, p.value]));
  const expected = values(model);
  assert.deepEqual(values(IfcModel.parse(model.write())), expected);
  assert.deepEqual(values(IfcModel.parseIfcXml(model.writeIfcXml())), expected);

  // Single-edit wrappers.
  const id = model.setProperty(31n, "Custom", "Note", label("x"));
  assert.equal(model.typeOf(id), "IFCPROPERTYSINGLEVALUE");
  model.removeProperty(31n, "Custom", "Note");

  // SI input (#639), with the project's length unit in millimetres.
  model.setAttribute(6n, 2, { kind: "enum", value: "MILLI" });
  const length = (value) => ({ kind: "typed", type: "IFCLENGTHMEASURE", value: { kind: "real", value } });
  model.setProperties([{ object: 30n, set: "Custom", name: "Reach", value: length(0.25) }], { si: true });
  model.setProperty(30n, "Custom", "Height", length(3), undefined, { si: true });
  const custom = model.propertySets(30n).find((set) => set.name === "Custom");
  assert.deepEqual(Object.fromEntries(custom.properties.map((p) => [p.name, p.value])), {
    Reach: length(250),
    Height: length(3000),
  });
  throwsCode(
    () => model.setProperties([{ object: 30n, set: "Custom", name: "X", value: length(1) }], { si: 1 }),
    "invalid-value",
  );
  model.removeProperty(30n, "Custom", "Reach");
  model.removeProperty(30n, "Custom", "Height");

  // Every refusal has its code and leaves the model unchanged.
  const before = model.write();
  const refuses = (edits, code) => {
    throwsCode(() => model.setProperties(edits), code);
    assert.deepEqual(model.write(), before, code);
  };
  refuses([{ object: 31n, set: "Pset_WallCommon", name: "FireRating", value: { kind: "typed", type: "IFCREAL", value: { kind: "real", value: 1 } } }], "template-violation");
  refuses([{ object: 31n, set: "Pset_WallCommon", name: "IsExternal", remove: true }], "missing-property");
  refuses([{ object: 31n, set: "Custom", name: "A", value: { kind: "real", value: 1 } }], "invalid-value");
  refuses(
    [
      { object: 31n, set: "Custom", name: "A", value: label("valid") },
      { object: 999n, set: "Custom", name: "A", value: label("x") },
    ],
    "missing-entity",
  );
  refuses([{ object: 31n, set: "Custom", name: "A" }], "invalid-value");
  const ifc4x1 = IfcModel.parse(new TextEncoder().encode(CLASSIFIED.replace("'IFC4'", "'IFC4X1'")));
  throwsCode(() => ifc4x1.setProperty(3n, "Custom", "A", label("x")), "unsupported-schema");
});

test("the catalog loads per release, from bytes or a base URL, checked against its pin", async () => {
  const catalog = path.join(pkg, "catalog");
  const files = ["IFC2X3", "IFC4", "IFC4X3"].map((release) => IfcModel.catalogFile(release));
  assert.deepEqual(files, ["ifc2x3-tc1.bin", "ifc4-add2-tc1.bin", "ifc4x3-add2.bin"]);
  assert.equal(IfcModel.catalogFile("IFC4X3_ADD2"), "ifc4x3-add2.bin");
  throwsCode(() => IfcModel.catalogFile("IFC4X1"), "unsupported-schema");
  await assert.rejects(IfcModel.loadCatalog("IFC4X1"), (error) => error.code === "unsupported-schema");

  // Another edition's bytes, or damaged ones, load nothing.
  const ifc2x3 = readFileSync(path.join(catalog, "ifc2x3-tc1.bin"));
  const ifc4x3 = readFileSync(path.join(catalog, "ifc4x3-add2.bin"));
  throwsCode(() => IfcModel.loadCatalogBytes("IFC2X3", ifc4x3), "invalid-value");
  const damaged = Uint8Array.from(ifc2x3);
  damaged[damaged.length - 1] ^= 1;
  await assert.rejects(
    IfcModel.loadCatalog("IFC2X3", { bytes: damaged }),
    (error) => error.code === "invalid-value",
  );
  assert.equal(IfcModel.catalogLoaded("IFC2X3"), false);

  // The caller's bytes, then a base URL: each edition once.
  await IfcModel.loadCatalog("IFC2X3", { bytes: ifc2x3 });
  assert.equal(IfcModel.catalogLoaded("IFC2X3"), true);
  await assert.rejects(
    IfcModel.loadCatalog("IFC4X3", { baseUrl: new URL("file:///nonexistent/") }),
    (error) => error.code === "io",
  );
  const base = new URL(`file://${catalog}`); // no trailing slash: still a directory
  await Promise.all([IfcModel.loadCatalog("IFC4X3", { baseUrl: base }), IfcModel.loadCatalog("IFC4X3_ADD2")]);
  assert.equal(IfcModel.catalogLoaded("IFC4X3"), true);
  // Every edition is loaded now; loading all again is a no-op.
  await IfcModel.loadCatalog();
});

// --- #330: schema-checked entity creation ---------------------------------

/** An empty model whose header names the release creation checks against. */
function emptyModel(schema = "IFC4") {
  const model = new IfcModel();
  model.setHeader({ ...model.header(), schema: [schema] });
  return model;
}

const text = (value) => ({ kind: "text", value });
const token = (value) => ({ kind: "enum", value });
const ref = (id) => ({ kind: "ref", id });
const reals = (...values) => ({ kind: "list", items: values.map((value) => ({ kind: "real", value })) });

test("documented example: a model built from nothing", () => {
  const model = emptyModel("IFC4");
  // docs:snippet js-authoring
  const h = IfcModel.handle; // h(i): the entity operation i of the batch produces
  const result = model.author([
    { op: "project", attributes: { Name: text("Demo") } }, // 0
    { op: "placement" }, // 1: at the origin
    { op: "spatial", type: "IfcSite", parent: h(0), placement: h(1) }, // 2
    { op: "spatial", type: "IfcBuilding", parent: h(2) }, // 3
    { op: "placement", relativeTo: h(1) }, // 4
    { op: "spatial", type: "IfcBuildingStorey", parent: h(3), placement: h(4) }, // 5
    { op: "typeObject", type: "IfcWallType", attributes: { PredefinedType: token("STANDARD") } }, // 6
    { op: "placement", relativeTo: h(4), location: [1, 2, 0] }, // 7
    {
      op: "product",
      type: "IfcWall",
      container: h(5), // IfcRelContainedInSpatialStructure
      placement: h(7),
      typeObject: h(6), // IfcRelDefinesByType
      attributes: { Name: text("Wall") },
    },
  ]);
  const wall = result.ids[8]; // a bigint; every IfcRoot got a GlobalId
  // docs:end
  assert.equal(model.typeOf(wall), "IFCWALL");
  assert.equal(model.attributeByName(wall, "GlobalId").value.length, 22);
  const report = model.validate();
  assert.equal(report.errors + report.evaluationErrors, 0, JSON.stringify(report.findings));
});

/** The host test's model: units, a context, project, site, building and
 * storey, a wall type, and a placed wall contained in the storey and typed. */
function building(model) {
  const h = IfcModel.handle;
  return model.author([
    { op: "create", type: "IfcSIUnit", attributes: { UnitType: token("LENGTHUNIT"), Name: token("METRE") } },
    { op: "create", type: "IfcUnitAssignment", attributes: { Units: { kind: "list", items: [ref(h(0))] } } },
    { op: "create", type: "IfcCartesianPoint", attributes: { Coordinates: reals(0, 0, 0) } },
    { op: "create", type: "IfcAxis2Placement3D", attributes: { Location: ref(h(2)) } },
    {
      op: "create",
      type: "IfcGeometricRepresentationContext",
      attributes: {
        ContextType: text("Model"),
        CoordinateSpaceDimension: { kind: "integer", value: 3n },
        Precision: { kind: "real", value: 1e-5 },
        WorldCoordinateSystem: ref(h(3)),
      },
    },
    {
      op: "project",
      attributes: {
        Name: text("Demo"),
        UnitsInContext: ref(h(1)),
        RepresentationContexts: { kind: "list", items: [ref(h(4))] },
      },
    },
    { op: "placement" },
    { op: "spatial", type: "IfcSite", parent: h(5), placement: h(6) },
    { op: "placement", relativeTo: h(6) },
    { op: "spatial", type: "IfcBuilding", parent: h(7), placement: h(8) },
    { op: "placement", relativeTo: h(8) },
    { op: "spatial", type: "IfcBuildingStorey", parent: h(9), placement: h(10), attributes: { Name: text("Level 0") } },
    { op: "typeObject", type: "IfcWallType", attributes: { PredefinedType: token("STANDARD") } },
    { op: "placement", relativeTo: h(10), location: [1, 2, 0], axis: [0, 0, 1], refDirection: [1, 0, 0] },
    { op: "product", type: "IfcWall", container: h(11), placement: h(13), typeObject: h(12), attributes: { Name: text("Wall") } },
  ]).ids;
}

test("a model built from nothing validates and round-trips through STEP and ifcXML", () => {
  const model = emptyModel();
  const ids = building(model);
  const wall = ids[14];
  // A property set through the #316 call; no catalog needed for a custom set.
  model.setProperty(wall, "ACME_WallData", "Mark", { kind: "typed", type: "IFCLABEL", value: text("W-01") });
  const report = model.validate();
  assert.equal(report.errors + report.evaluationErrors, 0, JSON.stringify(report.findings));

  const step = model.write();
  assert.deepEqual(IfcModel.parse(step).write(), step);
  for (const profile of [undefined, "IFC4"]) {
    const back = IfcModel.parseIfcXml(model.writeIfcXml(profile), profile);
    assert.deepEqual(back.write(), step, `ifcXML ${profile ?? "native"}`);
  }
});

test("a refused batch leaves the model byte-identical", () => {
  const model = emptyModel();
  const ids = building(model);
  const before = model.write();
  throwsCode(
    () =>
      model.author([
        { op: "product", type: "IfcWall", container: ids[11] },
        { op: "contain", structure: ids[11], elements: [ids[14]] },
      ]),
    "invalid-model",
  );
  assert.deepEqual(model.write(), before);
});

test("createEntity and removeWithRelationships are one-operation batches", () => {
  const model = emptyModel();
  const ids = building(model);
  const proxy = model.createEntity("IfcBuildingElementProxy", { Name: text("Proxy") });
  assert.equal(model.typeOf(proxy), "IFCBUILDINGELEMENTPROXY");
  throwsCode(() => model.removeWithRelationships(ids[10]), "still-referenced");
  model.removeWithRelationships(ids[14]);
  assert.deepEqual(model.idsOfType("IfcRelContainedInSpatialStructure"), []);
  assert.deepEqual(model.danglingReferences(), []);
});

test("authoring refusals carry the shared codes", () => {
  const model = emptyModel();
  const ids = building(model);
  const refuse = (ops, code) => {
    const before = model.write();
    throwsCode(() => model.author(ops), code);
    assert.deepEqual(model.write(), before, code);
  };
  refuse([{ op: "create", type: "IfcWal" }], "unsupported-schema");
  refuse([{ op: "create", type: "IfcElement" }], "wrong-entity-type");
  refuse([{ op: "create", type: "IfcWall", attributes: { Nmae: text("x") } }], "unknown-attribute");
  refuse([{ op: "create", type: "IfcWallType" }], "missing-attribute");
  refuse([{ op: "create", type: "IfcWall", attributes: { Name: { kind: "integer", value: 3n } } }], "invalid-value");
  refuse([{ op: "create", type: "IfcWall", attributes: { ObjectPlacement: ref(99999n) } }], "missing-reference");
  refuse([{ op: "edit", entity: 99999n, attributes: {} }], "missing-entity");
  refuse([{ op: "edit", entity: ids[0], attributes: { Dimensions: { kind: "null" } } }], "derived-attribute");
  refuse([{ op: "project" }], "invalid-model");
  refuse([{ op: "remove", entity: ids[10] }], "still-referenced");
  // JavaScript-side conversion: the operation and its fields.
  refuse([{ op: "build" }], "invalid-value");
  refuse([{ op: "create", type: "IfcWall", colour: "red" }], "invalid-value");
  refuse([{ op: "placement", axis: [0, 0, 1] }], "invalid-value");
  refuse([{ op: "placement", location: [1, 2] }], "invalid-value");
  refuse([{ op: "contain", structure: ids[11], elements: "all" }], "invalid-value");
  refuse("not an array", "invalid-value");
  // A handle names an earlier operation.
  refuse([{ op: "create", type: "IfcWall", attributes: { ObjectPlacement: ref(IfcModel.handle(0)) } }], "invalid-value");
  // An IFC2X3 project needs an owner history.
  throwsCode(() => emptyModel("IFC2X3").author([{ op: "project" }]), "missing-attribute");
  throwsCode(() => new IfcModel().author([{ op: "project" }]), "unsupported-schema");
});

test("assignType propagates the type and replaces a type and container (#480)", () => {
  const model = emptyModel();
  const ids = building(model);
  const [context, buildingId, wall] = [ids[4], ids[9], ids[14]];
  const h = IfcModel.handle;
  const list = (...items) => ({ kind: "list", items });
  const added = model.author([
    { op: "create", type: "IfcCartesianPoint", attributes: { Coordinates: reals(0, 0, 0) } }, // 0
    { op: "create", type: "IfcAxis2Placement3D", attributes: { Location: ref(h(0)) } }, // 1
    {
      op: "create",
      type: "IfcBoundingBox",
      attributes: {
        Corner: ref(h(0)),
        XDim: { kind: "real", value: 5 },
        YDim: { kind: "real", value: 0.2 },
        ZDim: { kind: "real", value: 3 },
      },
    }, // 2
    {
      op: "create",
      type: "IfcShapeRepresentation",
      attributes: {
        ContextOfItems: ref(context),
        RepresentationIdentifier: text("Body"),
        RepresentationType: text("BoundingBox"),
        Items: list(ref(h(2))),
      },
    }, // 3
    {
      op: "create",
      type: "IfcRepresentationMap",
      attributes: { MappingOrigin: ref(h(1)), MappedRepresentation: ref(h(3)) },
    }, // 4
    { op: "create", type: "IfcMaterial", attributes: { Name: text("Concrete") } }, // 5
    {
      op: "create",
      type: "IfcMaterialLayer",
      attributes: { Material: ref(h(5)), LayerThickness: { kind: "real", value: 0.2 } },
    }, // 6
    { op: "create", type: "IfcMaterialLayerSet", attributes: { MaterialLayers: list(ref(h(6))) } }, // 7
    {
      op: "typeObject",
      type: "IfcWallType",
      attributes: { PredefinedType: token("SOLIDWALL"), RepresentationMaps: list(ref(h(4))) },
    }, // 8
    {
      op: "create",
      type: "IfcRelAssociatesMaterial",
      attributes: { RelatedObjects: list(ref(h(8))), RelatingMaterial: ref(h(7)) },
    }, // 9
    { op: "spatial", type: "IfcBuildingStorey", parent: buildingId, attributes: { Name: text("Level 1") } }, // 10
  ]).ids;
  const [newType, level1] = [added[8], added[10]];
  throwsCode(() => model.author([{ op: "assignType", typeObject: newType, objects: [wall] }]), "invalid-model");
  throwsCode(() => model.author([{ op: "contain", structure: level1, elements: [wall] }]), "invalid-model");
  throwsCode(
    () => model.author([{ op: "assignType", typeObject: newType, objects: [wall], replace: "yes" }]),
    "invalid-value",
  );
  model.author([
    {
      op: "assignType",
      typeObject: newType,
      objects: [wall],
      mapRepresentations: true,
      materialUsage: true,
      predefinedType: "sync",
      replace: true,
    },
    { op: "contain", structure: level1, elements: [wall], replace: true },
  ]);
  assert.equal(model.typeObject(wall), newType);
  const shape = model.attributeByName(wall, "Representation").id;
  const representation = model.attributeByName(shape, "Representations").items[0].id;
  assert.deepEqual(model.attributeByName(representation, "RepresentationType"), text("MappedRepresentation"));
  const report = model.validate();
  assert.equal(report.errors + report.evaluationErrors, 0, JSON.stringify(report.findings));
});

// --- GlobalIds, types, openings and fillings (#463) -------------------------

const RELEASES = ["relations_ifc2x3.ifc", "relations_ifc4.ifc", "relations_ifc4x3.ifc"];
const relations = (name) => openFixture(path.join("synthetic-relations", name));
const globalIdOf = (model, id) => model.attribute(id, 0).value;

test("an entity is found by its GlobalId in every release", () => {
  for (const name of RELEASES) {
    const model = relations(name);
    assert.equal(model.byGuid(globalIdOf(model, 17n)), 17n, name);
    assert.equal(model.byGuid("3MtNd0Uaz8Ix2OPtRq_3Kk"), undefined, name);
    assert.deepEqual(model.duplicateGlobalIds(), [], name);
  }
  const model = relations("relations_ifc4.ifc");
  throwsCode(() => model.byGuid("not a GlobalId"), "invalid-value");
  throwsCode(() => model.byGuid("4000000000000000000000"), "invalid-value");
});

test("a copied GlobalId is refused and listed with both holders", () => {
  const model = relations("relations_ifc4.ifc");
  const guid = globalIdOf(model, 17n);
  assert.equal(model.byGuid(guid), 17n);
  const copy = model.add(model.typeOf(17n), model.attributes(17n));
  throwsCode(() => model.byGuid(guid), "invalid-model");
  assert.deepEqual(model.duplicateGlobalIds(), [{ globalId: guid, ids: [17n, copy] }]);
  model.remove(copy);
  assert.equal(model.byGuid(guid), 17n);
});

test("new GlobalIds are valid and unique; name-based ones reproducible", () => {
  const model = relations("relations_ifc4.ifc");
  const drawn = new Set();
  for (let i = 0; i < 1000; i++) drawn.add(IfcModel.newGuid());
  assert.equal(drawn.size, 1000);
  for (const guid of [...drawn].slice(0, 20)) {
    assert.match(guid, /^[0-3][0-9A-Za-z_$]{21}$/);
    assert.equal(model.byGuid(guid), undefined, "parses as a GlobalId");
  }
  const named = IfcModel.nameBasedGuid(["my-exporter", "wall", "42"]);
  assert.equal(named, IfcModel.nameBasedGuid(["my-exporter", "wall", "42"]));
  assert.notEqual(named, IfcModel.nameBasedGuid(["my-exporter", "wall", "43"]));
  // Pinned in the facade: every binding derives the same GlobalId.
  assert.equal(IfcModel.nameBasedGuid(["openbim-ifc", "example"]), "347eFU5Y69bPY9V9tumQuV");
});

test("types, openings and fillings follow the relationships in every release", () => {
  for (const name of RELEASES) {
    const model = relations(name);
    assert.equal(model.typeObject(17n), 16n, name);
    assert.equal(model.typeObject(19n), undefined, name);
    assert.deepEqual(model.occurrencesOf(16n), [17n, 18n], name);
    assert.equal(model.typeObject(28n), 27n, name);
    assert.deepEqual(model.openingsOf(17n), [21n, 23n], name);
    assert.deepEqual(model.fillingsOf(21n), [28n], name);
    assert.deepEqual(model.fillingsOf(23n), [], name);
    assert.equal(model.voidedElementOf(22n), 18n, name);
  }
  const model = relations("relations_ifc2x3.ifc");
  throwsCode(() => model.typeObject(999n), "missing-entity");
  throwsCode(() => model.typeObject(8n), "wrong-entity-type");
  throwsCode(() => model.occurrencesOf(17n), "wrong-entity-type");
});

test("INVERSE attributes read by name through the declared release", () => {
  const refs = (...ids) => ({ kind: "list", items: ids.map((id) => ({ kind: "ref", id })) });
  for (const name of RELEASES) {
    const model = relations(name);
    const ifc2x3 = name === "relations_ifc2x3.ifc";
    if (ifc2x3) {
      assert.deepEqual(model.attributeByName(17n, "IsDefinedBy"), refs(20n, 36n), name);
      throwsCode(() => model.attributeByName(17n, "IsTypedBy"), "unknown-attribute");
    } else {
      assert.deepEqual(model.attributeByName(17n, "isDefinedBy"), refs(36n), name);
      assert.deepEqual(model.attributeByName(17n, "IsTypedBy"), refs(20n), name);
    }
    assert.deepEqual(model.attributeByName(17n, "ContainedInStructure"), refs(33n), name);
    assert.deepEqual(model.attributeByName(11n, "Decomposes"), refs(), name);
    assert.deepEqual(model.attributeByName(21n, "VoidsElements"), { kind: "ref", id: 24n }, name);
    throwsCode(() => model.setAttributeByName(17n, "HasOpenings", []), "inverse-attribute");
    assert.deepEqual(model.inverseReferences(21n), [
      { id: 24n, index: 5 },
      { id: 30n, index: 4 },
    ]);
    assert.equal(model.totalInverses(17n), 5, name);
    const defined = model.inverseAttributeNames(17n).find((info) => info.name === "IsDefinedBy");
    assert.equal(defined.entity, ifc2x3 ? "IfcRelDefines" : "IfcRelDefinesByProperties");
    assert.equal(defined.forAttribute, "RelatedObjects");
    assert.equal(defined.upper, undefined);
    const voids = model.inverseAttributeNames(21n).find((info) => info.name === "VoidsElements");
    assert.deepEqual([voids.aggregate, voids.lower, voids.upper], [false, 1, 1]);
  }
});

// --- Removing a product with what it owns, and purging (#478) ---------------

const CASCADES = ["cascade_ifc2x3.ifc", "cascade_ifc4.ifc", "cascade_ifc4x3.ifc"];
const cascade = (name) => openFixture(path.join("synthetic-relations", name));

test("removeProduct reports, applies and refuses with stable codes", () => {
  for (const name of CASCADES) {
    const model = cascade(name);
    const before = model.size;
    const dry = model.removeProduct(100n, { dryRun: true });
    assert.equal(dry.applied, false, name);
    assert.equal(model.size, before, name);
    assert.deepEqual(dry.removed[0], { id: 100n, typeName: "IFCDOOR" }, name);
    assert.deepEqual(
      dry.kept.find((kept) => kept.id === 112n),
      { id: 112n, typeName: "IFCREPRESENTATIONMAP", reason: "shared", users: [111n], userCount: 1 },
      name,
    );
    const done = model.removeProduct(100n);
    assert.equal(done.applied, true, name);
    assert.equal(model.size, before - 11, name);
    assert.deepEqual(model.danglingReferences(), [], name);

    throwsCode(() => model.removeProduct(20n), "still-referenced");
    throwsCode(() => model.removeProduct(66n), "still-referenced");
    throwsCode(() => model.removeProduct(61n), "wrong-entity-type");
    throwsCode(() => model.removeProduct(20n, { dryRun: "yes" }), "invalid-value");
    assert.deepEqual(model.removeProduct(20n, { rebasePlacements: true }).rebased, [131n], name);
    assert.equal(model.removeProduct(66n, { untypeOccurrences: true }).removed.length, 4, name);
  }
});

test("purge by class, then by default", () => {
  for (const name of CASCADES) {
    const model = cascade(name);
    const skipped = model.purge({ classes: ["IfcPropertySet"], dryRun: true });
    assert.deepEqual(skipped.removed, [], name);
    assert.equal(skipped.kept[0].reason, "protected", name);
    assert.deepEqual(
      model.purge({ classes: ["IfcPropertySet"], includeRoots: true }).removed.map((e) => e.id),
      [173n],
      name,
    );
    assert.deepEqual(model.purge().removed.map((e) => e.id), [170n, 171n, 172n, 174n], name);
  }
  throwsCode(() => cascade("cascade_ifc4.ifc").purge({ classes: ["IfcNoSuchThing"] }), "unsupported-schema");
});

// --- Copies and appends (#479) -----------------------------------------------

test("copyProduct copies what a product owns and joins what it shares", () => {
  for (const name of CASCADES) {
    const model = cascade(name);
    const before = model.size;
    const dry = model.copyProduct(20n, { dryRun: true });
    assert.equal(dry.applied, false, name);
    assert.equal(model.size, before, name);
    const done = model.copyProduct(20n);
    assert.equal(done.applied, true, name);
    assert.equal(done.copied.length, dry.copied.length, name);
    assert.equal(model.size, before + done.copied.length, name);
    assert.deepEqual(done.copied.find((c) => c.original === 20n).copy, done.copy, name);
    assert.ok(done.joined.includes(67n) && done.joined.includes(19n), name);
    assert.deepEqual(model.danglingReferences(), [], name);
    const bare = model.copyProduct(20n, { offset: [0, 5, 0], openings: false, container: false });
    assert.ok(bare.skipped.includes(91n) && bare.skipped.includes(19n), name);
    throwsCode(() => model.copyProduct(20n, { offset: [1, 0, 0], placement: 18n }), "invalid-value");
    throwsCode(() => model.copyProduct(61n), "wrong-entity-type");
    throwsCode(() => model.copyProduct(20n, { openings: "no" }), "invalid-value");
  }
});

test("copy operations run in a batch", () => {
  const model = cascade("cascade_ifc4.ifc");
  const result = model.author([
    { op: "copyProduct", product: 100n, fillings: false },
    { op: "copyEntity", entity: 26n, share: ["IfcProfileDef"] },
  ]);
  const solid = result.ids[1];
  assert.deepEqual(model.attributeByName(solid, "SweptArea"), { kind: "ref", id: 27n });
});

test("append merges, regenerates and refuses with stable codes", () => {
  const source = cascade("cascade_ifc4.ifc");
  const target = cascade("cascade_ifc4.ifc");
  throwsCode(() => target.append(source, [66n]), "invalid-value");
  const merged = target.append(source, [66n], { globalIds: "merge" });
  assert.deepEqual(merged.copied, []);
  assert.equal(merged.reused[0].copy, 66n);
  const report = target.append(source, [20n], { globalIds: "regenerate" });
  assert.ok(report.skipped.includes(19n));
  assert.ok(report.regenerated.length > 0);
  const bare = target.append(source, [111n], { globalIds: "regenerate", reuse: [] });
  assert.ok(!bare.reused.some((r) => r.original === 11n));
  throwsCode(() => target.append(source, [20n], { reuse: ["paint"] }), "invalid-value");
  throwsCode(() => cascade("cascade_ifc2x3.ifc").append(source, [111n], { globalIds: "regenerate" }), "unsupported-schema");
});

// --- Units (#469) -------------------------------------------------------------

const MILLIMETRES = new TextEncoder().encode(`ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('','',(''),(''),'','','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#2=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#3=IFCMONETARYUNIT('EUR');
#4=IFCUNITASSIGNMENT((#1,#2,#3));
#5=IFCPROJECT('0000000000000000000005',$,'P',$,$,$,$,(#6),#4);
#6=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,0.01,#7,$);
#7=IFCAXIS2PLACEMENT3D(#8,$,$);
#8=IFCCARTESIANPOINT((1000.,2500.,0.));
ENDSEC;
END-ISO-10303-21;
`);

test("convertUnit and formatLength, with stable refusal codes", () => {
  assert.equal(IfcModel.convertUnit(1, "foot", "MILLIMETRE"), 304.8);
  assert.equal(IfcModel.convertUnit(1500, "MILLI METRE", "METRE"), 1.5);
  throwsCode(() => IfcModel.convertUnit(1, "METRE", "SQUARE_METRE"), "type-mismatch");
  throwsCode(() => IfcModel.convertUnit(1, "furlong", "METRE"), "invalid-value");
  throwsCode(() => IfcModel.convertUnit(1, "degree Fahrenheit", "KELVIN"), "unsupported");
  assert.equal(IfcModel.formatLength(1250, "MILLIMETRE", { displayUnit: "METRE" }), "1.25");
  assert.equal(IfcModel.formatLength(66.5, "inch", { style: "inches", places: 2 }), '66 1/2"');
  throwsCode(() => IfcModel.formatLength(1, "METRE", { style: "roman" }), "invalid-value");
});

test("convertLengthUnit reports, applies and refuses", () => {
  const model = IfcModel.parse(MILLIMETRES);
  assert.equal(model.convertUnitValue(2, 1n, 1n), 2);
  throwsCode(() => model.convertUnitValue(1, 3n, 1n), "unsupported");
  throwsCode(() => model.convertUnitValue(1, 99n, 1n), "missing-entity");
  const dry = model.convertLengthUnit("METRE", { dryRun: true });
  assert.equal(dry.applied, false);
  assert.deepEqual(dry.removed, [1n]);
  const report = model.convertLengthUnit("METRE");
  assert.equal(report.applied, true);
  assert.equal(report.from, "MILLI METRE");
  assert.equal(report.lengthFactor, 0.001);
  assert.equal(report.areaFactor, 1);
  assert.deepEqual(
    report.converted.find((c) => c.entityType === "IFCCARTESIANPOINT"),
    { entityType: "IFCCARTESIANPOINT", attribute: "Coordinates", kind: "length", entities: 1, values: 3 },
  );
  assert.deepEqual(
    model.attribute(8n, 0).items.map((item) => item.value),
    [1, 2.5, 0],
  );
  throwsCode(() => model.convertLengthUnit("SQUARE_METRE"), "invalid-value");
  throwsCode(() => model.convertLengthUnit("METRE", { dryRun: "yes" }), "invalid-value");
});

// --- Selectors and values by path (#464) ------------------------------------

const SELECTOR_RELEASES = ["selector_ifc2x3.ifc", "selector_ifc4.ifc", "selector_ifc4x3.ifc"];
const selectorFixture = (name) => openFixture(path.join("synthetic-relations", name));

test("selectors select the same ids in every release", () => {
  assert.equal(IfcModel.selectorGrammarVersion(), "1.0");
  for (const name of SELECTOR_RELEASES) {
    const model = selectorFixture(name);
    assert.deepEqual(model.select("IfcWall, type=WT-200 + IfcDoor"), [17n, 18n, 28n], name);
    assert.deepEqual(model.select("Pset_WallCommon.IsExternal=TRUE"), [17n], name);
    assert.deepEqual(model.select('location="Level 1"'), [19n, 38n, 40n], name);
    assert.deepEqual(model.select("IfcWall", [17n, 28n]), [17n], name);
  }
  assert.equal(
    IfcModel.canonicalSelector(' IfcWall ,container = "Level 1" '),
    'IfcWall, location="Level 1"',
  );
});

test("a selector that does not parse names its span", () => {
  const model = selectorFixture("selector_ifc4.ifc");
  assert.throws(
    () => model.select("IfcWall, colour=red"),
    (error) => error.code === "invalid-selector" && error.span[0] === 9 && error.span[1] === 15,
  );
  throwsCode(() => model.select("IfcWal"), "invalid-selector");
  throwsCode(() => IfcModel.canonicalSelector(""), "invalid-selector");
});

test("values are read and written by path", () => {
  for (const name of SELECTOR_RELEASES) {
    const model = selectorFixture(name);
    assert.deepEqual(model.getValue(17n, "type.Name"), { kind: "text", value: "WT-200" }, name);
    assert.deepEqual(model.getValue(17n, "type"), { kind: "ref", id: 16n }, name);
    assert.deepEqual(
      model.getValue(16n, "occurrences.Name"),
      { kind: "list", items: [{ kind: "text", value: "Wall A" }, { kind: "text", value: "Wall B" }] },
      name,
    );
    const pset = model.getValue(17n, "Pset_WallCommon");
    assert.equal(pset.kind, "properties", name);
    assert.deepEqual(pset.entries[0], ["IsExternal", { kind: "bool", value: true }], name);

    model.setValue(17n, "type.Name", "WT-300");
    assert.deepEqual(model.getValue(18n, "type.Name"), { kind: "text", value: "WT-300" }, name);
    model.setValue(19n, "Custom_Notes.Note", {
      kind: "typed",
      type: "IFCLABEL",
      value: { kind: "text", value: "checked" },
    });
    model.setValue(19n, "Custom_Notes.Note", "rechecked");
    assert.deepEqual(
      model.getValue(19n, "Custom_Notes.Note"),
      { kind: "text", value: "rechecked" },
      name,
    );
    throwsCode(() => model.setValue(17n, "Name", 3), "type-mismatch");
    throwsCode(() => model.setValue(17n, "count", 3), "invalid-value");
  }
});

// --- Shape representations (#481) -------------------------------------------

/** Ops 0..=3, a 1.2 x 0.1 x 1.0 extrusion (op 3), over the cascade model. */
function extrusionOps() {
  const h = IfcModel.handle;
  return [
    { op: "create", type: "IfcCartesianPoint", attributes: { Coordinates: reals(0.6, 0.05) } },
    { op: "create", type: "IfcAxis2Placement2D", attributes: { Location: ref(h(0)) } },
    {
      op: "create",
      type: "IfcRectangleProfileDef",
      attributes: {
        ProfileType: token("AREA"),
        Position: ref(h(1)),
        XDim: { kind: "real", value: 1.2 },
        YDim: { kind: "real", value: 0.1 },
      },
    },
    {
      op: "create",
      type: "IfcExtrudedAreaSolid",
      attributes: {
        SweptArea: ref(h(2)),
        Position: ref(9n),
        ExtrudedDirection: ref(31n),
        Depth: { kind: "real", value: 1 },
      },
    },
  ];
}

test("shape representations: assemble, assign, copy, unassign and remove", () => {
  const h = IfcModel.handle;
  for (const name of CASCADES) {
    const model = cascade(name);
    const result = model.author([
      ...extrusionOps(),
      { op: "shapeRepresentation", context: 11n, items: [h(3)] },
      { op: "assignRepresentation", representation: h(4), to: 130n },
    ]);
    const representation = result.ids[4];
    assert.deepEqual(model.attributeByName(representation, "RepresentationType"), text("SweptSolid"), name);
    assert.deepEqual(model.attributeByName(130n, "Representation"), ref(result.ids[5]), name);

    const swap = model.author([
      { op: "copyRepresentation", representation: 25n },
      { op: "unassignRepresentation", representation: 25n, from: 20n },
      { op: "removeRepresentation", representation: 25n },
      { op: "assignRepresentation", representation: h(0), to: 20n },
    ]);
    assert.ok(swap.removed.includes(25n), name);
    const shape = model.attributeByName(20n, "Representation").id;
    assert.deepEqual(model.attributeByName(shape, "Representations"), { kind: "list", items: [ref(swap.ids[0])] }, name);

    if (model.schema === "IFC4") {
      // Another class for the wall (#637): its IfcWallType types no proxy.
      const reassign = (options) => ({
        op: "reassignClass",
        entity: 20n,
        type: "IfcBuildingElementProxy",
        attributes: { PredefinedType: { kind: "enum", value: "NOTDEFINED" } },
        ...options,
      });
      const other = IfcModel.parse(model.write());
      throwsCode(() => other.author([reassign({})]), "invalid-model");
      const fills = other.idsOfType("IfcRelFillsElement")[0];
      const done = other.author([
        reassign({ removeRelationships: true }),
        { op: "removeRelationship", relationship: fills },
      ]);
      assert.equal(done.ids[0], 20n);
      assert.equal(other.typeOf(20n), "IFCBUILDINGELEMENTPROXY");
      assert.ok(done.removed.includes(fills));
    }

    if (model.schema === "IFC4") {
      // Nesting, members, a survey point, placing and removing many (#491).
      const other = IfcModel.parse(model.write());
      const task = (name) => ({
        op: "create",
        type: "IfcTask",
        attributes: { Name: { kind: "text", value: name }, IsMilestone: { kind: "bool", value: false } },
      });
      // A quarter turn about Z at (10, 20, 3); the file is in metres.
      const matrix = [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 10, 20, 3, 1];
      const context = other.idsOfType("IfcGeometricRepresentationContext")[0];
      const { ids } = other.author([
        task("Whole"),
        task("A"),
        task("B"),
        { op: "nest", parent: h(0), parts: [h(1)] },
        { op: "nest", parent: h(0), parts: [h(2)], into: h(3) },
        { op: "reorderNesting", relationship: h(3), parts: [h(2), h(1)] },
        { op: "surveyPoint", context, location: [1, 2, 3], attributes: { Name: { kind: "text", value: "P1" } } },
        { op: "placeProduct", product: 40n, matrix },
      ]);
      assert.deepEqual(
        other.attributeByName(ids[3], "RelatedObjects"),
        { kind: "list", items: [ref(ids[2]), ref(ids[1])] },
      );
      assert.equal(other.typeOf(ids[6]), "IFCANNOTATION");
      const { transform } = other.productPlacements([40n])[0];
      transform.forEach((value, i) => assert.ok(Math.abs(value - matrix[i]) < 1e-9));
      throwsCode(() => other.author([{ op: "placeProduct", product: 40n, matrix: matrix.slice(4) }]), "invalid-value");
      const units = other.idsOfType("IfcUnitAssignment")[0];
      const second = {
        op: "create",
        type: "IfcSIUnit",
        attributes: { UnitType: { kind: "enum", value: "TIMEUNIT" }, Name: { kind: "enum", value: "SECOND" } },
      };
      assert.equal(other.author([second, { op: "addMembers", to: units, members: [h(0)] }]).ids[1], units);
      const remove = { op: "removeProducts", products: [20n, 40n] };
      throwsCode(() => other.author([remove]), "still-referenced");
      const { removed } = other.author([{ ...remove, rebasePlacements: true }]);
      assert.ok(removed.includes(20n) && removed.includes(40n));
    }

    // The door type's map is still mapped by the door.
    throwsCode(() => model.removeRepresentation(114n), "still-referenced");
    const before = model.size;
    const dry = model.removeRepresentation(105n, { dryRun: true });
    assert.equal(dry.applied, false, name);
    assert.deepEqual(dry.removed.map((e) => e.id), [104n, 105n, 106n, 107n, 108n], name);
    assert.equal(model.size, before, name);
    assert.equal(model.removeRepresentation(105n).applied, true, name);
    assert.equal(model.size, before - 5, name);

    throwsCode(
      () =>
        model.author([
          ...extrusionOps(),
          { op: "shapeRepresentation", context: 11n, items: [h(3)], representationType: "Brep" },
        ]),
      "invalid-value",
    );
    throwsCode(() => model.author([{ op: "assignRepresentation", representation: 45n, to: 130n }]), "invalid-model");
    assert.deepEqual(model.danglingReferences(), [], name);
  }
});

const SELECTORS = ["selector_ifc2x3.ifc", "selector_ifc4.ifc", "selector_ifc4x3.ifc"];

test("exportTable and importTable round-trip, plan, apply and refuse as data", () => {
  for (const name of SELECTORS) {
    const model = openFixture(path.join("synthetic-relations", name));
    const before = model.write();
    const csv = model.exportTable("IfcWall", ["Name", "type.Name"], { key: "id" });
    assert.ok(csv instanceof Uint8Array, name);
    const text = new TextDecoder().decode(csv);
    assert.ok(text.startsWith("id,Name,type.Name\r\n17,Wall A,WT-200\r\n"), text);
    const same = model.importTable(csv);
    assert.deepEqual(same, { applied: false, changes: [], refusals: [] }, name);
    assert.deepEqual(model.write(), before, name);

    const edited = new TextEncoder().encode(text.replace("17,Wall A,WT-200", "17,Wall A,WT-250"));
    const dry = model.importTable(edited, { dryRun: true });
    assert.deepEqual(
      dry.changes,
      [
        {
          row: 2,
          column: 3,
          key: "17",
          path: "type.Name",
          entity: 17n,
          targetEntity: 16n,
          target: "Name",
          before: "WT-200",
          after: "WT-250",
        },
      ],
      name,
    );
    assert.deepEqual(model.write(), before, name);
    assert.equal(model.importTable(edited).applied, true, name);
    assert.deepEqual(model.select("IfcWallType, Name=WT-250"), [16n], name);

    const refused = model.importTable(new TextEncoder().encode("id,Name,Name.\n17,X,\n99,Y,\n"));
    assert.equal(refused.applied, false, name);
    assert.deepEqual(
      refused.refusals.map((refusal) => [refusal.row, refusal.column, refusal.code]),
      [
        [1, 3, "invalid-header"],
        [3, 1, "unknown-key"],
      ],
      name,
    );
    assert.deepEqual(refused.refusals[0].span, [5, 5], name);
    throwsCode(() => model.exportTable("IfcWall", [], { format: "ods" }), "invalid-value");
    // The npm package leaves the XLSX reader and writer out.
    throwsCode(() => model.exportTable("IfcWall", [], { format: "xlsx" }), "feature-disabled");
  }
});

// --- validation with EXPRESS rules (#538) ------------------------------------

const LOOP_FILE = FILE.replace(
  "#5=IFCWALL",
  "#7=IFCCARTESIANPOINT((0.,0.,0.));\n#8=IFCCARTESIANPOINT((1.,0.));\n" +
    "#9=IFCCARTESIANPOINT((1.,1.,0.));\n#10=IFCPOLYLOOP((#7,#8,#9));\n#5=IFCWALL",
);

test("EXPRESS text that does not fit the model is refused with its own codes", () => {
  const model = parse();
  throwsCode(() => model.validateExpress("SCHEMA IFC2X3; END_SCHEMA;"), "express-mismatch");
  throwsCode(() => model.validateExpress("SCHEMA IFC4; END_SCHEMA;"), "express-mismatch");
  throwsCode(() => model.validateExpress("SCHEMA IFC4; ENTITY ; END_SCHEMA;"), "invalid-express");
  assert.equal(model.validate().indeterminate, 0);
});

test("the supplied EXPRESS rules decide what a plain validation leaves unsupported", () => {
  // references/ifc-spec is CC BY-ND and never committed: skip without it,
  // fail when the gate requires it.
  const spec = path.resolve(
    path.dirname(fileURLToPath(import.meta.url)),
    "../../../../references/ifc-spec/ifc4-add2-tc1/IFC4.exp",
  );
  if (!existsSync(spec)) {
    assert.ok(!process.env.IFC_SPEC_REQUIRED, `IFC_SPEC_REQUIRED is set but ${spec} was not found`);
    return;
  }
  const model = IfcModel.parse(new TextEncoder().encode(LOOP_FILE));
  const rule = "IfcPolyLoop.AllPointsSameDim";
  const severity = (report) => report.findings.find((f) => f.rule === rule)?.severity;
  assert.equal(severity(model.validate()), "unsupported");
  const report = model.validateExpress(readFileSync(spec, "utf8"));
  assert.equal(severity(report), "error");
  assert.equal(report.conformant, false);
  assert.equal(typeof report.indeterminate, "number");
});

// --- undo and redo (#465) ----------------------------------------------------

test("undo and redo restore the exact file, once a limit is set", () => {
  const model = parse();
  assert.deepEqual(model.history(), { limit: 0, undo: 0, redo: 0 });
  model.remove(2n);
  throwsCode(() => model.undo(), "history-empty");

  for (const bad of [-1, 1.5, NaN, Infinity, 2 ** 53]) {
    throwsCode(() => model.setHistoryLimit(bad), "invalid-value");
  }
  assert.equal(model.history().limit, 0);

  const fresh = parse();
  fresh.setHistoryLimit(4);
  const before = fresh.write();
  fresh.remove(2n);
  const after = fresh.write();
  assert.notDeepEqual(after, before);
  assert.deepEqual(fresh.history(), { limit: 4, undo: 1, redo: 0 });

  assert.deepEqual(fresh.undo(), { created: [2n], removed: [], modified: [], header: false });
  assert.deepEqual(fresh.write(), before);
  assert.deepEqual(fresh.history(), { limit: 4, undo: 0, redo: 1 });
  assert.deepEqual(fresh.redo().removed, [2n]);
  assert.deepEqual(fresh.write(), after);
  throwsCode(() => fresh.redo(), "history-empty");

  fresh.clearHistory();
  assert.deepEqual(fresh.history(), { limit: 4, undo: 0, redo: 0 });
});

test("a change reaches another copy as a patch (#708)", () => {
  // docs:snippet js-patch
  const before = IfcModel.parse(bytes);
  const model = IfcModel.parse(bytes);
  model.remove(2n);
  const patch = model.patchFrom(before); // Uint8Array: send this, not the file

  const copy = IfcModel.parse(bytes); // the receiver's
  copy.applyPatch(patch); // copy.write() equals model.write() now
  // docs:end
  assert.ok(patch instanceof Uint8Array);
  assert.deepEqual(copy.write(), model.write());
  assert.equal(before.size, model.size + 1, "the base is left alone");

  const other = parse();
  other.remove(3n);
  const written = other.write();
  throwsCode(() => other.applyPatch(patch), "patch-mismatch");
  throwsCode(() => other.applyPatch(model.patchFrom(before, true)), "patch-mismatch");
  throwsCode(() => other.applyPatch(new TextEncoder().encode("noise")), "parse");
  assert.deepEqual(other.write(), written);
});
