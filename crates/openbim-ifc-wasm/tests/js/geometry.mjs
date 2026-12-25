// Geometry through the WASM binding (#328, #367): placements in every
// build, graphs and meshes in a build with the `graph` and `mesh` features,
// each refusal typed per product.
//
// Usage: IFC_WASM_PKG=<package-dir> node --test geometry.mjs
//
// With IFC_WASM_MESH=1 the package must be a `--features mesh,graph` build
// (the npm package's mesh entry, `<pkg>/mesh`, #369, #367) and the graph and
// mesh tests run, together with the browser example's scene code; without
// it, `productGeometry` and `productMeshes` must throw `feature-disabled`,
// as the default entry does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const pkg = path.resolve(process.env.IFC_WASM_PKG ?? "pkg");
const { IfcModel } = createRequire(import.meta.url)(
  path.join(pkg, "openbim_ifc_wasm.js"),
);
const mesh = process.env.IFC_WASM_MESH === "1";

const here = path.dirname(fileURLToPath(import.meta.url));
const FIXTURE = path.resolve(
  here,
  "../../../../test/fixtures/synthetic-bindings/binding_geometry.ifc",
);
const bytes = readFileSync(FIXTURE);
// Layered walls and slabs (#455): CavityWall (#36) is 5 m x 2.8 m.
const layered = readFileSync(
  path.resolve(here, "../../../../test/fixtures/synthetic-layers/material_layers.ifc"),
);

function near(actual, expected, what) {
  assert.equal(actual.length, expected.length, what);
  actual.forEach((value, i) =>
    assert.ok(Math.abs(value - expected[i]) < 1e-6, `${what}[${i}]: ${actual} != ${expected}`),
  );
}

test("every product with a shape is placed and its Body selected", () => {
  const console = { log() {}, warn() {} };
  // docs:snippet js-geometry-placements
  const model = IfcModel.parse(bytes);
  for (const product of model.productPlacements()) {
    if (product.refusal) {
      console.warn(product.id, product.refusal.code, product.refusal.message);
      continue;
    }
    // A column-major 4x4 in metres: three.js reads it with Matrix4.fromArray.
    const [x, y, z] = product.transform.slice(12, 15);
    const body = product.representation; // undefined for an axis-only product
    console.log(product.typeName, [x, y, z], body?.identifier, body?.representationType);
  }
  // docs:end
  const placements = model.productPlacements();
  assert.deepEqual(
    placements.map((p) => p.id),
    [36n, 46n, 53n, 65n],
  );
  const [wall, , axisOnly] = placements;
  assert.equal(wall.typeName, "IFCWALL");
  assert.equal(wall.globalId, "2nR5uK8Lw3eT6yH1aJ9sD0");
  near(
    wall.transform,
    [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 512002, 5403001, 3, 1],
    "wall transform",
  );
  assert.deepEqual(wall.representation, {
    id: 30n,
    identifier: "Body",
    representationType: "SweptSolid",
    context: 7n,
    contextType: "Model",
    contextIdentifier: "Body",
    targetView: "MODEL_VIEW",
  });
  assert.equal(wall.refusal, undefined);
  assert.equal(axisOnly.representation, undefined, "an Axis is not a body");
  assert.equal(axisOnly.refusal, undefined);
});

test("a selection takes bigint ids, and a missing one is a typed refusal", () => {
  const model = IfcModel.parse(bytes);
  const [text, missing] = model.productPlacements([65n, 9999n]);
  assert.equal(text.representation.id, 63n);
  assert.equal(missing.refusal.code, "missing-reference");
  assert.deepEqual(
    model.productPlacements(new BigUint64Array([36n])).map((p) => p.id),
    [36n],
  );
  assert.throws(
    () => model.productPlacements([36]),
    (error) => error.name === "IfcError" && error.code === "invalid-value",
  );
});

