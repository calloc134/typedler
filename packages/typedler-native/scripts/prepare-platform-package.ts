import { copyFileSync, existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { detectCurrentTarget, syncPlatformPackageManifests } from "./shared.ts";

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const PACKAGE_ROOT = resolve(SCRIPT_DIR, "..");
const REPO_ROOT = resolve(PACKAGE_ROOT, "../..");
const packageJson = JSON.parse(
  readFileSync(resolve(PACKAGE_ROOT, "package.json"), "utf8"),
) as { version: string };

syncPlatformPackageManifests(REPO_ROOT, packageJson.version);

const currentTarget = detectCurrentTarget();
const sourceAddonPath = resolve(PACKAGE_ROOT, currentTarget.addonFileName);
if (!existsSync(sourceAddonPath)) {
  throw new Error(
    `missing local addon ${sourceAddonPath}. Run pnpm --dir packages/typedler-native build:debug first.`,
  );
}

copyFileSync(
  sourceAddonPath,
  resolve(REPO_ROOT, "npm", currentTarget.npmDir, currentTarget.addonFileName),
);
