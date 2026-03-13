import { spawnSync, type SpawnSyncReturns } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { loadNearestEnvForModule } from "../../../packages/typedler/src/env.ts";
import { closeClient, ensureDemoSchema } from "../src/db.ts";

loadNearestEnvForModule(import.meta.url);

export const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
export const SAMPLE_ROOT = resolve(SCRIPT_DIR, "..");

export function buildEnv(): NodeJS.ProcessEnv {
  return {
    ...process.env,
    PGHOST: process.env.PGHOST ?? "127.0.0.1",
    PGPORT: process.env.PGPORT ?? "55432",
    PGUSER: process.env.PGUSER ?? "sql_lint",
    PGPASSWORD: process.env.PGPASSWORD ?? "sql_lint",
    PGDATABASE: process.env.PGDATABASE ?? "sql_lint",
    SQL_ANALYZER_DB_TIMEOUT_MS: process.env.SQL_ANALYZER_DB_TIMEOUT_MS ?? "1500",
    SQL_ANALYZER_DB_SEARCH_PATH:
      process.env.SQL_ANALYZER_DB_SEARCH_PATH ?? "oxlint_waddler_sample,public",
  };
}

export async function prepareSampleDatabase() {
  try {
    await ensureDemoSchema();
  } finally {
    await closeClient();
  }
}

export function run(command: string, args: string[], env: NodeJS.ProcessEnv) {
  const result = spawnSync(command, args, {
    cwd: SAMPLE_ROOT,
    encoding: "utf8",
    env,
  });

  if (result.status !== 0) {
    throw new Error(renderFailure(command, result));
  }

  return result;
}

function renderFailure(command: string, result: SpawnSyncReturns<string>) {
  return result.stderr.trim() || result.stdout.trim() || `failed to run ${command}`;
}
