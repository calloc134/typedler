import { copyFileSync } from "node:fs";
import { resolve } from "node:path";

import { scenarioFiles } from "../src/scenario-files.ts";
import { buildEnv, prepareSampleDatabase, run, SAMPLE_ROOT } from "./shared.ts";

const inputPath = process.argv[2];
const outputPath = process.argv[3];
const env = buildEnv();

await prepareSampleDatabase();

if (inputPath !== undefined || outputPath !== undefined) {
  if (inputPath === undefined || outputPath === undefined) {
    throw new Error("generate-types requires both input and output paths when overriding defaults");
  }

  generateOne(inputPath, outputPath);
} else {
  for (const scenario of scenarioFiles) {
    generateOne(scenario.rawPath, scenario.generatedPath);
  }
}

function generateOne(sourcePath: string, destinationPath: string) {
  copyFileSync(resolve(SAMPLE_ROOT, sourcePath), resolve(SAMPLE_ROOT, destinationPath));
  run(
    "oxlint",
    ["-c", ".oxlintrc.json", "--threads", "1", "--fix-suggestions", destinationPath],
    env,
  );
}
