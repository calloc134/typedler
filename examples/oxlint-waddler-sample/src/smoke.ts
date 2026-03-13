import { closeClient, ensureDemoSchema, resetDemoData, seedDemoPosts } from "./db.ts";
import {
  deleteUser,
  insertUser,
  insertUserWithDefaultCreatedAt,
  listUsersByRole,
  renameUser,
} from "./scenarios/basic-returning/generated.ts";
import {
  listPostTitlesWithRenarrowedNullability,
  listUsersWithOptionalPostTitle,
  selectAggregatedPostKinds,
  selectAggregatedPostKindsJson,
  selectLatestTitleOrFallback,
  selectNestedPostPayload,
  selectPostCountAndLatestTitle,
  selectUserJsonPayload,
  selectUserRolesArray,
} from "./scenarios/advanced-selects/generated.ts";
import { selectRuntimeSensitiveTypes } from "./scenarios/runtime-sensitive/generated.ts";
import { listUsersFromStaticIdentifier } from "./scenarios/static-identifier/generated.ts";
import {
  insertUsersWithValuesReturning,
  updateUsersWithValuesReturning,
} from "./scenarios/values-returning/generated.ts";

async function main() {
  await ensureDemoSchema();
  await verifyBasicReturningScenario();
  await verifyAdvancedSelectsScenario();
  await verifyValuesReturningScenario();
  await verifyStaticIdentifierScenario();
  await verifyRuntimeSensitiveScenario();
}

try {
  await main();
} finally {
  await closeClient();
}

async function verifyBasicReturningScenario() {
  await resetDemoData();

  const inserted = await insertUser("carol@example.com", "Carol", "member");
  if (inserted.length !== 1) {
    throw new Error(`expected 1 inserted row, received ${inserted.length}`);
  }
  if (typeof inserted[0]?.id !== "string") {
    throw new Error(`expected inserted id to be a string, received ${typeof inserted[0]?.id}`);
  }

  const insertedWithDefault = await insertUserWithDefaultCreatedAt("dave@example.com", "Dave", "admin");
  if (insertedWithDefault.length !== 1) {
    throw new Error(`expected 1 inserted row with sql.default, received ${insertedWithDefault.length}`);
  }
  if (!(insertedWithDefault[0]?.created_at instanceof Date)) {
    throw new Error(`expected created_at to be a Date, received ${String(insertedWithDefault[0]?.created_at)}`);
  }

  const renamed = await renameUser("carol@example.com", "Caroline");
  if (renamed[0]?.name !== "Caroline") {
    throw new Error(`unexpected renamed user name: ${renamed[0]?.name ?? "missing"}`);
  }

  const members = await listUsersByRole("member");
  if (members.length !== 1) {
    throw new Error(`expected 1 member row, received ${members.length}`);
  }

  if (members[0]?.email !== "carol@example.com") {
    throw new Error(`unexpected member email: ${members[0]?.email ?? "missing"}`);
  }

  const deleted = await deleteUser("carol@example.com");
  if (deleted.length !== 1) {
    throw new Error(`expected 1 deleted row, received ${deleted.length}`);
  }
  if (typeof deleted[0]?.id !== "string") {
    throw new Error(`expected deleted id to be a string, received ${typeof deleted[0]?.id}`);
  }
}

