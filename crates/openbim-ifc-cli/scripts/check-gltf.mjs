// Validate every .glb and .gltf in a directory: node check-gltf.mjs <dir> <count>.
// Fails on an error or warning, and when it does not find <count> files.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import validator from "gltf-validator";

const [directory, expected] = process.argv.slice(2);
const files = readdirSync(directory).filter((name) => /\.(glb|gltf)$/.test(name));
if (files.length !== Number(expected)) {
  console.error(`check-gltf: ${files.length} files in ${directory}, expected ${expected}`);
  process.exit(1);
}
let failed = false;
for (const name of files) {
  const report = await validator.validateBytes(new Uint8Array(readFileSync(join(directory, name))));
  const { numErrors, numWarnings, messages } = report.issues;
  console.log(`${name}: ${numErrors} errors, ${numWarnings} warnings`);
  if (numErrors + numWarnings > 0) {
    failed = true;
    for (const message of messages) console.error(`  ${message.code} ${message.pointer}: ${message.message}`);
  }
}
process.exit(failed ? 1 : 0);
