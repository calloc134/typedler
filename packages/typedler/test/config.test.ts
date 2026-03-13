import { test } from "vitest";
import assert from "node:assert/strict";

import { normalizeRuleOptions } from "../src/config.ts";

test("rule config defaults to packaged native loading", () => {
  const config = normalizeRuleOptions([]);

  assert.equal(config.bridge.addonPath, undefined);
  assert.deepEqual(config.targets, [
    {
      kind: "tag",
      name: "sql",
      host: "waddler",
      runtimeProfile: "postgres_js_default",
    },
  ]);
});

test("rule config derives and validates runtime profiles per host", () => {
  const postgresJsConfig = normalizeRuleOptions([
    { targets: [{ tag: "sql", host: "postgres_js" }] },
  ]);
  assert.equal(postgresJsConfig.targets[0]?.runtimeProfile, "postgres_js_default");

  assert.throws(
    () =>
      normalizeRuleOptions([
        {
          targets: [
            {
              tag: "sql",
              host: "postgres_js",
              runtimeProfile: "waddler_node_postgres_default",
            },
          ],
        },
      ]),
    /runtimeProfile waddler_node_postgres_default is incompatible with host postgres_js/,
  );
});

test("rule config rejects legacy bridge options", () => {
  assert.throws(
    () => normalizeRuleOptions([{ bridge: { driver: "napi" } }]),
    /unsupported bridge option: driver/,
  );
  assert.throws(
    () => normalizeRuleOptions([{ bridge: { fallbackToProcess: false } }]),
    /unsupported bridge option: fallbackToProcess/,
  );
  assert.throws(
    () => normalizeRuleOptions([{ bridge: { command: ["typedler-cli"] } }]),
    /unsupported bridge option: command/,
  );
});