async function verifyAdvancedSelectsScenario() {
  await resetDemoData();
  await insertUsersWithValuesReturning();
  await seedDemoPosts();

  const nullableTitles = await listUsersWithOptionalPostTitle("bob@example.com");
  if (nullableTitles.length !== 1) {
    throw new Error(`expected 1 left-join row for bob@example.com, received ${nullableTitles.length}`);
  }
  if (typeof nullableTitles[0]?.id !== "string") {
    throw new Error(`expected left-join id to be a string, received ${typeof nullableTitles[0]?.id}`);
  }
  if (nullableTitles[0]?.title !== null) {
    throw new Error(`expected nullable left-join title to be null, received ${String(nullableTitles[0]?.title)}`);
  }

  const renarrowedTitles = await listPostTitlesWithRenarrowedNullability("alice@example.com");
  if (renarrowedTitles.length !== 2) {
    throw new Error(`expected 2 renarrowed post titles, received ${renarrowedTitles.length}`);
  }
  if (renarrowedTitles.some((row) => typeof row.title !== "string")) {
    throw new Error("expected renarrowed post titles to be plain strings");
  }
  if (renarrowedTitles.map((row) => row.title).join(",") !== "Alpha,Omega") {
    throw new Error(`unexpected renarrowed titles: ${renarrowedTitles.map((row) => row.title).join(",")}`);
  }

  const latestTitles = await selectLatestTitleOrFallback("bob@example.com");
  if (latestTitles[0]?.latest_title !== "untitled") {
    throw new Error(`unexpected coalesced title for bob@example.com: ${latestTitles[0]?.latest_title ?? "missing"}`);
  }

  const countedPosts = await selectPostCountAndLatestTitle("alice@example.com");
  if (countedPosts[0]?.total !== "2") {
    throw new Error(`unexpected post count for alice@example.com: ${countedPosts[0]?.total ?? "missing"}`);
  }
  if (countedPosts[0]?.latest !== "Omega") {
    throw new Error(`unexpected latest title for alice@example.com: ${countedPosts[0]?.latest ?? "missing"}`);
  }

  const jsonPayloadRows = await selectUserJsonPayload("alice@example.com");
  const jsonPayload = jsonPayloadRows[0]?.payload;
  if (
    typeof jsonPayload !== "object" ||
    jsonPayload === null ||
    (jsonPayload as { kind?: unknown }).kind !== "user" ||
    (jsonPayload as { active?: unknown }).active !== true
  ) {
    throw new Error(`unexpected json_build_object payload: ${String(jsonPayload)}`);
  }

  const nestedPayloadRows = await selectNestedPostPayload();
  const nestedPayload = nestedPayloadRows[0]?.payload;
  if (
    typeof nestedPayload !== "object" ||
    nestedPayload === null ||
    (nestedPayload as { kind?: unknown }).kind !== "post"
  ) {
    throw new Error(`unexpected nested JSON payload: ${String(nestedPayload)}`);
  }
  const nestedChild = (nestedPayload as { nested?: unknown }).nested;
  if (
    typeof nestedChild !== "object" ||
    nestedChild === null ||
    (nestedChild as { flag?: unknown }).flag !== true
  ) {
    throw new Error(`unexpected nested JSON child payload: ${String(nestedChild)}`);
  }

  const aggregatedKindsRows = await selectAggregatedPostKinds("alice@example.com");
  const aggregatedKinds = aggregatedKindsRows[0]?.payload;
  if (!Array.isArray(aggregatedKinds) || aggregatedKinds.length !== 2) {
    throw new Error(`unexpected aggregated JSON payload: ${String(aggregatedKinds)}`);
  }
  const kindNames = aggregatedKinds
    .map((value) => (typeof value === "object" && value !== null ? (value as { kind?: unknown }).kind : undefined))
    .map((value) => String(value))
    .sort()
    .join(",");
  if (kindNames !== "post,post") {
    throw new Error(`unexpected aggregated JSON kind names: ${kindNames}`);
  }

  const aggregatedKindsJsonRows = await selectAggregatedPostKindsJson("alice@example.com");
  const aggregatedKindsJson = aggregatedKindsJsonRows[0]?.payload;
  if (!Array.isArray(aggregatedKindsJson) || aggregatedKindsJson.length !== 2) {
    throw new Error(`unexpected aggregated JSON payload from json_agg: ${String(aggregatedKindsJson)}`);
  }
  const jsonKindNames = aggregatedKindsJson
    .map((value) => (typeof value === "object" && value !== null ? (value as { kind?: unknown }).kind : undefined))
    .map((value) => String(value))
    .sort()
    .join(",");
  if (jsonKindNames !== "post,post") {
    throw new Error(`unexpected aggregated JSON kind names from json_agg: ${jsonKindNames}`);
  }

  const roleArrays = await selectUserRolesArray("alice@example.com");
  const roles = roleArrays[0]?.roles;
  if (!Array.isArray(roles) || roles.length !== 1 || roles[0] !== "admin") {
    throw new Error(`unexpected enum array result: ${String(roles)}`);
  }
}

