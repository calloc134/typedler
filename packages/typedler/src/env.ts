import { existsSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

let loadedEnvPath: string | null = null;

export function loadNearestEnvForFilename(filename: string): void {
  maybeLoadNearestEnv(resolveSearchDirectory(filename));
}

export function loadNearestEnvForModule(moduleUrl: string): void {
  maybeLoadNearestEnv(dirname(fileURLToPath(moduleUrl)));
}

export function resetLoadedEnvStateForTests(): void {
  loadedEnvPath = null;
}

function maybeLoadNearestEnv(startDirectory: string): void {
  if (loadedEnvPath !== null) {
    return;
  }

  const envPath = findNearestEnvFile(startDirectory);
  if (envPath === null) {
    return;
  }

  process.loadEnvFile(envPath);
  loadedEnvPath = envPath;
}

function resolveSearchDirectory(filename: string): string {
  if (filename.length === 0 || filename.startsWith("<")) {
    return process.cwd();
  }

  const resolvedPath = isAbsolute(filename) ? filename : resolve(process.cwd(), filename);
  return dirname(resolvedPath);
}

function findNearestEnvFile(startDirectory: string): string | null {
  let currentDirectory = startDirectory;

  while (true) {
    const candidate = join(currentDirectory, ".env");
    if (existsSync(candidate)) {
      return candidate;
    }

    const parentDirectory = dirname(currentDirectory);
    if (parentDirectory === currentDirectory) {
      return null;
    }

    currentDirectory = parentDirectory;
  }
}
