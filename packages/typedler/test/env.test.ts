import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test } from "vitest";

import { loadNearestEnvForFilename, resetLoadedEnvStateForTests } from "../src/env.ts";
import { createCheckSqlRule } from "../src/index.ts";
import type { AnalyzeRequest } from "../src/types.ts";
import {
  createSourceCode,
  makeContext,
  makeExpressionStatement,
  makeIdentifier,
  makeProgram,
  makeTaggedTemplate,
  makeTemplateElement,
} from "./helpers.ts";

const createdDirectories: string[] = [];

afterEach(() => {
  delete process.env.TYPEDLER_ENV_NEAREST;
  delete process.env.TYPEDLER_ENV_ROOT_ONLY;
  delete process.env.TYPEDLER_ENV_OVERRIDE;
  delete process.env.TYPEDLER_ENV_PLUGIN;
  resetLoadedEnvStateForTests();

  for (const directory of createdDirectories.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

test.sequential("loadNearestEnvForFilename loads the closest ancestor .env", () => {
  const root = createTempProject();
  const packageRoot = join(root, "packages", "app");
  mkdirSync(join(packageRoot, "src"), { recursive: true });
  writeFileSync(join(root, ".env"), "TYPEDLER_ENV_ROOT_ONLY=outer\n", "utf8");
  writeFileSync(join(packageRoot, ".env"), "TYPEDLER_ENV_NEAREST=inner\n", "utf8");

  loadNearestEnvForFilename(join(packageRoot, "src", "example.ts"));

  assert.equal(process.env.TYPEDLER_ENV_NEAREST, "inner");
  assert.equal(process.env.TYPEDLER_ENV_ROOT_ONLY, undefined);
});

test.sequential("loadNearestEnvForFilename leaves explicit process env values untouched", () => {
  const root = createTempProject();
  mkdirSync(join(root, "src"), { recursive: true });
  writeFileSync(join(root, ".env"), "TYPEDLER_ENV_OVERRIDE=from_file\n", "utf8");
  process.env.TYPEDLER_ENV_OVERRIDE = "from_process";

  loadNearestEnvForFilename(join(root, "src", "example.ts"));

  assert.equal(process.env.TYPEDLER_ENV_OVERRIDE, "from_process");
});

test.sequential("rule loads nearest .env before invoking the bridge", () => {
  const root = createTempProject();
  mkdirSync(join(root, "src"), { recursive: true });
  writeFileSync(join(root, ".env"), "TYPEDLER_ENV_PLUGIN=loaded_for_bridge\n", "utf8");

  const { program, taggedTemplate, sourceCode } = createSimpleProgram();
  const requests: AnalyzeRequest[] = [];

  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      assert.equal(process.env.TYPEDLER_ENV_PLUGIN, "loaded_for_bridge");
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: join(root, "src", "example.ts"),
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
});

function createTempProject(): string {
  const directory = mkdtempSync(join(tmpdir(), "typedler-env-"));
  createdDirectories.push(directory);
  return directory;
}

function createSimpleProgram() {
  const source = "sql`select 1`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select 1", "select 1", [4, 12])],
    [],
    [0, 13],
    "sql`select 1`",
  );
  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 14])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  return { program, taggedTemplate, sourceCode };
}
