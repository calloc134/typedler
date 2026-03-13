export const scenarioFiles = [
  {
    id: "basic-returning",
    title: "Basic select + returning DML + sql.default",
    rawPath: "src/scenarios/basic-returning/raw.ts",
    generatedPath: "src/scenarios/basic-returning/generated.ts",
  },
  {
    id: "advanced-selects",
    title: "LEFT JOIN refinements, aggregates, and JSON helpers",
    rawPath: "src/scenarios/advanced-selects/raw.ts",
    generatedPath: "src/scenarios/advanced-selects/generated.ts",
  },
  {
    id: "values-returning",
    title: "Bulk insert/update with sql.values(... ) returning",
    rawPath: "src/scenarios/values-returning/raw.ts",
    generatedPath: "src/scenarios/values-returning/generated.ts",
  },
  {
    id: "static-identifier",
    title: "Static table embedding with sql.identifier(...)",
    rawPath: "src/scenarios/static-identifier/raw.ts",
    generatedPath: "src/scenarios/static-identifier/generated.ts",
  },
  {
    id: "runtime-sensitive",
    title: "Runtime-sensitive postgres.js projections",
    rawPath: "src/scenarios/runtime-sensitive/raw.ts",
    generatedPath: "src/scenarios/runtime-sensitive/generated.ts",
  },
] as const;

export const rawScenarioPaths = scenarioFiles.map((scenario) => scenario.rawPath);
export const generatedScenarioPaths = scenarioFiles.map((scenario) => scenario.generatedPath);