test("a broken placement chain is one record, not a thrown call", () => {
  const model = IfcModel.parse(
    new TextEncoder().encode(`ISO-10303-21;
HEADER;FILE_DESCRIPTION((''),'2;1');FILE_NAME('','',(''),(''),'','','');FILE_SCHEMA(('IFC4'));ENDSEC;
DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCAXIS2PLACEMENT3D(#1,$,$);
#3=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',());
#4=IFCPRODUCTDEFINITIONSHAPE($,$,(#3));
#20=IFCLOCALPLACEMENT(#21,#2);
#21=IFCLOCALPLACEMENT(#20,#2);
#22=IFCWALL('1YvctVUKr0kugbFTf53O9L',$,'cyclic',$,$,#20,#4,$,$);
#90=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#91=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);
#92=IFCUNITASSIGNMENT((#90,#91));
#93=IFCPROJECT('3YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,$,#92);
ENDSEC;
END-ISO-10303-21;
`),
  );
  const [cyclic] = model.productPlacements();
  assert.equal(cyclic.transform, undefined);
  assert.equal(cyclic.refusal.code, "budget-exceeded");
  assert.equal(cyclic.refusal.entity, 20n);
});

/**
 * Decode one CBOR item (RFC 8949) of the kinds the geometry wire format
 * writes: integers, text, arrays, maps, floats of every width, null and
 * booleans. Test-only, so the CBOR payload can be compared with the JSON.
 */
function decodeCbor(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let at = 0;
  const length = (info) => {
    if (info < 24) return info;
    const [width, read] = {
      24: [1, () => view.getUint8(at)],
      25: [2, () => view.getUint16(at)],
      26: [4, () => view.getUint32(at)],
      27: [8, () => Number(view.getBigUint64(at))],
    }[info];
    const value = read();
    at += width;
    return value;
  };
  const half = (bits) => {
    const exponent = (bits >> 10) & 0x1f;
    const fraction = bits & 0x3ff;
    const sign = bits & 0x8000 ? -1 : 1;
    if (exponent === 0) return sign * 2 ** -14 * (fraction / 1024);
    if (exponent === 31) return fraction ? NaN : sign * Infinity;
    return sign * 2 ** (exponent - 15) * (1 + fraction / 1024);
  };
  const item = () => {
    const head = view.getUint8(at++);
    const major = head >> 5;
    const info = head & 0x1f;
    if (major === 7) {
      if (info === 20) return false;
      if (info === 21) return true;
      if (info === 22) return null;
      const [width, read] = {
        25: [2, () => half(view.getUint16(at))],
        26: [4, () => view.getFloat32(at)],
        27: [8, () => view.getFloat64(at)],
      }[info];
      const value = read();
      at += width;
      return value;
    }
    const n = length(info);
    if (major === 0) return n;
    if (major === 1) return -1 - n;
    if (major === 3) {
      const text = new TextDecoder().decode(bytes.subarray(at, at + n));
      at += n;
      return text;
    }
    if (major === 4) return Array.from({ length: n }, item);
    if (major === 5) {
      const map = {};
      for (let i = 0; i < n; i++) map[item()] = item();
      return map;
    }
    throw new Error(`CBOR major type ${major} is not in the wire format`);
  };
  const value = item();
  assert.equal(at, bytes.length, "one item, no trailing bytes");
  return value;
}

