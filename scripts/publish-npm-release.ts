import { existsSync, mkdirSync, readFileSync, readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

type PublishOptions = {
  allowPartialTargets: boolean;
  dryRun: boolean;
  help: boolean;
  otp?: string;
  provenance: boolean;
  registry?: string;
  tag?: string;
  targets: string[];
  userconfig?: string;
};

type RootPackageJson = {
  dependencies?: Record<string, string>;
  name: string;
  optionalDependencies?: Record<string, string>;
  scripts?: Record<string, string>;
  version: string;
};

type PlatformPackage = {
  addonFileName: string;
  dirName: string;
  packageDir: string;
  packageName: string;
  version: string;
};

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(SCRIPT_DIR, "..");
const NPM_CACHE_DIR = resolve(REPO_ROOT, ".tmp", "npm-release-cache");
main();

function parseArgs(args: string[]): PublishOptions {
  const options: PublishOptions = {
    allowPartialTargets: false,
    dryRun: false,
    help: false,
    provenance: false,
    targets: [],
  };

  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    switch (arg) {
      case "--allow-partial-targets":
        options.allowPartialTargets = true;
        break;
      case "--dry-run":
        options.dryRun = true;
        break;
      case "--help":
      case "-h":
        options.help = true;
        break;
      case "--otp":
        options.otp = requireArgValue(args, index, arg);
        index += 1;
        break;
      case "--provenance":
        options.provenance = true;
        break;
      case "--registry":
        options.registry = requireArgValue(args, index, arg);
        index += 1;
        break;
      case "--tag":
        options.tag = requireArgValue(args, index, arg);
        index += 1;
        break;
      case "--target":
        options.targets.push(requireArgValue(args, index, arg));
        index += 1;
        break;
      case "--userconfig":
        options.userconfig = requireArgValue(args, index, arg);
        index += 1;
        break;
      default:
        throw new Error(`unsupported argument: ${arg}`);
    }
  }

  return options;
}

function main(): void {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    process.stdout.write(`${usage()}\n`);
    return;
  }

  if (options.targets.length === 0) {
    throw new Error("at least one --target <platform> is required");
  }

  const typedlerNativePackage = readPackageJson(resolve(REPO_ROOT, "packages", "typedler-native", "package.json"));
  const typedlerPackage = readPackageJson(resolve(REPO_ROOT, "packages", "typedler", "package.json"));
  const availablePlatformPackages = loadPlatformPackages();
  const requestedPlatformPackages = resolveRequestedPlatformPackages(options.targets, availablePlatformPackages);

  validateReleasePlan(
    options,
    typedlerNativePackage,
    typedlerPackage,
    availablePlatformPackages,
    requestedPlatformPackages,
  );

  buildTypedlerPackage(typedlerPackage.name);

  if (options.dryRun) {
    process.stderr.write(
      "note: --dry-run uses npm offline mode and validates tarball shape only; it does not verify registry reachability, auth, or publish permissions\n",
    );
  }

  const tarballs = [
    ...requestedPlatformPackages.map((platformPackage) => packPlatformPackage(platformPackage)),
    packPackage(resolve(REPO_ROOT, "packages", "typedler-native")),
    packPackage(resolve(REPO_ROOT, "packages", "typedler")),
  ];

  for (const tarballPath of tarballs) {
    publishTarball(tarballPath, options);
  }

  process.stdout.write(`${tarballs.join("\n")}\n`);
}

function requireArgValue(args: string[], index: number, flag: string): string {
  const value = args[index + 1];
  if (value === undefined) {
    throw new Error(`missing value for ${flag}`);
  }

  return value;
}

function usage(): string {
  return [
    "Usage:",
    "  pnpm run publish:npm-release --target <platform>... [options]",
    "",
    "Options:",
    "  --allow-partial-targets  Allow publishing only a subset of typedler-native optionalDependencies.",
    "  --dry-run                Pack tarballs and run npm publish --dry-run in offline mode.",
    "                           This does not verify registry reachability, auth, or publish permissions.",
    "  --otp <code>            Pass npm OTP to publish.",
    "  --provenance           Request npm provenance generation during publish.",
    "  --registry <url>        Override npm registry.",
    "  --tag <tag>             Publish with a dist-tag.",
    "  --userconfig <path>     Use a specific npm config file.",
    "  --help, -h              Show this help.",
  ].join("\n");
}

