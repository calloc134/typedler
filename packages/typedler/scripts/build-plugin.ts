import { readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, extname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const PACKAGE_ROOT = resolve(SCRIPT_DIR, "..");
const REPO_ROOT = resolve(PACKAGE_ROOT, "../..");
const TSCONFIG_PATH = resolve(PACKAGE_ROOT, "tsconfig.json");
const DIST_DIR = resolve(PACKAGE_ROOT, "dist");

rmSync(DIST_DIR, { recursive: true, force: true });

const result = spawnSync("pnpm", ["exec", "tsc", "-p", TSCONFIG_PATH], {
  cwd: REPO_ROOT,
  encoding: "utf8",
});

if (result.status !== 0) {
  const detail = [result.stderr.trim(), result.stdout.trim()].filter(Boolean).join("\n");
  throw new Error(detail || "failed to build oxlint plugin");
}

for (const filePath of walkFiles(DIST_DIR)) {
  if (extname(filePath) !== ".js") {
    continue;
  }

  const emittedSource = readFileSync(filePath, "utf8");
  const normalizedSource = emittedSource.replaceAll(
    /(["'])(\.\.?\/[^"'?#]+)\.js\1/g,
    "$1$2.mjs$1",
  );
  const nextPath = filePath.slice(0, -3) + ".mjs";

  writeFileSync(filePath, normalizedSource, "utf8");
  renameSync(filePath, nextPath);
  process.stdout.write(`${relative(PACKAGE_ROOT, nextPath)}\n`);
}

function walkFiles(root: string): string[] {
  const files: string[] = [];

  for (const entry of readdirSync(root)) {
    const entryPath = join(root, entry);
    const stats = statSync(entryPath);

    if (stats.isDirectory()) {
      files.push(...walkFiles(entryPath));
      continue;
    }

    files.push(entryPath);
  }

  return files;
}
