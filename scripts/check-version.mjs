// The version lives in three files. A release must not go out with them disagreeing.
import { readFileSync } from "node:fs";

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), "utf8");
const versions = {
  "package.json": JSON.parse(read("package.json")).version,
  "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
  "Cargo.toml": read("Cargo.toml").match(/\[workspace\.package\]\s+version = "([^"]+)"/)?.[1],
};
if (new Set(Object.values(versions)).size !== 1) {
  console.error("Versions disagree:", versions);
  process.exit(1);
}
console.log(`Version ${versions["package.json"]} everywhere`);
