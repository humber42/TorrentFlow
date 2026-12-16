import { build } from "vite";
import { readFileSync } from "node:fs";

const inventory = readFileSync("licenses/THIRD_PARTY_NOTICES.txt", "utf8");
const covered = new Set(inventory.split("\n")
  .filter(line => line.startsWith("npm | ") && line.includes(" | frontend | "))
  .map(line => line.split(" | ")[1]));
const result = await build({build:{write:false},logLevel:"silent"});
const used = new Set(["tailwindcss"]); // imported from style.css
for (const chunk of [result].flat().flatMap(x => x.output)) {
  for (const path of Object.keys(chunk.modules ?? {})) {
    const parts = path.replaceAll("\\", "/").split("/node_modules/");
    if (parts.length < 2) continue;
    const tail = parts.at(-1);
    used.add(tail.split("/").slice(0, tail.startsWith("@") ? 2 : 1).join("/"));
  }
}
for (const name of used) {
  if (!covered.has(name)) throw Error("Faltan avisos para " + name);
}
console.log("Paquetes del frontend cubiertos", [...used].sort());
