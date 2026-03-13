"use strict";

const { existsSync } = require("node:fs");
const { join } = require("node:path");

const TARGETS = {
  "darwin-arm64": {
    addonFile: "typedler-native.darwin-arm64.node",
    packageName: "typedler-native-darwin-arm64",
  },
  "darwin-x64": {
    addonFile: "typedler-native.darwin-x64.node",
    packageName: "typedler-native-darwin-x64",
  },
  "linux-arm64-gnu": {
    addonFile: "typedler-native.linux-arm64-gnu.node",
    packageName: "typedler-native-linux-arm64-gnu",
  },
  "linux-arm64-musl": {
    addonFile: "typedler-native.linux-arm64-musl.node",
    packageName: "typedler-native-linux-arm64-musl",
  },
  "linux-x64-gnu": {
    addonFile: "typedler-native.linux-x64-gnu.node",
    packageName: "typedler-native-linux-x64-gnu",
  },
  "linux-x64-musl": {
    addonFile: "typedler-native.linux-x64-musl.node",
    packageName: "typedler-native-linux-x64-musl",
  },
  "win32-arm64-msvc": {
    addonFile: "typedler-native.win32-arm64-msvc.node",
    packageName: "typedler-native-win32-arm64-msvc",
  },
  "win32-x64-msvc": {
    addonFile: "typedler-native.win32-x64-msvc.node",
    packageName: "typedler-native-win32-x64-msvc",
  },
};

const target = resolveCurrentTarget();
const localAddonPath = join(__dirname, target.addonFile);
const failures = [];
let nativeBinding = null;

if (existsSync(localAddonPath)) {
  try {
    nativeBinding = require(localAddonPath);
  } catch (error) {
    failures.push(`local addon ${localAddonPath}: ${formatError(error)}`);
  }
}

if (nativeBinding === null) {
  try {
    nativeBinding = require(target.packageName);
  } catch (error) {
    failures.push(`package ${target.packageName}: ${formatError(error)}`);
    throw new Error(
      `failed to load typedler native addon for ${target.packageName}\n${failures.join("\n")}`,
    );
  }
}

module.exports = nativeBinding;

function resolveCurrentTarget() {
  switch (process.platform) {
    case "darwin":
      return requireTarget(`darwin-${process.arch}`);
    case "win32":
      return requireTarget(`win32-${process.arch}-msvc`);
    case "linux":
      return requireTarget(`linux-${process.arch}-${detectLinuxLibc()}`);
    default:
      throw new Error(`typedler-native does not support platform ${process.platform}`);
  }
}

function requireTarget(key) {
  const target = TARGETS[key];
  if (target === undefined) {
    throw new Error(`typedler-native does not support ${key}`);
  }

  return target;
}

function detectLinuxLibc() {
  if (typeof process.report?.getReport !== "function") {
    return "gnu";
  }

  const report = process.report.getReport();
  return report.header?.glibcVersionRuntime ? "gnu" : "musl";
}

function formatError(error) {
  if (error instanceof Error) {
    return error.message;
  }

  return String(error);
}
