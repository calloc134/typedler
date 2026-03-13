import { generatedScenarioPaths, rawScenarioPaths } from "../src/scenario-files.ts";
import { buildEnv, prepareSampleDatabase, SAMPLE_ROOT } from "./shared.ts";
import { spawnSync } from "node:child_process";

type Mode = "generated" | "raw" | "invalid" | "incorrect" | "fixed-incorrect";

const mode = parseMode(process.argv[2] ?? "generated");
const env = buildEnv();

await prepareSampleDatabase();

const targetPaths =
  mode === "raw"
    ? rawScenarioPaths
    : mode === "generated"
      ? generatedScenarioPaths
      : mode === "invalid"
        ? ["fixtures/invalid-query.ts"]
        : mode === "incorrect"
          ? ["fixtures/incorrect-annotation.ts"]
          : ["fixtures/fixed-incorrect-annotation.ts"];

const result = spawnSync("oxlint", ["-c", ".oxlintrc.json", "--threads", "1", ...targetPaths], {
  cwd: SAMPLE_ROOT,
  encoding: "utf8",
  env,
});

if (result.stdout) {
  process.stdout.write(result.stdout);
}
if (result.stderr) {
  process.stderr.write(result.stderr);
}

const output = `${result.stdout ?? ""}\n${result.stderr ?? ""}`;

if (mode === "raw") {
  if (result.status === 0) {
    throw new Error("expected oxlint to report missing type annotations on raw scenarios");
  }
  if (!output.includes("missing_type_annotation")) {
    throw new Error("expected raw scenario output to mention the missing type annotation diagnostic");
  }
  if (!output.includes("expected:")) {
    throw new Error("expected raw scenario output to show the inferred row type note");
  }
  if (!output.includes("actual: no row type annotation")) {
    throw new Error("expected raw scenario output to show the missing row type note");
  }
} else if (mode === "generated") {
  if (result.status !== 0) {
    throw new Error("expected oxlint to pass for generated waddler scenarios");
  }
} else if (mode === "fixed-incorrect") {
  if (result.status !== 0) {
    throw new Error("expected oxlint to pass for the fixed incorrect-annotation sample");
  }
} else if (mode === "incorrect") {
  if (result.status === 0) {
    throw new Error("expected oxlint to fail for the incorrect-annotation sample");
  }
  if (!output.includes("incorrect_type_annotation")) {
    throw new Error("expected incorrect sample output to mention the incorrect type annotation diagnostic");
  }
} else {
  if (result.status === 0) {
    throw new Error("expected oxlint to fail for the invalid waddler sample");
  }
  if (!output.includes("email_address") && !output.includes("database metadata is unavailable")) {
    throw new Error("expected invalid sample output to mention the broken SQL path");
  }
}

function parseMode(rawMode: string): Mode {
  switch (rawMode) {
    case "generated":
    case "raw":
    case "invalid":
    case "incorrect":
    case "fixed-incorrect":
      return rawMode;
    default:
      throw new Error(`unsupported oxlint mode: ${rawMode}`);
  }
}
