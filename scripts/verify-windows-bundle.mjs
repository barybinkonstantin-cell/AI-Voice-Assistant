import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const config = JSON.parse(
  await readFile(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);
const ico = await readFile(new URL("../src-tauri/icons/icon.ico", import.meta.url));

assert.equal(config.bundle.publisher, "Константин Барыбин");
assert.equal(config.bundle.windows.nsis.installerIcon, "icons/icon.ico");
assert.ok(config.bundle.icon.includes("icons/icon.ico"));
assert.deepEqual([...ico.subarray(0, 4)], [0, 0, 1, 0]);
assert.ok(ico.readUInt16LE(4) >= 6, "Windows icon must contain at least six sizes");

console.log("Windows bundle configuration is valid");