async function verifyValuesReturningScenario() {
  await resetDemoData();

  const inserted = await insertUsersWithValuesReturning();
  if (inserted.length !== 2) {
    throw new Error(`expected 2 inserted rows, received ${inserted.length}`);
  }
  if (inserted.some((row) => typeof row.id !== "string")) {
    throw new Error("expected bulk inserted ids to be strings");
  }

  const updated = await updateUsersWithValuesReturning();
  if (updated.length !== 2) {
    throw new Error(`expected 2 updated rows, received ${updated.length}`);
  }
  if (updated.some((row) => typeof row.id !== "string")) {
    throw new Error("expected bulk updated ids to be strings");
  }

  const namesByEmail = new Map(updated.map((row) => [row.email, row.name]));
  if (namesByEmail.get("alice@example.com") !== "Alicia") {
    throw new Error(`unexpected updated name for alice@example.com: ${namesByEmail.get("alice@example.com")}`);
  }
  if (namesByEmail.get("bob@example.com") !== "Robert") {
    throw new Error(`unexpected updated name for bob@example.com: ${namesByEmail.get("bob@example.com")}`);
  }
}

async function verifyStaticIdentifierScenario() {
  await resetDemoData();
  await insertUsersWithValuesReturning();

  const rows = await listUsersFromStaticIdentifier();
  if (rows.length !== 2) {
    throw new Error(`expected 2 rows from static identifier sample, received ${rows.length}`);
  }
  if (rows.some((row) => typeof row.id !== "string")) {
    throw new Error("expected static-identifier ids to be strings");
  }
}

async function verifyRuntimeSensitiveScenario() {
  const rows = await selectRuntimeSensitiveTypes();
  if (rows.length !== 1) {
    throw new Error(`expected 1 runtime-sensitive row, received ${rows.length}`);
  }

  const row = rows[0];
  if (!row) {
    throw new Error("expected runtime-sensitive row to exist");
  }

  if (typeof row.total !== "string" || row.total !== "1") {
    throw new Error(`expected total to be the string \"1\", received ${String(row.total)}`);
  }
  if (typeof row.price !== "string" || row.price !== "1.25") {
    throw new Error(`expected price to be the string \"1.25\", received ${String(row.price)}`);
  }
  if (!(row.created_on instanceof Date) || !row.created_on.toISOString().startsWith("2026-03-11")) {
    throw new Error(`expected created_on to be a Date for 2026-03-11, received ${String(row.created_on)}`);
  }
  if (
    !(row.created_at instanceof Date) ||
    row.created_at.toISOString() !== "2026-03-11T09:08:07.123Z"
  ) {
    throw new Error(`unexpected created_at timestamp: ${String(row.created_at)}`);
  }

  const payload = row.payload;
  if (
    typeof payload !== "object" ||
    payload === null ||
    !("active" in payload) ||
    !("roles" in payload)
  ) {
    throw new Error(`expected payload to be a JSON object, received ${String(payload)}`);
  }
  if ((payload as { active?: unknown }).active !== true) {
    throw new Error("expected payload.active to be true");
  }
  const roles = (payload as { roles?: unknown }).roles;
  if (!Array.isArray(roles) || roles[0] !== "admin") {
    throw new Error(`expected payload.roles[0] to be \"admin\", received ${String(roles)}`);
  }

  if (!(row.blob instanceof Uint8Array)) {
    throw new Error(`expected blob to be a Uint8Array-compatible value, received ${typeof row.blob}`);
  }
  const bytes = Array.from(row.blob);
  if (bytes.length !== 4 || bytes[0] !== 0xde || bytes[1] !== 0xad || bytes[2] !== 0xbe || bytes[3] !== 0xef) {
    throw new Error(`unexpected blob bytes: ${bytes.join(",")}`);
  }
}
