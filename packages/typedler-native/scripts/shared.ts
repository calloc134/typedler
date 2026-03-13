import {
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readlinkSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { basename, resolve } from "node:path";
import { spawnSync } from "node:child_process";

const NODE_ENGINE_RANGE = "^20.19.0 || >=22.12.0";
const REPOSITORY_URL = "git+https://github.com/calloc134/safeql-oxlint-idea.git";
const BUGS_URL = "https://github.com/calloc134/safeql-oxlint-idea/issues";

export interface NativeTarget {
  key: string;
  packageName: string;
  npmDir: string;
  addonFileName: string;
  cargoTarget: string;
  os: string[];
  cpu: string[];
  libc?: string[];
}

export const NATIVE_TARGETS: NativeTarget[] = [
  {
    key: "darwin-arm64",
    packageName: "typedler-native-darwin-arm64",
    npmDir: "darwin-arm64",
    addonFileName: "typedler-native.darwin-arm64.node",
    cargoTarget: "aarch64-apple-darwin",
    os: ["darwin"],
    cpu: ["arm64"],
  },
  {
    key: "darwin-x64",
    packageName: "typedler-native-darwin-x64",
    npmDir: "darwin-x64",
    addonFileName: "typedler-native.darwin-x64.node",
    cargoTarget: "x86_64-apple-darwin",
    os: ["darwin"],
    cpu: ["x64"],
  },
  {
    key: "linux-arm64-gnu",
    packageName: "typedler-native-linux-arm64-gnu",
    npmDir: "linux-arm64-gnu",
    addonFileName: "typedler-native.linux-arm64-gnu.node",
    cargoTarget: "aarch64-unknown-linux-gnu",
    os: ["linux"],
    cpu: ["arm64"],
    libc: ["glibc"],
  },
  {
    key: "linux-arm64-musl",
    packageName: "typedler-native-linux-arm64-musl",
    npmDir: "linux-arm64-musl",
    addonFileName: "typedler-native.linux-arm64-musl.node",
    cargoTarget: "aarch64-unknown-linux-musl",
    os: ["linux"],
    cpu: ["arm64"],
    libc: ["musl"],
  },
  {
    key: "linux-x64-gnu",
    packageName: "typedler-native-linux-x64-gnu",
    npmDir: "linux-x64-gnu",
    addonFileName: "typedler-native.linux-x64-gnu.node",
    cargoTarget: "x86_64-unknown-linux-gnu",
    os: ["linux"],
    cpu: ["x64"],
    libc: ["glibc"],
  },
  {
    key: "linux-x64-musl",
    packageName: "typedler-native-linux-x64-musl",
    npmDir: "linux-x64-musl",
    addonFileName: "typedler-native.linux-x64-musl.node",
    cargoTarget: "x86_64-unknown-linux-musl",
    os: ["linux"],
    cpu: ["x64"],
    libc: ["musl"],
  },
  {
    key: "win32-arm64-msvc",
    packageName: "typedler-native-win32-arm64-msvc",
    npmDir: "win32-arm64-msvc",
    addonFileName: "typedler-native.win32-arm64-msvc.node",
    cargoTarget: "aarch64-pc-windows-msvc",
    os: ["win32"],
    cpu: ["arm64"],
  },
  {
    key: "win32-x64-msvc",
    packageName: "typedler-native-win32-x64-msvc",
    npmDir: "win32-x64-msvc",
    addonFileName: "typedler-native.win32-x64-msvc.node",
    cargoTarget: "x86_64-pc-windows-msvc",
    os: ["win32"],
    cpu: ["x64"],
  },
];

export function detectCurrentTarget(): NativeTarget {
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

export function nativeLibraryNameForCurrentPlatform(): string {
  return nativeLibraryNameForTarget(detectCurrentTarget());
}

export function nativeLibraryNameForTarget(target: NativeTarget): string {
  if (target.os[0] === "win32") {
    return "typedler_napi.dll";
  }

  if (target.os[0] === "darwin") {
    return "libtypedler_napi.dylib";
  }

  return "libtypedler_napi.so";
}

export function resolveBuiltLibraryPath(
  repoRoot: string,
  target: NativeTarget,
  profile: "debug" | "release",
): string {
  return resolve(
    repoRoot,
    process.env.CARGO_TARGET_DIR ?? "target",
    target.cargoTarget,
    profile,
    nativeLibraryNameForTarget(target),
  );
}

export function buildTypedlerNapi(
  repoRoot: string,
  target: NativeTarget,
  profile: "debug" | "release",
): string {
  const cargoArgs: string[] = [
    "build",
    "--message-format=json-render-diagnostics",
    "--manifest-path",
    resolve(repoRoot, "Cargo.toml"),
    "-p",
    "typedler-napi",
    "--target",
    target.cargoTarget,
  ];

  if (profile === "release") {
    cargoArgs.push("--release");
  }

  const result = spawnSync("cargo", cargoArgs, {
    cwd: repoRoot,
    encoding: "utf8",
    env: {
      ...process.env,
      DOCS_RS: process.env.DOCS_RS ?? "1",
      ...cargoBuildEnvForTarget(repoRoot, target),
    },
  });

  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || "failed to build typedler-napi");
  }

  const cargoArtifactPath = resolveBuiltLibraryPathFromCargoOutput(result.stdout, target);
  if (cargoArtifactPath !== null && existsSync(cargoArtifactPath)) {
    return cargoArtifactPath;
  }

  const defaultLibraryPath = resolveBuiltLibraryPath(repoRoot, target, profile);
  if (existsSync(defaultLibraryPath)) {
    return defaultLibraryPath;
  }

  const discoveredArtifactPath = findBuiltLibraryPath(repoRoot, target, profile);
  if (discoveredArtifactPath !== null) {
    return discoveredArtifactPath;
  }

  const targetOutputDir = resolve(
    repoRoot,
    process.env.CARGO_TARGET_DIR ?? "target",
    target.cargoTarget,
    profile,
  );
  throw new Error(
    `expected built N-API library at ${defaultLibraryPath}; cargo completed but ${nativeLibraryNameForTarget(target)} was not found under ${targetOutputDir}`,
  );
}

