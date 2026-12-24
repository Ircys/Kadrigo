// Prints the licenses of the libraries inside kadrigo.exe, for THIRD-PARTY-LICENSES.txt.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const libraries = [...crates(), ...npmPackages()];
const texts = new Map();
for (const { name, license, by, folder } of libraries) {
  const files = readdirSync(folder, { withFileTypes: true }).filter((f) => f.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(f.name));
  const found = files.map((f) => readFileSync(join(folder, f.name), "utf8").replaceAll("\r\n", "\n").trim());
  // Many libraries share the same text, so it is printed once under all their names.
  for (const text of found.length ? found : [`License ${license}, by ${by}`]) texts.set(text, [...(texts.get(text) ?? []), name]);
}
const line = "=".repeat(80);
console.log(`
${line}

Libraries inside kadrigo.exe. Source code: https://crates.io/crates/NAME for Rust,
https://www.npmjs.com/package/NAME for JavaScript.

${libraries.map((l) => `${l.name}, ${l.license}`).join("\n")}
`);
for (const [text, names] of texts) console.log(`${line}\n${names.join(", ")}\n\n${text}\n`);

function crates() {
  const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"];
  const { packages, resolve } = JSON.parse(execFileSync("cargo", args, { maxBuffer: 1 << 28 }));
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const found = new Set();
  const visit = (id) => {
    if (found.has(id)) return;
    found.add(id);
    // Libraries used only by tests or while building do not end up in the app.
    for (const dep of nodes.get(id).deps) if (dep.dep_kinds.some((d) => d.kind === null)) visit(dep.pkg);
  };
  visit(packages.find((p) => p.name === "kadrigo").id);
  return packages
    .filter((p) => found.has(p.id) && p.source)
    .map((p) => ({ name: `${p.name} ${p.version}`, license: p.license, by: p.authors.join(", ") || p.repository, folder: dirname(p.manifest_path) }));
}

function npmPackages() {
  const { packages } = JSON.parse(readFileSync("package-lock.json", "utf8"));
  return Object.entries(packages)
    .filter(([path, p]) => path && !p.dev && !p.optional)
    .map(([path, p]) => ({ name: `${path.replace(/.*node_modules\//, "")} ${p.version}`, license: p.license, by: p.name, folder: path }));
}
