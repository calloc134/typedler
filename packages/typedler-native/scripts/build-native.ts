import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { buildTypedlerNapi, detectCurrentTarget } from "./shared.ts";

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const PACKAGE_ROOT = resolve(SCRIPT_DIR, "..");
const REPO_ROOT = resolve(PACKAGE_ROOT, "../..");
const envProfile = process.env.TYPEDLER_NAPI_PROFILE ?? process.env.SQL_ANALYZER_NAPI_PROFILE;
const profile: "debug" | "release" = process.argv.includes("--release")
  ? "release"
  : envProfile === "release"
    ? "release"
    : "debug";
const currentTarget = detectCurrentTarget();
const sourceLibraryPath = buildTypedlerNapi(REPO_ROOT, currentTarget, profile);
const outputPath = resolve(PACKAGE_ROOT, currentTarget.addonFileName);

mkdirSync(PACKAGE_ROOT, { recursive: true });
copyFileSync(sourceLibraryPath, outputPath);
process.stdout.write(`${outputPath}\n`);