export function syncPlatformPackageManifests(repoRoot: string, version: string): void {
  for (const target of NATIVE_TARGETS) {
    const targetDir = resolve(repoRoot, "npm", target.npmDir);
    mkdirSync(targetDir, { recursive: true });
    writeFileSync(
      resolve(targetDir, "package.json"),
      `${renderPlatformPackageJson(target, version)}\n`,
      "utf8",
    );
  }
}

export function cargoBuildEnvForTarget(
  repoRoot: string,
  target: NativeTarget,
): Record<string, string> {
  if (target.os[0] !== "linux" || target.libc?.includes("musl") !== true) {
    return {};
  }

  const libgccRuntimePath = detectMuslLibgccRuntimePath();
  if (libgccRuntimePath === null) {
    return {};
  }

  const shimDir = resolve(repoRoot, "target", "typedler-musl-link", target.cargoTarget);
  const shimPath = resolve(shimDir, "libgcc_s.so");
  mkdirSync(shimDir, { recursive: true });
  syncSymlink(libgccRuntimePath, shimPath);

  return {
    RUSTFLAGS: appendRustflags(process.env.RUSTFLAGS, [`-C link-arg=-L${shimDir}`]),
  };
}

export function renderPlatformPackageJson(target: NativeTarget, version: string): string {
  return JSON.stringify(
    {
      name: target.packageName,
      version,
      private: false,
      description: `Native addon binary for typedler on ${target.key}.`,
      repository: {
        type: "git",
        url: REPOSITORY_URL,
        directory: `npm/${target.npmDir}`,
      },
      bugs: {
        url: BUGS_URL,
      },
      os: target.os,
      cpu: target.cpu,
      ...(target.libc === undefined ? {} : { libc: target.libc }),
      main: `./${target.addonFileName}`,
      files: [target.addonFileName],
      license: "MIT",
      engines: {
        node: NODE_ENGINE_RANGE,
      },
    },
    null,
    2,
  );
}

export function requireTarget(key: string): NativeTarget {
  const target = NATIVE_TARGETS.find((candidate) => candidate.key === key);
  if (target === undefined) {
    throw new Error(`typedler-native does not support ${key}`);
  }

  return target;
}