if (!mesh) {
  test("graphs are opt-in: this build refuses them", () => {
    const model = IfcModel.parse(bytes);
    assert.throws(
      () => model.productGeometry(),
      (error) => error.name === "IfcError" && error.code === "feature-disabled",
    );
  });

  test("meshes are opt-in: this build refuses them", () => {
    const model = IfcModel.parse(bytes);
    assert.throws(
      () => model.productMeshes(),
      (error) => error.name === "IfcError" && error.code === "feature-disabled",
    );
  });

  test("measures are opt-in with the meshes: this build refuses them", () => {
    const model = IfcModel.parse(bytes);
    assert.throws(
      () => model.productMeasures(),
      (error) => error.name === "IfcError" && error.code === "feature-disabled",
    );
  });

  test("sections are opt-in with the meshes: this build refuses them", () => {
    const model = IfcModel.parse(bytes);
    assert.throws(
      () => model.productSections({ elevation: 1 }),
      (error) => error.name === "IfcError" && error.code === "feature-disabled",
    );
  });

  test("layers are opt-in with the meshes: this build refuses them", () => {
    const model = IfcModel.parse(layered);
    assert.throws(
      () => model.productLayerMeshes(),
      (error) => error.code === "feature-disabled",
    );
  });

  test("curves are opt-in with the meshes: this build refuses them", () => {
    const model = IfcModel.parse(bytes);
    assert.throws(
      () => model.productCurves(),
      (error) => error.name === "IfcError" && error.code === "feature-disabled",
    );
  });
} else {
  test("graphs come as Axiolid's wire format, per product", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    // docs:snippet js-geometry-graphs
    const model = IfcModel.parse(bytes);
    for (const product of model.productGeometry(undefined, "object")) {
      if (product.refusal) {
        console.log(product.id, product.refusal.code); // e.g. 65n "unsupported"
        continue;
      }
      if (!product.payload) continue; // no Body: an axis-only product
      // { format: "axiolid-geometry-graph", version: "1.0", graph }, exact,
      // in world coordinates (metres): hand it to your own kernel.
      const { format, version, graph } = product.payload;
      // The lowest wire version the content needs: "1.0"; "1.1" when a
      // station carries a seam-snapping window, "1.2" when a run's sections do,
      // "1.3" when an offset run continues to a basis end the kernel measures,
      // "1.4" when a polygonal bounded half-space clips, "1.5" when a graph holds a ruled surface (axiolid/kernel#402).
      console.log(product.typeName, format, version, Object.keys(graph.nodes.at(-1))[0]);
    }
    // docs:end
    // No station carries a seam window, so every payload is the lowest
    // version, "1.0" (axiolid/kernel#297).
    assert.deepEqual(log, [
      ["IFCWALL", "axiolid-geometry-graph", "1.0", "Instance"],
      ["IFCSLAB", "axiolid-geometry-graph", "1.0", "Instance"],
      [65n, "unsupported"],
    ]);

    const graphs = model.productGeometry();
    assert.deepEqual(
      graphs.map((g) => [g.id, g.encoding, typeof g.payload]),
      [
        [36n, "json", "string"],
        [46n, "json", "string"],
        [53n, "json", "undefined"],
        [65n, "json", "undefined"],
      ],
    );
    const [wall, , axisOnly, text] = graphs;
    assert.equal(wall.payloadSize, new TextEncoder().encode(wall.payload).length);
    const envelope = JSON.parse(wall.payload);
    assert.equal(envelope.format, "axiolid-geometry-graph");
    assert.equal(envelope.version, "1.0");
    assert.deepEqual(envelope.graph.roots, [envelope.graph.nodes.length - 1]);
    // The extrusion: 4 m by 0.2 m, 2.8 m deep, placed 5,403 km out in f64.
    const [, extrusion, instance] = envelope.graph.nodes;
    assert.equal(extrusion.SolidOperation.Extrusion.profile, 0);
    assert.ok(Math.abs(extrusion.SolidOperation.Extrusion.depth - 2.8) < 1e-12);
    assert.deepEqual(instance.Instance.transform.slice(9), [512002, 5403001, 3]);
    near(wall.transform, model.productPlacements([36n])[0].transform, "one placement");
    assert.equal(axisOnly.refusal, undefined, "no Body is not a failure");
    assert.equal(axisOnly.payloadSize, 0);
    assert.equal(text.refusal.code, "unsupported");
    assert.equal(text.refusal.entity, 62n);
    assert.equal(text.transform, undefined);
  });

  test("the CBOR payload decodes to the JSON payload's envelope", () => {
    const model = IfcModel.parse(bytes);
    const json = model.productGeometry([36n, 46n]);
    const cbor = model.productGeometry(new BigUint64Array([36n, 46n]), "cbor");
    for (const [i, record] of cbor.entries()) {
      assert.equal(record.encoding, "cbor");
      assert.ok(record.payload instanceof Uint8Array);
      assert.equal(record.payloadSize, record.payload.length);
      assert.ok(record.payload.length < json[i].payloadSize, "CBOR is smaller");
      assert.deepEqual(decodeCbor(record.payload), JSON.parse(json[i].payload));
    }
    assert.throws(
      () => model.productGeometry(undefined, "xml"),
      (error) => error.name === "IfcError" && error.code === "invalid-value",
    );
  });

  test("a payload with a seam window is wire format 1.1, a windowed run 1.2, a run to the basis end 1.3", () => {
    // Stations along offsets whose length is a quadrature (#423): RAIL_NEAR
    // (#188) and RAIL_EDGE (#199) carry a seam window on a station, so
    // their payloads are 1.1, the lowest version that holds one
    // (axiolid/kernel#297); DECK (#264) and SURFACE (#296) carry windows on
    // the sections of a run (#429), so theirs are 1.2; GUTTER (#337), a tube
    // along an offset run continued to its basis's ends (#433), is 1.3.
    const model = IfcModel.parse(
      readFileSync(
        path.resolve(
          here,
          "../../../../test/fixtures/synthetic-lowering/station_offset_bases_ifc4x3.ifc",
        ),
      ),
    );
    const products = model.productGeometry([188n, 199n, 264n, 296n, 337n]);
    assert.deepEqual(
      products.map((p) => p.id),
      [188n, 199n, 264n, 296n, 337n],
    );
    const versions = ["1.1", "1.1", "1.2", "1.2", "1.3"];
    for (const [i, product] of products.entries()) {
      assert.equal(product.refusal, undefined);
      assert.equal(JSON.parse(product.payload).version, versions[i]);
      assert.ok(product.payload.includes('"seam_window"'), product.payload);
      assert.equal(product.payload.includes('"basis_end"'), i === 4);
    }
  });

  test("a polygonal bounded clip is wire format 1.4", () => {
    // Each clip of the gable wall is a half-space bounded along its
    // Position's Z (#515, axiolid/kernel#321).
    const model = IfcModel.parse(
      readFileSync(
        path.resolve(
          here,
          "../../../../test/fixtures/synthetic-compile/gable_wall_polygonal_clip_ifc4.ifc",
        ),
      ),
    );
    const [wall] = model.productGeometry([9031n]);
    assert.equal(wall.refusal, undefined);
    assert.equal(JSON.parse(wall.payload).version, "1.4");
    assert.ok(wall.payload.includes('"BoundedHalfSpaceAlongZ"'), wall.payload);
  });

  test("meshes come as typed arrays relative to each product", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    // docs:snippet js-geometry-meshes
    const model = IfcModel.parse(bytes);
    for (const mesh of model.productMeshes()) {
      if (mesh.refusal) {
        console.log(mesh.id, mesh.refusal.code); // e.g. 65n "unsupported"
        continue;
      }
      // positions: Float32Array, x y z per vertex in metres relative to
      // mesh.transform; indices: Uint32Array, three per triangle.
      console.log(mesh.typeName, mesh.positions.length / 3, mesh.indices.length / 3);
    }
    // docs:end
    assert.deepEqual(log, [
      ["IFCWALL", log[0][1], log[0][2]],
      ["IFCSLAB", log[1][1], log[1][2]],
      ["IFCBUILDINGELEMENTPROXY", 0, 0],
      [65n, "unsupported"],
    ]);
    const [wall] = model.productMeshes([36n]);
    assert.ok(wall.positions instanceof Float32Array);
    assert.ok(wall.indices instanceof Uint32Array);
    assert.equal(wall.vertexCount * 3, wall.positions.length);
    assert.equal(wall.triangleCount * 3, wall.indices.length);
    assert.ok(wall.triangleCount >= 12);
    const max = [0, 1, 2].map((axis) =>
      Math.max(...wall.positions.filter((_, i) => i % 3 === axis)),
    );
    near(max, [2, 0.1, 2.8], "wall extent, local metres");
    near(wall.transform, model.productPlacements([36n])[0].transform, "one placement");
  });

  test("measures are metres with their source (#470)", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    // docs:snippet js-geometry-measures
    const model = IfcModel.parse(bytes);
    for (const product of model.productMeasures()) {
      if (product.volume === undefined) continue; // no solid, or refused
      // source: "exact" from the boundary itself, or "tessellated" with the
      // certified deviation of its triangles in metres.
      const { value, source } = product.volume;
      console.log(product.id, `${value.toFixed(3)} m³`, source);
    }
    // Less the openings that void it.
    const [wall] = model.productMeasures([36n], true);
    console.log(`${wall.footprintArea.value.toFixed(3)} m² seen from above`);
    // docs:end
    assert.deepEqual(log[0], [36n, "2.240 m³", "exact"]);
    assert.deepEqual(log.at(-1), ["0.800 m² seen from above"]);
    assert.deepEqual([wall.openings, wall.refusal, wall.undeclaredVolume], [[], undefined, undefined]);
    assert.equal(wall.boundsMin.length, 3);
    near([wall.boundsMax[2] - wall.boundsMin[2]], [2.8], "height");
  });

  test("a plan is a horizontal cut (#818)", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    // docs:snippet js-geometry-sections
    const model = IfcModel.parse(bytes);
    // A floor plan: every Body, less its openings, cut 1 m above the floor.
    const floor = 3;
    for (const product of model.productSections({ elevation: floor + 1 }, undefined, true)) {
      for (const { item, outer, holes } of product.regions) {
        // Rings of [x, y] in metres; `item` leads to the style or material.
        console.log(product.typeName, item, outer.length, holes.length);
      }
    }
    // A cross-section looks along any other normal.
    const [wall] = model.productSections(
      { origin: [512002, 5403001, 3], normal: [1, 0, 0], xAxis: [0, 1, 0] },
      [36n],
    );
    // docs:end
    assert.equal(log[0][0], "IFCWALL");
    assert.deepEqual(log[0].slice(2), [4, 0]);
    assert.deepEqual([wall.id, wall.refusal, wall.undeclared], [36n, undefined, []]);
    for (const plane of [
      { origin: [0, 0, 0], normal: [0, 0, 1], xAxis: [0, 0, 1] },
      { origin: [0, 0], normal: [0, 0, 1], xAxis: [1, 0, 0] },
      { elevation: "1" },
      { elevation: Number.NaN },
    ]) {
      assert.throws(
        () => model.productSections(plane),
        (error) => error.code === "invalid-value",
      );
    }
  });

  test("a layered wall has a range per material layer (#700)", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    const bytes = layered;
    // docs:snippet js-geometry-layers
    const model = IfcModel.parse(bytes);
    for (const product of model.productLayerMeshes()) {
      if (product.refusal) continue; // refusedLayer when one layer is why
      // One positions and one indices array per product. In three.js:
      // geometry.addGroup(layer.firstIndex, layer.indexCount, materialIndex)
      for (const layer of product.layers) {
        console.log(product.id, layer.material, layer.thickness, layer.indexCount / 3);
      }
    }
    // docs:end
    const rows = log.filter(([id]) => id === 36n);
    assert.deepEqual(rows.map((row) => row[1]), [10n, 12n, undefined, 10n]);
    near(rows.map((row) => row[2]), [0.115, 0.1, 0.04, 0.115], "thickness");

    const opening = `#1000=IFCOPENINGELEMENT('2YvctVUKr0kugbFTf53O01',$,'Opening',$,$,#1001,#1004,$,.OPENING.);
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
`;
    const text = layered.toString("utf8").replace("ENDSEC;\nEND-ISO", () => `${opening}ENDSEC;\nEND-ISO`);
    const voided = IfcModel.parse(Buffer.from(text));
    for (const [net, area] of [[false, 14], [true, 14 - 2.1]]) {
      const [wall] = voided.productLayerMeshes([36n], net);
      assert.ok(wall.positions instanceof Float32Array && wall.indices instanceof Uint32Array);
      assert.deepEqual(wall.openings, net ? [1000n] : []);
      for (const layer of wall.layers) {
        let volume = 0;
        const at = (k) => wall.positions.subarray(3 * wall.indices[k], 3 * wall.indices[k] + 3);
        for (let k = layer.firstIndex; k < layer.firstIndex + layer.indexCount; k += 3) {
          const [a, b, c] = [at(k), at(k + 1), at(k + 2)];
          volume += a[0] * (b[1] * c[2] - b[2] * c[1]);
          volume -= a[1] * (b[0] * c[2] - b[2] * c[0]);
          volume += a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
        assert.ok(Math.abs(volume / 6 - area * layer.thickness) < 1e-4, `${volume / 6}`);
      }
    }
    assert.throws(
      () => voided.productLayerMeshes(undefined, false, true),
      (error) => error.code === "invalid-value",
    );
  });

  test("axis curves come as polylines relative to each product (#458)", () => {
    const log = [];
    const console = { log: (...args) => log.push(args) };
    // docs:snippet js-geometry-curves
    const model = IfcModel.parse(bytes);
    for (const product of model.productCurves(undefined, "Axis")) {
      for (const line of product.polylines) {
        // positions: Float32Array, x y z per vertex in metres relative to
        // product.transform; this curve is a slice of them.
        const xyz = product.positions.subarray(
          3 * line.firstVertex,
          3 * (line.firstVertex + line.vertexCount),
        );
        console.log(product.id, xyz.length / 3, line.closed, line.chordBound);
      }
    }
    // docs:end
    assert.deepEqual(log, [
      [36n, 2, false, 0],
      [53n, 2, false, 0],
    ]);
    const [wall, slab] = model.productCurves(undefined, "Axis");
    assert.ok(wall.positions instanceof Float32Array);
    assert.equal(wall.vertexCount * 3, wall.positions.length);
    near(Array.from(wall.positions), [-2, 0, 0, 2, 0, 0], "axis, local metres");
    assert.equal(wall.polylines[0].curve, 33n);
    assert.equal(wall.polylines[0].chordRequested, 0.001);
    near(wall.transform, model.productPlacements([36n])[0].transform, "one placement");
    assert.deepEqual([slab.polylines, slab.refusal], [[], undefined]);
    // "Plan", the default, picks the same Axis.
    near(Array.from(model.productCurves([36n])[0].positions), Array.from(wall.positions), "Plan");
    assert.throws(
      () => model.productCurves(undefined, "Centreline"),
      (error) => error.name === "IfcError" && error.code === "invalid-value",
    );
  });

  test("meshes come from the contexts asked for (#457)", () => {
    const model = IfcModel.parse(bytes);
    const triangles = (contexts) =>
      model.productMeshes([36n], undefined, contexts)[0].triangleCount;
    assert.equal(triangles(["Plan", "Model"]), triangles(undefined));
    assert.equal(triangles(["Plan"]), 0);
    for (const slip of [["/"], "Model", [1]]) {
      assert.throws(
        () => triangles(slip),
        (error) => error.name === "IfcError" && error.code === "invalid-value",
      );
    }
  });

  test("meshes report their closure and select a representation (#458)", () => {
    const model = IfcModel.parse(bytes);
    assert.deepEqual(
      model.productMeshes().map((mesh) => mesh.closure),
      ["solid", "solid", "unknown", "unknown"],
    );
    for (const mesh of model.productMeshes(undefined, "Axis")) {
      assert.deepEqual([mesh.indices.length, mesh.refusal], [0, undefined]);
    }
  });

  test("a material set that agrees on a colour names its materials (#603)", () => {
    const fixture = path.resolve(
      here,
      "../../../../test/fixtures/synthetic-colour/material_colour.ifc",
    );
    const twin =
      "#900=IFCMATERIAL('Red twin',$,$);\n" +
      "#901=IFCSTYLEDITEM($,(#27),$);\n" +
      "#902=IFCSTYLEDREPRESENTATION(#6,'Style','Material',(#901));\n" +
      "#903=IFCMATERIALDEFINITIONREPRESENTATION($,$,(#902),#900);\n";
    const text = readFileSync(fixture, "utf8")
      .replace("#127=IFCMATERIALLAYER(#31,", "#127=IFCMATERIALLAYER(#900,")
      .replace("ENDSEC;\nEND-ISO", `${twin}ENDSEC;\nEND-ISO`);
    const [material, multi] = IfcModel.parse(new TextEncoder().encode(text)).productMeshes([
      58n,
      125n,
    ]);
    assert.equal(material.colour.source, "material");
    assert.deepEqual(material.colour.sourceMaterials, []);
    assert.equal(multi.colour.source, "materialSet");
    assert.equal(multi.colour.sourceMaterials.length, 2);
    assert.equal(typeof multi.colour.sourceMaterials[0], "bigint");
    assert.equal(multi.colourRefusal, undefined);
  });

  test("meshes carry the item, layer or material colour (#449)", () => {
    const colours = IfcModel.parse(
      readFileSync(
        path.resolve(here, "../../../../test/fixtures/synthetic-colour/material_colour.ifc"),
      ),
    );
    // MATERIAL, ITEM_OVER_MATERIAL, LAYER_OVER_MATERIAL, MULTI_LAYER
    const [material, item, layer, multi] = colours.productMeshes([58n, 89n, 107n, 125n]);
    assert.deepEqual(
      [material.colour.red, material.colour.green, material.colour.blue],
      [0.8, 0.1, 0.1],
    );
    assert.equal(material.colour.transparency, 0.25);
    assert.equal(material.colour.source, "material");
    assert.equal(typeof material.colour.sourceEntity, "bigint");
    assert.equal(material.colourRefusal, undefined);
    assert.equal(item.colour.source, "item");
    assert.equal(item.colour.blue, 0.9);
    assert.equal(layer.colour.source, "layer");
    assert.equal(multi.colour, undefined);
    assert.equal(multi.colourRefusal.code, "ambiguous");
    assert.ok(multi.indices.length > 0, "the colour never refuses the mesh");
    for (const product of IfcModel.parse(bytes).productMeshes()) {
      assert.equal(product.colour, undefined, "the binding fixture states no colour");
    }
  });

  test("the browser example's scene fits every mesh in view", async () => {
    const { buildScene } = await import("../../examples/viewer/scene.mjs");
    const scene = buildScene(IfcModel.parse(bytes).productMeshes());
    assert.equal(scene.drawn.length, 2, "wall and slab");
    assert.deepEqual(
      scene.refused.map((r) => [r.id, r.code]),
      [[65n, "unsupported"]],
    );
    // The scene origin absorbs the 5,403 km offset in f64; what reaches
    // the GPU is within metres of zero.
    for (const item of scene.drawn) {
      assert.ok(item.matrix instanceof Float32Array);
      assert.ok(Math.abs(item.matrix[12]) < 100 && Math.abs(item.matrix[13]) < 100);
    }
    assert.ok(scene.radius > 2 && scene.radius < 20, `radius ${scene.radius}`);
  });
}
