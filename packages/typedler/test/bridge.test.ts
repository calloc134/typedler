import { test } from "vitest";
import assert from "node:assert/strict";

import {
  analyzeWithBridge,
  analyzeWithNapiBridge,
  defaultBridgeConfig,
} from "../src/bridge.ts";
import type { AnalyzeRequest } from "../src/types.ts";

const request: AnalyzeRequest = {
  protocol_version: 2,
  file: {
    path: "/repo/src/bridge.ts",
    language: "type_script",
    text_digest: "sha256:phase4-bridge-test",
  },
  db_mode: "offline_catalog",
  candidates: [
    {
      id: "candidate-1",
      host: "waddler",
      runtime_profile: "waddler_node_postgres_default",
      entrypoint: {
        kind: "tag",
        name: "sql",
        span: { start: 0, end: 3 },
      },
      annotation_site: {
        tag_span: { start: 0, end: 3 },
      },
      sql_span: { start: 0, end: 12 },
      template: {
        quasis: [
          {
            cooked: "select 1",
            raw: "select 1",
            span: { start: 4, end: 12 },
          },
        ],
        interpolations: [],
      },
    },
  ],
};

test("napi bridge sends the existing JSON contract to the native module", () => {
  const calls: string[] = [];
  const response = analyzeWithNapiBridge(
    request,
    { addonPath: "/fake/typedler-native.node" },
    {
      pathExists() {
        return true;
      },
      loadNativeModule(addonPath) {
        calls.push(addonPath);
        return {
          analyzeRequestJson(requestJson) {
            assert.deepEqual(JSON.parse(requestJson), request);
            return JSON.stringify({
              protocol_version: 2,
              file: request.file,
              db_mode: request.db_mode,
              results: [],
            });
          },
        };
      },
    },
  );

  assert.deepEqual(calls, ["/fake/typedler-native.node"]);
  assert.deepEqual(response, {
    protocol_version: 2,
    file: request.file,
    db_mode: request.db_mode,
    results: [],
  });
});

test("bridge prefers the packaged native module when addonPath is omitted", () => {
  const calls: string[] = [];
  const response = analyzeWithBridge(request, {}, {
    loadPackagedNativeModule(packageName) {
      calls.push(packageName);
      return {
        analyzeRequestJson(requestJson) {
          assert.deepEqual(JSON.parse(requestJson), request);
          return JSON.stringify({
            protocol_version: 2,
            file: request.file,
            db_mode: request.db_mode,
            results: [],
          });
        },
      };
    },
  });

  assert.deepEqual(calls, ["typedler-native"]);
  assert.deepEqual(response.results, []);
});

test("bridge surfaces packaged N-API load failures without legacy fallback", () => {
  assert.throws(
    () =>
      analyzeWithBridge(request, {}, {
        loadPackagedNativeModule() {
          throw new Error("addon failed to load");
        },
      }),
    /failed to load packaged Rust N-API bridge from typedler-native: addon failed to load/,
  );
});

test("built N-API addon loads from the default package path", () => {
  const response = analyzeWithNapiBridge(request, defaultBridgeConfig());

  assert.equal(response.protocol_version, 2);
  assert.equal(response.file.path, request.file.path);
  assert.equal(response.results.length, 1);
  assert.equal(response.results[0].candidate_id, "candidate-1");
});