export function assertNoGlibcDependencies(binaryPath: string): void {
  const result = spawnSync("objdump", ["-p", binaryPath], {
    encoding: "utf8",
  });

  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `failed to inspect ${binaryPath}`);
  }

  const neededLines = result.stdout
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.startsWith("NEEDED"));

  for (const line of neededLines) {
    if (line.includes("libc.so.6") || line.includes("ld-linux")) {
      throw new Error(`musl build unexpectedly linked against glibc: ${line}`);
    }
  }
}

function detectLinuxLibc(): "gnu" | "musl" {
  if (typeof process.report?.getReport !== "function") {
    return "gnu";
  }

  const report = process.report.getReport() as {
    header?: {
      glibcVersionRuntime?: string;
    };
  };
  return report.header?.glibcVersionRuntime ? "gnu" : "musl";
}

function detectMuslLibgccRuntimePath(): string | null {
  const result = spawnSync("musl-gcc", ["-print-file-name=libgcc_s.so.1"], {
    encoding: "utf8",
  });

  if (result.status !== 0) {
    return null;
  }

  const runtimePath = result.stdout.trim();
  return runtimePath.length > 0 && existsSync(runtimePath) ? runtimePath : null;
}

function syncSymlink(targetPath: string, linkPath: string): void {
  if (existsSync(linkPath)) {
    const currentTarget = lstatSync(linkPath).isSymbolicLink() ? readLinkTarget(linkPath) : null;
    if (currentTarget === targetPath) {
      return;
    }

    unlinkSync(linkPath);
  }

  symlinkSync(targetPath, linkPath);
}

function readLinkTarget(linkPath: string): string | null {
  return readlinkSync(linkPath);
}

function appendRustflags(existing: string | undefined, additions: string[]): string {
  const flags = existing?.trim().length ? `${existing.trim()} ${additions.join(" ")}` : additions.join(" ");
  return flags;
}

function resolveBuiltLibraryPathFromCargoOutput(output: string, target: NativeTarget): string | null {
  const expectedFileName = nativeLibraryNameForTarget(target);
  const candidates: string[] = [];

  for (const line of output.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed.startsWith("{")) {
      continue;
    }

    let message: unknown;
    try {
      message = JSON.parse(trimmed);
    } catch {
      continue;
    }

    if (!isTypedlerNapiArtifactMessage(message)) {
      continue;
    }

    for (const filename of message.filenames) {
      if (basename(filename) === expectedFileName) {
        candidates.push(filename);
      }
    }
  }

  return candidates.at(-1) ?? null;
}

function findBuiltLibraryPath(
  repoRoot: string,
  target: NativeTarget,
  profile: "debug" | "release",
): string | null {
  const searchRoot = resolve(
    repoRoot,
    process.env.CARGO_TARGET_DIR ?? "target",
    target.cargoTarget,
    profile,
  );

  if (!existsSync(searchRoot)) {
    return null;
  }

  const expectedFileName = nativeLibraryNameForTarget(target);
  const candidates: { path: string; mtimeMs: number }[] = [];
  const pending = [searchRoot];

  while (pending.length > 0) {
    const currentDir = pending.pop();
    if (currentDir === undefined) {
      continue;
    }

    for (const entry of readdirSync(currentDir, { withFileTypes: true })) {
      const entryPath = resolve(currentDir, entry.name);
      if (entry.isDirectory()) {
        pending.push(entryPath);
        continue;
      }

      if (entry.isFile() && entry.name === expectedFileName) {
        candidates.push({
          path: entryPath,
          mtimeMs: lstatSync(entryPath).mtimeMs,
        });
      }
    }
  }

  candidates.sort((left, right) => right.mtimeMs - left.mtimeMs);
  return candidates[0]?.path ?? null;
}

function isTypedlerNapiArtifactMessage(
  value: unknown,
): value is { filenames: string[]; package_id: string; reason: string } {
  if (typeof value !== "object" || value === null) {
    return false;
  }

  const candidate = value as {
    filenames?: unknown;
    package_id?: unknown;
    reason?: unknown;
  };

  return (
    candidate.reason === "compiler-artifact" &&
    typeof candidate.package_id === "string" &&
    candidate.package_id.includes("typedler-napi") &&
    Array.isArray(candidate.filenames) &&
    candidate.filenames.every((filename) => typeof filename === "string")
  );
}
