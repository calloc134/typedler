import { createRequire } from "node:module";
import { existsSync } from "node:fs";

import type {
  AnalyzeRequest,
  AnalyzeResponse,
  AnalyzeWithBridgeDependencies,
  BridgeConfig,
  NativeBridgeModule,
} from "./types.js";

const DEFAULT_NATIVE_PACKAGE = "typedler-native";
const require = createRequire(import.meta.url);
let cachedNativeBinding: NativeBridgeModule | null = null;
let cachedNativeBindingKey: string | null = null;

export interface BridgeErrorDetails extends Record<string, unknown> {
  cause?: unknown;
  recoverable?: boolean;
  responseJson?: string;
}

export class BridgeError extends Error {
  details: BridgeErrorDetails;

  constructor(message: string, details: BridgeErrorDetails = {}) {
    super(message);
    this.name = "BridgeError";
    this.details = details;
  }
}

export class NativeBridgeError extends BridgeError {
  constructor(message: string, details: BridgeErrorDetails = {}) {
    super(message, details);
    this.name = "NativeBridgeError";
  }
}

export function defaultBridgeConfig(overrides: Partial<BridgeConfig> = {}): BridgeConfig {
  return { ...overrides };
}

export function analyzeWithBridge(
  request: AnalyzeRequest,
  bridgeConfig: Partial<BridgeConfig> = defaultBridgeConfig(),
  deps: AnalyzeWithBridgeDependencies = {},
): AnalyzeResponse {
  return analyzeWithNapiBridge(request, bridgeConfig, deps);
}

export function analyzeWithNapiBridge(
  request: AnalyzeRequest,
  bridgeConfig: Partial<BridgeConfig> = defaultBridgeConfig(),
  {
    loadNativeModule = loadNativeModuleFromPath,
    loadPackagedNativeModule = loadNativeModuleFromPackage,
    pathExists = existsSync,
  } = {},
): AnalyzeResponse {
  const config = defaultBridgeConfig(bridgeConfig);
  let nativeModule: NativeBridgeModule;

  if (typeof config.addonPath === "string" && config.addonPath.length > 0) {
    if (!pathExists(config.addonPath)) {
      throw new NativeBridgeError(
        `Rust N-API addon is missing at ${config.addonPath}.`,
        { recoverable: true },
      );
    }

    try {
      nativeModule = loadNativeModule(config.addonPath);
    } catch (error: unknown) {
      throw new NativeBridgeError(`failed to load Rust N-API bridge: ${toErrorMessage(error)}`, {
        cause: error,
        recoverable: true,
      });
    }
  } else {
    try {
      nativeModule = loadPackagedNativeModule(DEFAULT_NATIVE_PACKAGE);
    } catch (error: unknown) {
      throw new NativeBridgeError(
        `failed to load packaged Rust N-API bridge from ${DEFAULT_NATIVE_PACKAGE}: ${toErrorMessage(error)}`,
        {
          cause: error,
          recoverable: true,
        },
      );
    }
  }

  if (typeof nativeModule.analyzeRequestJson !== "function") {
    throw new NativeBridgeError(
      "Rust N-API addon does not export analyzeRequestJson",
      { recoverable: false },
    );
  }

  let responseJson;
  try {
    responseJson = nativeModule.analyzeRequestJson(JSON.stringify(request));
  } catch (error: unknown) {
    throw new NativeBridgeError(`Rust N-API bridge failed: ${toErrorMessage(error)}`, {
      cause: error,
      recoverable: false,
    });
  }

  try {
    return JSON.parse(responseJson) as AnalyzeResponse;
  } catch (error: unknown) {
    throw new NativeBridgeError(`Rust N-API bridge returned invalid JSON: ${toErrorMessage(error)}`, {
      responseJson,
      recoverable: false,
    });
  }
}

function loadNativeModuleFromPath(addonPath: string): NativeBridgeModule {
  if (cachedNativeBinding !== null && cachedNativeBindingKey === addonPath) {
    return cachedNativeBinding;
  }

  const nativeBinding = require(addonPath) as NativeBridgeModule;
  cachedNativeBinding = nativeBinding;
  cachedNativeBindingKey = addonPath;
  return nativeBinding;
}

function loadNativeModuleFromPackage(packageName: string): NativeBridgeModule {
  if (cachedNativeBinding !== null && cachedNativeBindingKey === packageName) {
    return cachedNativeBinding;
  }

  const nativeBinding = require(packageName) as NativeBridgeModule;
  cachedNativeBinding = nativeBinding;
  cachedNativeBindingKey = packageName;
  return nativeBinding;
}

function toErrorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }

  return String(error);
}
