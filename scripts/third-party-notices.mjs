// Écrit THIRD_PARTY_NOTICES.txt à partir des dépendances verrouillées qui sont livrées.
//   node scripts/third-party-notices.mjs          réécrit le fichier
//   node scripts/third-party-notices.mjs --check  échoue s'il n'est plus à jour
// Prérequis : cargo dans le PATH et `npm ci` fait dans apps/bureau-mobile.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const web = join(root, "apps/bureau-mobile");
const target = join(root, "THIRD_PARTY_NOTICES.txt");
const LICENSE_FILE = /^(licen[cs]e|copying|notice|copyright)/i;

const clean = (text) => text.replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").trim();
const read = (folder) =>
  existsSync(folder)
    ? readdirSync(folder)
        .filter((n) => LICENSE_FILE.test(n) && statSync(join(folder, n)).isFile())
        .sort()
        .map((n) => clean(readFileSync(join(folder, n), "utf8")))
    : [];

const components = new Map();
const add = (name, license, source, texts) =>
  components.set(name, { name, license: license || "non précisée", source: source || "", texts });

// Rust : dépendances normales de l'application, pour les deux systèmes publiés.
for (const platform of ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]) {
  const meta = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", platform], {
      cwd: root,
      maxBuffer: 1 << 28,
    }),
  );
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const queue = [meta.packages.find((p) => p.name === "opportunex-app").id];
  const seen = new Set(queue);
  while (queue.length) {
    for (const dep of nodes.get(queue.pop()).deps) {
      // openssl-src n'est qu'une dépendance de construction, mais son code est livré.
      const shipped = dep.dep_kinds.some((k) => k.kind === null) || packages.get(dep.pkg).name === "openssl-src";
      if (shipped && !seen.has(dep.pkg)) {
        seen.add(dep.pkg);
        queue.push(dep.pkg);
      }
    }
  }
  for (const id of seen) {
    const p = packages.get(id);
    if (!p.source) continue; // nos propres paquets
    const folder = dirname(p.manifest_path);
    // Sources C embarquées : leur licence est dans un sous-dossier.
    const bundled = ["sqlcipher", "openssl"].flatMap((sub) => read(join(folder, sub)));
    add(`${p.name} ${p.version}`, p.license, p.repository, [...read(folder), ...bundled]);
  }
}

// JavaScript : ce qui n'est ni réservé au développement ni un binaire propre à un système.
const lock = JSON.parse(readFileSync(join(web, "package-lock.json"), "utf8"));
for (const [path, entry] of Object.entries(lock.packages)) {
  if (!path || entry.dev || entry.optional || entry.devOptional) continue;
  const name = path.slice(path.lastIndexOf("node_modules/") + 13);
  if (!existsSync(join(web, path))) throw new Error(`${path} absent : lancez npm ci`);
  add(`${name} ${entry.version} (npm)`, entry.license, "", read(join(web, path)));
}

// Polices embarquées.
for (const file of readdirSync(join(web, "public/fonts")).sort()) {
  if (file.endsWith("-OFL.txt")) {
    add(`Police ${file.replace("-OFL.txt", "")}`, "OFL-1.1", "", [clean(readFileSync(join(web, "public/fonts", file), "utf8"))]);
  }
}

const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const list = [...components.values()].sort((a, b) => order(a.name, b.name));
const texts = new Map();
for (const c of list) {
  for (const text of c.texts) texts.set(text, [...(texts.get(text) ?? []), c.name]);
}
const rule = "=".repeat(72);
const out = [
  "Opportunex — composants tiers / third-party notices",
  "Fichier généré par scripts/third-party-notices.mjs ; ne pas le modifier à la main.",
  "",
  `Composants (${list.length}) :`,
  ...list.map((c) => `- ${c.name} — ${c.license}${c.source ? ` — ${c.source}` : ""}${c.texts.length ? "" : " — texte de licence non fourni par le paquet"}`),
  ...[...texts].flatMap(([text, names]) => ["", rule, names.join(", "), rule, "", text]),
  "",
].join("\n");

if (process.argv.includes("--check")) {
  const current = existsSync(target) ? readFileSync(target, "utf8").replace(/\r\n/g, "\n") : "";
  if (current !== out) {
    console.error("THIRD_PARTY_NOTICES.txt n'est plus à jour : node scripts/third-party-notices.mjs");
    process.exit(1);
  }
  console.log(`à jour : ${list.length} composants`);
} else {
  writeFileSync(target, out);
  const missing = list.filter((c) => !c.texts.length);
  console.log(`${list.length} composants, ${texts.size} textes, ${missing.length} sans texte : ${missing.map((c) => c.name).join(", ")}`);
  console.log("licences :", [...new Set(list.map((c) => c.license))].sort().join(" | "));
}