function readPackageJson(packageJsonPath: string): RootPackageJson {
  return JSON.parse(readFileSync(packageJsonPath, "utf8")) as RootPackageJson;
}

function loadPlatformPackages(): Map<string, PlatformPackage> {
  const npmRoot = resolve(REPO_ROOT, "npm");
  const platformPackages = new Map<string, PlatformPackage>();

  for (const entry of readdirSync(npmRoot, { withFileTypes: true })) {
    if (!entry.isDirectory()) {
      continue;
    }

    const dirName = entry.name;
    const packageDir = resolve(npmRoot, dirName);
    const packageJsonPath = resolve(packageDir, "package.json");
    if (!existsSync(packageJsonPath)) {
      continue;
    }

    const packageJson = readPackageJson(packageJsonPath);
    platformPackages.set(dirName, {
      addonFileName: resolvePlatformAddonFileName(packageJson, dirName),
      dirName,
      packageDir,
      packageName: packageJson.name,
      version: packageJson.version,
    });
  }

  return platformPackages;
}

function resolveRequestedPlatformPackages(
  targetKeys: string[],
  availablePlatformPackages: Map<string, PlatformPackage>,
): PlatformPackage[] {
  const resolved: PlatformPackage[] = [];
  const seen = new Set<string>();

  for (const targetKey of targetKeys) {
    if (seen.has(targetKey)) {
      throw new Error(`duplicate --target ${targetKey}`);
    }
    seen.add(targetKey);

    const platformPackage = availablePlatformPackages.get(targetKey);
    if (platformPackage === undefined) {
      throw new Error(`missing platform package directory at ${resolve(REPO_ROOT, "npm", targetKey)}`);
    }

    resolved.push(platformPackage);
  }

  return resolved;
}

function validateReleasePlan(
  options: PublishOptions,
  typedlerNativePackage: RootPackageJson,
  typedlerPackage: RootPackageJson,
  availablePlatformPackages: Map<string, PlatformPackage>,
  requestedPlatformPackages: PlatformPackage[],
): void {
  if (typedlerNativePackage.version !== typedlerPackage.version) {
    throw new Error(
      `typedler-native version ${typedlerNativePackage.version} does not match typedler version ${typedlerPackage.version}`,
    );
  }

  if (typedlerPackage.dependencies?.["typedler-native"] === undefined) {
    throw new Error("typedler package.json is missing the typedler-native dependency");
  }

  if (typedlerPackage.scripts?.build === undefined) {
    throw new Error("typedler package.json is missing the build script required before publish");
  }

  const optionalDependencyNames = new Set(Object.keys(typedlerNativePackage.optionalDependencies ?? {}));
  if (optionalDependencyNames.size === 0) {
    throw new Error("typedler-native package.json has no optionalDependencies");
  }

  const availablePackageNames = new Set(
    Array.from(availablePlatformPackages.values(), (platformPackage) => platformPackage.packageName),
  );
  const missingManifests = Array.from(optionalDependencyNames).filter((packageName) => !availablePackageNames.has(packageName));
  if (missingManifests.length > 0) {
    throw new Error(`typedler-native optionalDependencies are missing npm manifests: ${missingManifests.join(", ")}`);
  }

  const extraManifests = Array.from(availablePackageNames).filter((packageName) => !optionalDependencyNames.has(packageName));
  if (extraManifests.length > 0) {
    throw new Error(`npm platform manifests are not listed in typedler-native optionalDependencies: ${extraManifests.join(", ")}`);
  }

  for (const platformPackage of availablePlatformPackages.values()) {
    if (platformPackage.version !== typedlerNativePackage.version) {
      throw new Error(
        `${platformPackage.packageName} version ${platformPackage.version} does not match typedler-native version ${typedlerNativePackage.version}`,
      );
    }
  }

  const requestedPackageNames = new Set(requestedPlatformPackages.map((platformPackage) => platformPackage.packageName));
  const unknownRequestedTargets = requestedPlatformPackages
    .filter((platformPackage) => !optionalDependencyNames.has(platformPackage.packageName))
    .map((platformPackage) => platformPackage.dirName);
  if (unknownRequestedTargets.length > 0) {
    throw new Error(
      `requested targets are not listed in typedler-native optionalDependencies: ${unknownRequestedTargets.join(", ")}`,
    );
  }

  if (!options.allowPartialTargets) {
    const missingTargets = Array.from(availablePlatformPackages.values())
      .filter(
        (platformPackage) =>
          optionalDependencyNames.has(platformPackage.packageName) && !requestedPackageNames.has(platformPackage.packageName),
      )
      .map((platformPackage) => platformPackage.dirName);
    if (missingTargets.length > 0) {
      throw new Error(
        `release target set is incomplete; add targets for ${missingTargets.join(", ")} or pass --allow-partial-targets for partial verification`,
      );
    }
  }

  for (const platformPackage of requestedPlatformPackages) {
    const addonPath = resolve(platformPackage.packageDir, platformPackage.addonFileName);
    if (!existsSync(addonPath)) {
      throw new Error(`missing platform addon at ${addonPath}; build or unpack artifacts before publish`);
    }
  }
}

