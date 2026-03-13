import { defaultBridgeConfig } from "./bridge.js";
import type {
  BridgeConfig,
  DbMode,
  HostKind,
  NormalizedRuleConfig,
  RuntimeProfile,
  RuleOptionsObject,
  RuleTarget,
  RuleTargetOption,
} from "./types.js";

const DB_MODES = new Set<DbMode>(["live_db", "shadow_db", "offline_catalog"]);
const HOST_KINDS = new Set<HostKind>(["waddler", "postgres_js"]);
const RUNTIME_PROFILES = new Set<RuntimeProfile>([
  "waddler_node_postgres_default",
  "postgres_js_default",
]);
const BRIDGE_KEYS = new Set<keyof BridgeConfig>(["addonPath"]);

export function normalizeRuleOptions(rawOptions: readonly unknown[] | undefined): NormalizedRuleConfig {
  const raw = rawOptions?.[0] ?? {};
  if (!isRecord(raw)) {
    throw new TypeError("rule options must be an object");
  }

  const dbMode = normalizeDbMode(raw.dbMode);
  const targets = normalizeTargets(raw.targets);
  const bridge = normalizeBridgeConfig(raw.bridge);

  return {
    dbMode,
    targets,
    bridge,
  };
}

function normalizeDbMode(rawDbMode: unknown): DbMode {
  const dbMode = rawDbMode ?? "shadow_db";
  if (dbMode !== "live_db" && dbMode !== "shadow_db" && dbMode !== "offline_catalog") {
    throw new TypeError(`unsupported dbMode: ${dbMode}`);
  }

  return dbMode;
}

function normalizeTargets(rawTargets: unknown): RuleTarget[] {
  if (rawTargets === undefined) {
    return [
      {
        kind: "tag",
        name: "sql",
        host: "waddler",
        runtimeProfile: "postgres_js_default",
      },
    ];
  }

  if (!Array.isArray(rawTargets)) {
    throw new TypeError("targets must be an array");
  }

  return rawTargets.map((target, index) => normalizeTarget(target, index));
}

function normalizeTarget(target: unknown, index: number): RuleTarget {
  if (!isRecord(target)) {
    throw new TypeError(`target[${index}] must be an object`);
  }

  const host = normalizeHostKind(target.host, `target[${index}] has unsupported host`);
  const runtimeProfile = normalizeRuntimeProfile(
    target.runtimeProfile,
    host,
    `target[${index}] has unsupported runtimeProfile`,
  );

  if (hasNonEmptyString(target, "tag")) {
    if (target.wrapper !== undefined) {
      throw new TypeError(`target[${index}] must not define both tag and wrapper`);
    }

    return {
      kind: "tag",
      name: target.tag,
      host,
      runtimeProfile,
    };
  }

  if (hasNonEmptyString(target, "wrapper")) {
    const maxDepth = normalizeMaxDepth(target.maxDepth, index);
    if (!Number.isInteger(maxDepth) || maxDepth < 0) {
      throw new TypeError(`target[${index}] maxDepth must be a non-negative integer`);
    }

    return {
      kind: "wrapper",
      name: target.wrapper,
      host,
      runtimeProfile,
      maxDepth,
    };
  }

  throw new TypeError(`target[${index}] must define a non-empty tag or wrapper`);
}

function normalizeBridgeConfig(rawBridge: unknown): BridgeConfig {
  if (rawBridge === undefined) {
    return defaultBridgeConfig();
  }

  if (!isRecord(rawBridge)) {
    throw new TypeError("bridge must be an object");
  }

  for (const key of Object.keys(rawBridge)) {
    if (!BRIDGE_KEYS.has(key as keyof BridgeConfig)) {
      throw new TypeError(`unsupported bridge option: ${key}`);
    }
  }

  if (rawBridge.addonPath !== undefined && typeof rawBridge.addonPath !== "string") {
    throw new TypeError("bridge.addonPath must be a string");
  }

  return defaultBridgeConfig(rawBridge);
}

function normalizeHostKind(rawHost: unknown, errorPrefix: string): HostKind {
  const host = rawHost ?? "waddler";
  if (host !== "waddler" && host !== "postgres_js") {
    throw new TypeError(`${errorPrefix}: ${host}`);
  }

  return host;
}

function normalizeRuntimeProfile(
  rawRuntimeProfile: unknown,
  host: HostKind,
  errorPrefix: string,
): RuntimeProfile {
  const runtimeProfile = rawRuntimeProfile ?? defaultRuntimeProfileForHost(host);
  if (!RUNTIME_PROFILES.has(runtimeProfile as RuntimeProfile)) {
    throw new TypeError(`${errorPrefix}: ${runtimeProfile}`);
  }

  if (host === "postgres_js" && runtimeProfile !== "postgres_js_default") {
    throw new TypeError(
      `runtimeProfile ${runtimeProfile} is incompatible with host postgres_js`,
    );
  }

  return runtimeProfile as RuntimeProfile;
}

function defaultRuntimeProfileForHost(host: HostKind): RuntimeProfile {
  return host === "postgres_js"
    ? "postgres_js_default"
    : "postgres_js_default";
}

function normalizeMaxDepth(rawMaxDepth: unknown, index: number): number {
  const maxDepth = rawMaxDepth ?? 0;
  if (typeof maxDepth !== "number" || !Number.isInteger(maxDepth) || maxDepth < 0) {
    throw new TypeError(`target[${index}] maxDepth must be a non-negative integer`);
  }

  return maxDepth;
}

function hasNonEmptyString(
  value: Record<string, unknown>,
  key: string,
): value is Record<string, string | unknown> & Record<typeof key, string> {
  return typeof value[key] === "string" && value[key].length > 0;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
