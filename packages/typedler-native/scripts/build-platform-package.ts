import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  assertNoGlibcDependencies,
  buildTypedlerNapi,
  detectCurrentTarget,
  requireTarget,
  syncPlatformPackageManifests,
} from "./shared.ts";

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const PACKAGE_ROOT = resolve(SCRIPT_DIR, "..");
const REPO_ROOT = resolve(PACKAGE_ROOT, "../..");
const args = process.argv.slice(2);
const target = resolveTarget(args);
const profile: "debug" | "release" = args.includes("--debug") ? "debug" : "release";
const packageJson = JSON.parse(
  readFileSync(resolve(PACKAGE_ROOT, "package.json"), "utf8"),
) as { version: string };

syncPlatformPackageManifests(REPO_ROOT, packageJson.version);
const builtLibraryPath = buildTypedlerNapi(REPO_ROOT, target, profile);

if (target.libc?.includes("musl") === true) {
  assertNoGlibcDependencies(builtLibraryPath);
}

const publishDir = resolve(REPO_ROOT, "npm", target.npmDir);
const publishAddonPath = resolve(publishDir, target.addonFileName);
mkdirSync(publishDir, { recursive: true });
copyFileSync(builtLibraryPath, publishAddonPath);

const outputs = [publishAddonPath];
if (target.key === detectCurrentTarget().key) {
  const localAddonPath = resolve(PACKAGE_ROOT, target.addonFileName);
  copyFileSync(builtLibraryPath, localAddonPath);
  outputs.push(localAddonPath);
}

process.stdout.write(`${outputs.join("\n")}\n`);

function resolveTarget(args: string[]) {
  const targetIndex = args.indexOf("--target");
  if (targetIndex === -1) {
    return detectCurrentTarget();
  }

  const targetKey = args[targetIndex + 1];
  if (targetKey === undefined) {
    throw new Error("missing value for --target");
  }

  return requireTarget(targetKey);
}