function buildTypedlerPackage(packageName: string): void {
  const result = spawnSync("pnpm", ["--dir", resolve(REPO_ROOT, "packages", "typedler"), "build"], {
    cwd: REPO_ROOT,
    encoding: "utf8",
  });

  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `failed to build ${packageName}`);
  }
}

function packPlatformPackage(platformPackage: PlatformPackage): string {
  return packPackage(platformPackage.packageDir);
}

function packPackage(packageDir: string): string {
  const packageJsonPath = resolve(packageDir, "package.json");
  const packageJson = JSON.parse(readFileSync(packageJsonPath, "utf8")) as { name: string; version: string };
  const result = spawnSync("pnpm", ["pack", "--json"], {
    cwd: packageDir,
    encoding: "utf8",
  });

  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `failed to pack ${packageJson.name}`);
  }

  const tarballPath = resolve(packageDir, tarballFileName(packageJson.name, packageJson.version));
  if (!existsSync(tarballPath)) {
    throw new Error(`expected tarball at ${tarballPath}`);
  }

  return tarballPath;
}

function resolvePlatformAddonFileName(
  packageJson: { files?: unknown; main?: unknown },
  targetKey: string,
): string {
  if (Array.isArray(packageJson.files)) {
    const addonFileName = packageJson.files.find(
      (entry): entry is string => typeof entry === "string" && entry.endsWith(".node"),
    );
    if (addonFileName !== undefined) {
      return addonFileName;
    }
  }

  if (typeof packageJson.main === "string" && packageJson.main.endsWith(".node")) {
    return packageJson.main.replace(/^\.\//, "");
  }

  throw new Error(`could not determine platform addon file name for ${targetKey}`);
}

function tarballFileName(packageName: string, version: string): string {
  return `${packageName.startsWith("@") ? packageName.slice(1).replace("/", "-") : packageName}-${version}.tgz`;
}

function publishTarball(tarballPath: string, options: PublishOptions): void {
  const args = ["publish", tarballPath];

  if (options.registry !== undefined) {
    args.push("--registry", options.registry);
  }

  if (options.userconfig !== undefined) {
    args.push("--userconfig", options.userconfig);
  }

  if (options.tag !== undefined) {
    args.push("--tag", options.tag);
  }

  if (options.otp !== undefined) {
    args.push("--otp", options.otp);
  }

  if (options.provenance) {
    args.push("--provenance");
  }

  if (options.dryRun) {
    args.push("--dry-run");
  }

  mkdirSync(NPM_CACHE_DIR, { recursive: true });

  const result = spawnSync("npm", args, {
    cwd: REPO_ROOT,
    encoding: "utf8",
    env: {
      ...process.env,
      npm_config_cache: NPM_CACHE_DIR,
      ...(options.dryRun ? { npm_config_offline: "true" } : {}),
    },
  });

  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || result.stdout.trim() || `failed to publish ${tarballPath}`);
  }
}
