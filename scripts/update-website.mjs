// Copies the finished installers into website/downloads and writes their names, version and SHA-256
// into the page and README.md. Run after building:  node scripts/update-website.mjs path/to/folder-with-installers
// After editing only the page, its style or scripts, run:  node scripts/update-website.mjs --stamp
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const stamp = (html) => html.replace(/(style\.css|site\.js|motion\.js)\?v=\w+/g, (_, f) => `${f}?v=${createHash("sha256").update(readFileSync(`website/${f}`)).digest("hex").slice(0, 8)}`);
if (process.argv[2] === "--stamp") {
  writeFileSync("website/index.html", stamp(readFileSync("website/index.html", "utf8")));
  process.exit(0);
}

const from = process.argv[2] ?? "release";
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const files = { windows: `ClipMorph_${version}_x64-setup.exe`, linux: `ClipMorph_${version}_amd64.deb`, source: `ClipMorph_${version}_source.tgz` };
const have = readdirSync(from);
const missing = Object.values(files).filter((f) => !have.includes(f));
if (missing.length) {
  console.error(`Not in ${from}: ${missing.join(", ")}`);
  process.exit(1);
}
mkdirSync("website/downloads", { recursive: true });
let page = readFileSync("website/index.html", "utf8");
for (const [name, file] of Object.entries(files)) {
  copyFileSync(join(from, file), join("website/downloads", file));
  const sum = createHash("sha256").update(readFileSync(join(from, file))).digest("hex");
  page = page.replaceAll(new RegExp(`(data-download="${name}" href=")[^"]*`, "g"), `$1downloads/${file}`)
    .replace(new RegExp(`(<article data-os="${name}">[\\s\\S]*?data-sum=")[^"]*`), `$1${sum}`);
  console.log(sum, file);
}
page = page.replace(/Version \d+\.\d+\.\d+/, `Version ${version}`);
// A changed stylesheet or script gets a new address, so browsers never mix an old one with a new page.
page = stamp(page);
writeFileSync("website/index.html", page);
const readme = readFileSync("README.md", "utf8");
writeFileSync("README.md", readme.replaceAll(/ClipMorph_\d+\.\d+\.\d+_/g, `ClipMorph_${version}_`));
