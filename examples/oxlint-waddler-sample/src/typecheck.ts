import { type DemoRole } from "./db.ts";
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
import {
  insertUsersWithValuesReturning,
  updateUsersWithValuesReturning,
} from "./scenarios/values-returning/generated.ts";
import { selectRuntimeSensitiveTypes } from "./scenarios/runtime-sensitive/generated.ts";
import { listUsersFromStaticIdentifier } from "./scenarios/static-identifier/generated.ts";

function expectType<T>(_value: T) {}

async function verifyInference() {
  const inserted = await insertUser("carol@example.com", "Carol", "member");
  const insertedRow = inserted[0];
  if (!insertedRow) {
    return;
  }

  expectType<string>(insertedRow.id);
  expectType<string>(insertedRow.email);
  expectType<DemoRole>(insertedRow.role);
  // @ts-expect-error generated role should not widen to number
  expectType<number>(insertedRow.role);

  const insertedWithDefault = await insertUserWithDefaultCreatedAt("dave@example.com", "Dave", "admin");
  const insertedWithDefaultRow = insertedWithDefault[0];
  if (!insertedWithDefaultRow) {
    return;
  }

  expectType<string>(insertedWithDefaultRow.id);
  expectType<string>(insertedWithDefaultRow.email);
  expectType<Date>(insertedWithDefaultRow.created_at);
  // @ts-expect-error generated created_at should stay Date
  expectType<string>(insertedWithDefaultRow.created_at);

  const renamed = await renameUser("carol@example.com", "Caroline");
  const renamedRow = renamed[0];
  if (!renamedRow) {
    return;
  }

  expectType<string>(renamedRow.id);
  expectType<string>(renamedRow.name);
  expectType<DemoRole>(renamedRow.role);

  const admins = await listUsersByRole("admin");
  const adminRow = admins[0];
  if (!adminRow) {
    return;
  }

  expectType<string>(adminRow.id);
  expectType<string>(adminRow.email);
  expectType<DemoRole>(adminRow.role);
  // @ts-expect-error generated email should remain string
  expectType<boolean>(adminRow.email);

  const deleted = await deleteUser("carol@example.com");
  const deletedRow = deleted[0];
  if (!deletedRow) {
    return;
  }

  expectType<string>(deletedRow.id);
  expectType<string>(deletedRow.email);
  // @ts-expect-error delete returning does not expose role
  expectType<DemoRole>(deletedRow.role);

  const insertedMany = await insertUsersWithValuesReturning();
  const insertedManyRow = insertedMany[0];
  if (!insertedManyRow) {
    return;
  }

  expectType<string>(insertedManyRow.id);
  expectType<string>(insertedManyRow.name);
  expectType<DemoRole>(insertedManyRow.role);

  const updatedMany = await updateUsersWithValuesReturning();
  const updatedManyRow = updatedMany[0];
  if (!updatedManyRow) {
    return;
  }

  expectType<string>(updatedManyRow.id);
  expectType<string>(updatedManyRow.name);
  expectType<DemoRole>(updatedManyRow.role);

  const staticRows = await listUsersFromStaticIdentifier();
  const staticRow = staticRows[0];
  if (!staticRow) {
    return;
  }

  expectType<string>(staticRow.id);
  expectType<string>(staticRow.email);
  expectType<DemoRole>(staticRow.role);

  const nullableTitles = await listUsersWithOptionalPostTitle("bob@example.com");
  const nullableTitleRow = nullableTitles[0];
  if (!nullableTitleRow) {
    return;
  }

  expectType<string>(nullableTitleRow.id);
  expectType<string | null>(nullableTitleRow.title);
  // @ts-expect-error left join title should stay nullable
  expectType<string>(nullableTitleRow.title);

  const renarrowedTitles = await listPostTitlesWithRenarrowedNullability("alice@example.com");
  const renarrowedTitleRow = renarrowedTitles[0];
  if (!renarrowedTitleRow) {
    return;
  }

  expectType<string>(renarrowedTitleRow.title);
  // @ts-expect-error renarrowed title should not include null
  expectType<null>(renarrowedTitleRow.title);

  const latestTitleRows = await selectLatestTitleOrFallback("bob@example.com");
  const latestTitleRow = latestTitleRows[0];
  if (!latestTitleRow) {
    return;
  }

  expectType<string>(latestTitleRow.latest_title);

  const countedPosts = await selectPostCountAndLatestTitle("alice@example.com");
  const countedPostsRow = countedPosts[0];
  if (!countedPostsRow) {
    return;
  }

  expectType<string>(countedPostsRow.total);
  expectType<string | null>(countedPostsRow.latest);

  const jsonPayloadRows = await selectUserJsonPayload("alice@example.com");
  const jsonPayloadRow = jsonPayloadRows[0];
  if (!jsonPayloadRow) {
    return;
  }

  expectType<{ kind: string; active: boolean }>(jsonPayloadRow.payload);
  // @ts-expect-error generated JSON payload should stay structured
  expectType<{ kind: number }>(jsonPayloadRow.payload);

  const nestedPayloadRows = await selectNestedPostPayload();
  const nestedPayloadRow = nestedPayloadRows[0];
  if (!nestedPayloadRow) {
    return;
  }

  expectType<{ kind: string; nested: { flag: boolean } }>(nestedPayloadRow.payload);
  // @ts-expect-error nested payload should not expose string nested objects
  expectType<{ kind: string; nested: string }>(nestedPayloadRow.payload);

  const aggregatedKindsRows = await selectAggregatedPostKinds("alice@example.com");
  const aggregatedKindsRow = aggregatedKindsRows[0];
  if (!aggregatedKindsRow) {
    return;
  }

  expectType<Array<{ kind: string }>>(aggregatedKindsRow.payload);
  // @ts-expect-error aggregated payload should not widen member kind to number
  expectType<Array<{ kind: number }>>(aggregatedKindsRow.payload);

  const aggregatedKindsJsonRows = await selectAggregatedPostKindsJson("alice@example.com");
  const aggregatedKindsJsonRow = aggregatedKindsJsonRows[0];
  if (!aggregatedKindsJsonRow) {
    return;
  }

  expectType<Array<{ kind: string }>>(aggregatedKindsJsonRow.payload);

  const roleArrayRows = await selectUserRolesArray("alice@example.com");
  const roleArrayRow = roleArrayRows[0];
  if (!roleArrayRow) {
    return;
  }

  expectType<DemoRole[]>(roleArrayRow.roles);
  // @ts-expect-error enum arrays should not widen to numbers
  expectType<number[]>(roleArrayRow.roles);

  const runtimeRows = await selectRuntimeSensitiveTypes();
  const runtimeRow = runtimeRows[0];
  if (!runtimeRow) {
    return;
  }

  expectType<string>(runtimeRow.total);
  expectType<string>(runtimeRow.price);
  expectType<Date>(runtimeRow.created_on);
  expectType<Date>(runtimeRow.created_at);
  expectType<unknown>(runtimeRow.payload);
  // @ts-expect-error generated payload should remain unknown
  expectType<{ active: boolean }>(runtimeRow.payload);
  expectType<Uint8Array>(runtimeRow.blob);
  // @ts-expect-error generated blob should not widen to string
  expectType<string>(runtimeRow.blob);
}

void verifyInference;
