import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const config = JSON.parse(
  await readFile(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);
const ico = await readFile(new URL("../src-tauri/icons/icon.ico", import.meta.url));
const windowsWorkflow = await readFile(
  new URL("../.github/workflows/windows-release.yml", import.meta.url),
  "utf8",
);
const cargoManifest = await readFile(
  new URL("../src-tauri/Cargo.toml", import.meta.url),
  "utf8",
);

assert.equal(config.bundle.publisher, "Константин Барыбин");
assert.equal(config.bundle.windows.nsis.installerIcon, "icons/icon.ico");
assert.ok(config.bundle.icon.includes("icons/icon.ico"));
assert.deepEqual([...ico.subarray(0, 4)], [0, 0, 1, 0]);
assert.ok(ico.readUInt16LE(4) >= 6, "Windows icon must contain at least six sizes");
assert.match(windowsWorkflow, /GGML_NATIVE:\s*["']OFF["']/);
assert.match(windowsWorkflow, /GGML_AVX:\s*["']ON["']/);
assert.match(windowsWorkflow, /GGML_AVX2:\s*["']OFF["']/);
assert.match(windowsWorkflow, /GGML_BMI2:\s*["']OFF["']/);
assert.match(windowsWorkflow, /cargo clean -p whisper-rs-sys/);
assert.match(cargoManifest, /target_os = "windows"[\s\S]*whisper-rs[\s\S]*"vulkan"/);
assert.match(windowsWorkflow, /Vulkan SDK/i);
assert.match(windowsWorkflow, /VULKAN_SDK/);
assert.match(
  windowsWorkflow,
  /ilammy\/msvc-dev-cmd@v1/,
  "Windows Vulkan build must expose the MSVC compiler to nested CMake projects",
);
assert.match(
  windowsWorkflow,
  /CMAKE_GENERATOR:\s*["']Ninja["']/,
  "Windows Vulkan build must use one compiler-aware generator for nested CMake projects",
);
assert.match(
  windowsWorkflow,
  /CARGO_TARGET_DIR:\s*["']D:\\\\t["']/,
  "Windows Vulkan build must use a short target path for nested CMake files",
);

console.log("Windows bundle configuration is valid");
