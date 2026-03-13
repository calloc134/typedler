import { test } from "vitest";
import assert from "node:assert/strict";

import { createCheckSqlRule } from "../src/index.ts";
import type { AnalyzeRequest, FrontendExpr, RuleReportDescriptor } from "../src/types.ts";
import {
  makeArrayExpression,
  createSourceCode,
  makeCall,
  makeContext,
  makeExpressionStatement,
  makeExportNamedDeclaration,
  makeIdentifier,
  makeLiteral,
  makeMember,
  makeProgram,
  makeTaggedTemplate,
  makeTemplateElement,
  makeTsAsExpression,
  makeTypeArray,
  makeTypeArguments,
  makeTypeKeyword,
  makeTypeLiteral,
  makeTypeLiteralProperty,
  makeTypeReference,
  makeTypeUnion,
  makeVariableDeclaration,
  makeVariableDeclarator,
} from "./helpers.ts";

function getOnlyCandidate(requests: AnalyzeRequest[]): AnalyzeRequest["candidates"][number] {
  const request = requests[0];
  assert.ok(request);
  const candidate = request.candidates[0];
  assert.ok(candidate);
  return candidate;
}

function getOnlyHelperArgumentExpression(requests: AnalyzeRequest[]): FrontendExpr {
  const candidate = getOnlyCandidate(requests);
  const interpolation = candidate.template.interpolations[0];
  assert.ok(interpolation);
  assert.equal(interpolation.expression.kind, "call");
  const argument = interpolation.expression.arguments[0];
  assert.ok(argument);
  return argument.expression;
}

function getOnlyHelperArgumentLiteral(
  requests: AnalyzeRequest[],
): Extract<FrontendExpr, { kind: "literal" }> {
  const expression = getOnlyHelperArgumentExpression(requests);
  assert.equal(expression.kind, "literal");
  return expression;
}

function getOnlyHelperArgumentArray(
  requests: AnalyzeRequest[],
): Extract<FrontendExpr, { kind: "array" }> {
  const expression = getOnlyHelperArgumentExpression(requests);
  assert.equal(expression.kind, "array");
  return expression;
}

function getOnlyReport(reports: RuleReportDescriptor[]): RuleReportDescriptor {
  const report = reports[0];
  assert.ok(report);
  return report;
}

test("rule extracts direct tag candidates and folds top-level const helper arguments", () => {
  const source = [
    "const table = 'users';",
    "sql`select * from ${sql.identifier(table)}`;",
    "",
  ].join("\n");
  const sourceCode = createSourceCode(source);

  const tableId = makeIdentifier("table", [6, 11]);
  const tableLiteral = makeLiteral("users", "'users'", [14, 21]);
  const tableDecl = makeVariableDeclaration(
    "const",
    [makeVariableDeclarator(tableId, tableLiteral, [0, 21])],
    [0, 22],
  );

  const sqlTag = makeIdentifier("sql", [23, 26]);
  const helperReceiver = makeIdentifier("sql", [41, 44]);
  const helperProperty = makeIdentifier("identifier", [45, 55], "identifier");
  const helperMember = makeMember(helperReceiver, helperProperty, [41, 55], "sql.identifier");
  const helperArg = makeIdentifier("table", [56, 61]);
  const helperCall = makeCall(helperMember, [helperArg], [41, 62], "sql.identifier(table)");
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [
      makeTemplateElement("select * from ", "select * from ", [27, 41]),
      makeTemplateElement("", "", [62, 62]),
    ],
    [helperCall],
    [23, 63],
    "sql`select * from ${sql.identifier(table)}`",
  );
  const program = makeProgram(
    [tableDecl, makeExpressionStatement(taggedTemplate, [23, 64])],
    [0, source.length],
  );
  tableDecl.parent = program;
  taggedTemplate.parent = program.body[1];
  program.body[1].parent = program;

  const requests: AnalyzeRequest[] = [];
  const reports: RuleReportDescriptor[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: request.candidates.map((candidate) => ({
          candidate_id: candidate.id,
          host: candidate.host,
          entrypoint: candidate.entrypoint,
          lowered: { status: "not_run", sql: null, positional_params: [], source_map: [], ir: { fragments: [] } },
          parse: { status: "not_run", baseline: "pg17", normalized_sql: null, fingerprint: null, detail: null },
          analysis: {
            status: "not_run",
            db_mode: request.db_mode,
            parameters: [],
            result_columns: [],
            cardinality: null,
            schema_fingerprint: null,
          },
          diagnostics: [],
        })),
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport(report) {
        reports.push(report);
      },
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(reports.length, 0);
  assert.equal(requests.length, 1);
  assert.equal(requests[0]!.file.language, "type_script");
  assert.equal(requests[0]!.candidates.length, 1);
  const candidate = getOnlyCandidate(requests);
  assert.equal(candidate.entrypoint.kind, "tag");
  assert.equal(candidate.entrypoint.name, "sql");
  assert.equal(candidate.entrypoint.helper_receiver, undefined);
  assert.equal(candidate.runtime_profile, "postgres_js_default");
  assert.deepEqual(candidate.annotation_site, {
    tag_span: { start: 23, end: 26 },
    type_argument_span: undefined,
    type_argument_text: undefined,
    existing_annotation: undefined,
  });
  const helperArgumentExpression = getOnlyHelperArgumentLiteral(requests);
  assert.equal(helperArgumentExpression.value.kind, "literal");
  assert.equal(helperArgumentExpression.value.value.kind, "string");
  assert.equal(helperArgumentExpression.value.value.value, "users");
});

test("rule folds top-level const helper arguments through transparent TypeScript wrappers", () => {
  const source = [
    "const table = ['oxlint_waddler_sample', 'users'] as const;",
    "sql`select * from ${sql.identifier(table)}`;",
    "",
  ].join("\n");
  const sourceCode = createSourceCode(source);

  const tableId = makeIdentifier("table", [6, 11]);
  const tableValue = makeArrayExpression(
    [
      makeLiteral("oxlint_waddler_sample", "'oxlint_waddler_sample'", [15, 38]),
      makeLiteral("users", "'users'", [40, 47]),
    ],
    [14, 48],
  );
  const tableLiteral = makeTsAsExpression(tableValue, [14, 57], "['oxlint_waddler_sample', 'users'] as const");
  const tableDecl = makeVariableDeclaration(
    "const",
    [makeVariableDeclarator(tableId, tableLiteral, [0, 57])],
    [0, 58],
  );

  const sqlTag = makeIdentifier("sql", [59, 62]);
  const helperReceiver = makeIdentifier("sql", [77, 80]);
  const helperProperty = makeIdentifier("identifier", [81, 91], "identifier");
  const helperMember = makeMember(helperReceiver, helperProperty, [77, 91], "sql.identifier");
  const helperArg = makeIdentifier("table", [92, 97]);
  const helperCall = makeCall(helperMember, [helperArg], [77, 98], "sql.identifier(table)");
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [
      makeTemplateElement("select * from ", "select * from ", [63, 77]),
      makeTemplateElement("", "", [98, 98]),
    ],
    [helperCall],
    [59, 99],
    "sql`select * from ${sql.identifier(table)}`",
  );
  const program = makeProgram(
    [tableDecl, makeExpressionStatement(taggedTemplate, [59, 100])],
    [0, source.length],
  );
  tableDecl.parent = program;
  taggedTemplate.parent = program.body[1];
  program.body[1].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  const argExpression = getOnlyHelperArgumentArray(requests);
  const firstItem = argExpression.items[0];
  const secondItem = argExpression.items[1];
  assert.ok(firstItem);
  assert.ok(secondItem);
  assert.equal(firstItem.kind, "literal");
  assert.equal(secondItem.kind, "literal");
  assert.equal(firstItem.value.kind, "literal");
  assert.equal(secondItem.value.kind, "literal");
  assert.equal(firstItem.value.value.kind, "string");
  assert.equal(secondItem.value.value.kind, "string");
  assert.equal(firstItem.value.value.value, "oxlint_waddler_sample");
  assert.equal(secondItem.value.value.value, "users");
});

test("rule folds exported top-level const helper arguments", () => {
  const source = [
    "export const seedUsers = [['alice@example.com', 'Alice', 'admin']];",
    "sql`insert into users (email, name, role) values ${sql.values(seedUsers)}`;",
    "",
  ].join("\n");
  const sourceCode = createSourceCode(source);

  const seedId = makeIdentifier("seedUsers", [13, 22]);
  const seedLiteral = makeArrayExpression(
    [
      makeArrayExpression(
        [
          makeLiteral("alice@example.com", "'alice@example.com'", [28, 47]),
          makeLiteral("Alice", "'Alice'", [49, 56]),
          makeLiteral("admin", "'admin'", [58, 65]),
        ],
        [27, 66],
      ),
    ],
    [26, 67],
  );
  const seedDeclaration = makeVariableDeclaration(
    "const",
    [makeVariableDeclarator(seedId, seedLiteral, [13, 67])],
    [7, 68],
  );
  const exportedSeedDeclaration = makeExportNamedDeclaration(seedDeclaration, [0, 68]);

  const sqlTag = makeIdentifier("sql", [69, 72]);
  const helperReceiver = makeIdentifier("sql", [118, 121]);
  const helperProperty = makeIdentifier("values", [122, 128], "values");
  const helperMember = makeMember(helperReceiver, helperProperty, [118, 128], "sql.values");
  const helperArg = makeIdentifier("seedUsers", [129, 138]);
  const helperCall = makeCall(helperMember, [helperArg], [118, 139], "sql.values(seedUsers)");
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [
      makeTemplateElement("insert into users (email, name, role) values ", "insert into users (email, name, role) values ", [73, 118]),
      makeTemplateElement("", "", [139, 139]),
    ],
    [helperCall],
    [69, 140],
    "sql`insert into users (email, name, role) values ${sql.values(seedUsers)}`",
  );

  const program = makeProgram(
    [
      exportedSeedDeclaration,
      makeExpressionStatement(taggedTemplate, [69, 141]),
    ],
    [0, source.length],
  );
  exportedSeedDeclaration.parent = program;
  taggedTemplate.parent = program.body[1];
  program.body[1].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  const argExpression = getOnlyHelperArgumentArray(requests);
  const firstRow = argExpression.items[0];
  assert.ok(firstRow);
  assert.equal(firstRow.kind, "array");
  const firstValue = firstRow.items[0];
  assert.ok(firstValue);
  assert.equal(firstValue.kind, "literal");
  assert.equal(firstValue.value.kind, "literal");
  assert.equal(firstValue.value.value.kind, "string");
  assert.equal(firstValue.value.value.value, "alice@example.com");
});

test("rule prefers wrapper targets and preserves helper receivers for member tags", () => {
  const source = "db.query(db.sql`select ${sql.default}`);";
  const sourceCode = createSourceCode(source);

  const dbObject = makeIdentifier("db", [0, 2]);
  const queryProperty = makeIdentifier("query", [3, 8], "query");
  const wrapperCallee = makeMember(dbObject, queryProperty, [0, 8], "db.query");

  const memberObject = makeIdentifier("db", [9, 11]);
  const sqlProperty = makeIdentifier("sql", [12, 15], "sql");
  const memberTag = makeMember(memberObject, sqlProperty, [9, 15], "db.sql");

  const helperReceiver = makeIdentifier("sql", [25, 28]);
  const helperProperty = makeIdentifier("default", [29, 36], "default");
  const defaultExpr = makeMember(helperReceiver, helperProperty, [25, 36], "sql.default");

  const taggedTemplate = makeTaggedTemplate(
    memberTag,
    [
      makeTemplateElement("select ", "select ", [16, 23]),
      makeTemplateElement("", "", [36, 36]),
    ],
    [defaultExpr],
    [9, 37],
    "db.sql`select ${sql.default}`",
  );

  const wrapperCall = makeCall(wrapperCallee, [taggedTemplate], [0, 38], "db.query(db.sql`select ${sql.default}`)");
  const program = makeProgram([makeExpressionStatement(wrapperCall, [0, 39])], [0, source.length]);
  wrapperCall.parent = program.body[0];
  program.body[0].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ targets: [{ wrapper: "db.query" }, { tag: "db.sql" }], dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  const candidate = getOnlyCandidate(requests);
  assert.equal(candidate.entrypoint.kind, "wrapper");
  assert.equal(candidate.entrypoint.name, "db.query");
  assert.equal(candidate.entrypoint.helper_receiver, "sql");
});

test("rule reports Rust diagnostics at Rust-provided spans", () => {
  const source = "sql`select 1`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select 1", "select 1", [4, 12])],
    [],
    [0, 13],
    "sql`select 1`",
  );
  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 14])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const reports: RuleReportDescriptor[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [
          {
            candidate_id: request.candidates[0].id,
            host: request.candidates[0].host,
            entrypoint: request.candidates[0].entrypoint,
            lowered: { status: "degraded", sql: null, positional_params: [], source_map: [], ir: { fragments: [] } },
            parse: { status: "not_run", baseline: "pg17", normalized_sql: null, fingerprint: null, detail: null },
            analysis: {
              status: "not_run",
              db_mode: request.db_mode,
              parameters: [],
              result_columns: [],
              cardinality: null,
              schema_fingerprint: null,
            },
            diagnostics: [
              {
                category: "unsupported_helper_pattern",
                severity: "warning",
                message: "helper not supported",
                primary_span: { start: 4, end: 12 },
                related_spans: [],
                notes: ["phase4 test note"],
                suggestion: null,
              },
            ],
          },
        ],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport(report) {
        reports.push(report);
      },
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(reports.length, 1);
  const report = getOnlyReport(reports);
  assert.deepEqual(report.loc, {
    start: { line: 1, column: 4 },
    end: { line: 1, column: 12 },
  });
  assert.match(report.message, /warning unsupported_helper_pattern: helper not supported/);
  assert.match(report.message, /note: phase4 test note/);
});

test("rule preserves existing tag type arguments in annotation metadata", () => {
  const source = "sql<{ id: number }>`select id from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select id from users", "select id from users", [18, 38])],
    [],
    [0, 39],
    "sql<{ id: number }>`select id from users`",
  );
  const typeArguments = makeTypeArguments([3, 18]);
  taggedTemplate.typeArguments = typeArguments;
  typeArguments.params = [
    makeTypeLiteral([makeTypeLiteralProperty("id", makeTypeKeyword("number"), [6, 16])], [4, 17]),
  ];
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 40])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  assert.deepEqual(getOnlyCandidate(requests).annotation_site, {
    tag_span: { start: 0, end: 3 },
    type_argument_span: { start: 3, end: 18 },
    type_argument_text: "<{ id: number }>",
    existing_annotation: {
      kind: "comparable",
      version: "v1",
      properties: [
        {
          name: "id",
          optional: false,
          annotation: {
            kind: "keyword",
            keyword: "number",
          },
        },
      ],
    },
  });
});

test("rule treats Date as a comparable builtin reference in annotation metadata", () => {
  const source = "sql<{ createdAt: Date }>`select now() as created_at`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select now() as created_at", "select now() as created_at", [24, 50])],
    [],
    [0, 51],
    "sql<{ createdAt: Date }>`select now() as created_at`",
  );
  const typeArguments = makeTypeArguments([3, 24], "<{ createdAt: Date }>");
  taggedTemplate.typeArguments = typeArguments;
  typeArguments.params = [
    makeTypeLiteral(
      [makeTypeLiteralProperty("createdAt", makeTypeReference("Date", null, [16, 20], "Date"), [4, 20])],
      [4, 22],
    ),
  ];
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 52])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  assert.deepEqual(getOnlyCandidate(requests).annotation_site!.existing_annotation, {
    kind: "comparable",
    version: "v1",
    properties: [
      {
        name: "createdAt",
        optional: false,
        annotation: {
          kind: "builtin_reference",
          name: "date",
          type_arguments: [],
        },
      },
    ],
  });
});

test("rule marks unsupported existing type arguments explicitly in annotation metadata", () => {
  const source = "sql<UserRow>`select id from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select id from users", "select id from users", [13, 33])],
    [],
    [0, 34],
    "sql<UserRow>`select id from users`",
  );
  const typeArguments = makeTypeArguments([3, 12], "<UserRow>");
  taggedTemplate.typeArguments = typeArguments;
  typeArguments.params = [makeTypeReference("UserRow", null, [4, 11], "UserRow")];
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 35])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  assert.deepEqual(getOnlyCandidate(requests).annotation_site!.existing_annotation, {
    kind: "unsupported",
    version: "v1",
    reason: "named_reference",
  });
});

test("rule serializes nested comparable type arguments structurally", () => {
  const source = "sql<{ payload: { kind: string | null; tags: string[] } }>`select payload from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select payload from users", "select payload from users", [57, 82])],
    [],
    [0, 83],
    "sql<{ payload: { kind: string | null; tags: string[] } }>`select payload from users`",
  );
  taggedTemplate.typeArguments = makeTypeArguments(
    [3, 57],
    "<{ payload: { kind: string | null; tags: string[] } }>",
  );
  const typeArguments = taggedTemplate.typeArguments;
  assert.ok(typeArguments);
  typeArguments.params = [
    makeTypeLiteral(
      [
        makeTypeLiteralProperty(
          "payload",
          makeTypeLiteral(
            [
              makeTypeLiteralProperty(
                "kind",
                makeTypeUnion([makeTypeKeyword("string"), makeTypeKeyword("null")], [22, 35]),
                [14, 35],
              ),
              makeTypeLiteralProperty(
                "tags",
                makeTypeArray(makeTypeKeyword("string"), [43, 51]),
                [37, 51],
              ),
            ],
            [12, 53],
          ),
          [4, 53],
        ),
      ],
      [4, 55],
    ),
  ];
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 84])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const requests: AnalyzeRequest[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      requests.push(request);
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport() {},
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(requests.length, 1);
  assert.deepEqual(getOnlyCandidate(requests).annotation_site!.existing_annotation, {
    kind: "comparable",
    version: "v1",
    properties: [
      {
        name: "payload",
        optional: false,
        annotation: {
          kind: "object",
          properties: [
            {
              name: "kind",
              optional: false,
              annotation: {
                kind: "union",
                members: [
                  { kind: "keyword", keyword: "string" },
                  { kind: "keyword", keyword: "null" },
                ],
              },
            },
            {
              name: "tags",
              optional: false,
              annotation: {
                kind: "array",
                element: { kind: "keyword", keyword: "string" },
              },
            },
          ],
        },
      },
    ],
  });
});

test("rule reports Rust insertion suggestions as Oxlint suggestions and fixes", () => {
  const source = "sql`select id from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select id from users", "select id from users", [4, 24])],
    [],
    [0, 25],
    "sql`select id from users`",
  );
  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 26])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const reports: RuleReportDescriptor[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [
          {
            candidate_id: request.candidates[0].id,
            host: request.candidates[0].host,
            entrypoint: request.candidates[0].entrypoint,
            lowered: { status: "lowered", sql: "select id from users", positional_params: [], source_map: [], ir: { fragments: [] } },
            parse: { status: "parsed", baseline: "pg17", normalized_sql: "select id from users", fingerprint: "deadbeef", detail: null },
            analysis: {
              status: "succeeded",
              db_mode: request.db_mode,
              parameters: [],
              result_columns: [{ name: "id", ts_type: "string", nullable: false }],
              cardinality: "zero_or_more",
              schema_fingerprint: "fixture",
            },
            diagnostics: [
              {
                category: "missing_type_annotation",
                severity: "error",
                message: "supported Waddler query is missing a validated row type annotation",
                primary_span: { start: 0, end: 3 },
                related_spans: [],
                notes: ["expected: {\n  id: string;\n}", "actual: no row type annotation"],
                suggestion: {
                  message: "Insert inferred row type annotation",
                  replacement: "<{\n  id: string;\n}>",
                  span: { start: 3, end: 3 },
                },
              },
            ],
          },
        ],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport(report) {
        reports.push(report);
      },
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(reports.length, 1);
  const report = getOnlyReport(reports);
  assert.equal(report.suggest?.length, 1);
  assert.ok(report.fix);
  const fixed = report.fix({
    replaceTextRange(range, text) {
      return { range, text };
    },
  });
  assert.deepEqual(fixed, { range: [3, 3], text: "<{\n  id: string;\n}>" });
  assert.ok(report.suggest);
  const applied = report.suggest[0]!.fix({
    replaceTextRange(range, text) {
      return { range, text };
    },
  });
  assert.deepEqual(applied, { range: [3, 3], text: "<{\n  id: string;\n}>" });
  assert.match(
    report.message,
    /error missing_type_annotation: supported Waddler query is missing a validated row type annotation/,
  );
  assert.ok(report.message.includes("note: expected: {\n  id: string;\n}"));
  assert.ok(report.message.includes("note: actual: no row type annotation"));
});

test("rule reports Rust replacement suggestions as Oxlint suggestions and fixes", () => {
  const source = "sql<{ id: number }>`select id from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select id from users", "select id from users", [19, 39])],
    [],
    [0, 40],
    "sql<{ id: number }>`select id from users`",
  );
  const typeArguments = makeTypeArguments([3, 19], "<{ id: number }>");
  taggedTemplate.typeArguments = typeArguments;
  typeArguments.params = [
    makeTypeLiteral([makeTypeLiteralProperty("id", makeTypeKeyword("number"), [6, 16])], [4, 18]),
  ];
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 41])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const reports: RuleReportDescriptor[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [
          {
            candidate_id: request.candidates[0].id,
            host: request.candidates[0].host,
            entrypoint: request.candidates[0].entrypoint,
            lowered: { status: "lowered", sql: "select id from users", positional_params: [], source_map: [], ir: { fragments: [] } },
            parse: { status: "parsed", baseline: "pg17", normalized_sql: "select id from users", fingerprint: "deadbeef", detail: null },
            analysis: {
              status: "succeeded",
              db_mode: request.db_mode,
              parameters: [],
              result_columns: [{ name: "id", ts_type: "string", nullable: false }],
              cardinality: "zero_or_more",
              schema_fingerprint: "fixture",
            },
            diagnostics: [
              {
                category: "incorrect_type_annotation",
                severity: "error",
                message: "supported Waddler query has an incorrect row type annotation",
                primary_span: { start: 3, end: 19 },
                related_spans: [],
                notes: ["expected: {\\n  id: string;\\n}", "actual: { id: number }"],
                suggestion: {
                  message: "Replace with inferred row type annotation",
                  replacement: "<{\n  id: string;\n}>",
                  span: { start: 3, end: 19 },
                },
              },
            ],
          },
        ],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport(report) {
        reports.push(report);
      },
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(reports.length, 1);
  const report = getOnlyReport(reports);
  assert.equal(report.suggest?.length, 1);
  assert.ok(report.fix);
  const fixed = report.fix({
    replaceTextRange(range, text) {
      return { range, text };
    },
  });
  assert.deepEqual(fixed, { range: [3, 19], text: "<{\n  id: string;\n}>" });
  assert.ok(report.suggest);
  const applied = report.suggest[0]!.fix({
    replaceTextRange(range, text) {
      return { range, text };
    },
  });
  assert.deepEqual(applied, { range: [3, 19], text: "<{\n  id: string;\n}>" });
  assert.match(
    report.message,
    /error incorrect_type_annotation: supported Waddler query has an incorrect row type annotation/,
  );
});

test("rule reports Rust invalid-annotation replacements as Oxlint suggestions and fixes", () => {
  const source = "sql<UserRow>`select id from users`;";
  const sourceCode = createSourceCode(source);
  const sqlTag = makeIdentifier("sql", [0, 3]);
  const taggedTemplate = makeTaggedTemplate(
    sqlTag,
    [makeTemplateElement("select id from users", "select id from users", [13, 33])],
    [],
    [0, 34],
    "sql<UserRow>`select id from users`",
  );
  const typeArguments = makeTypeArguments([3, 12], "<UserRow>");
  taggedTemplate.typeArguments = typeArguments;
  typeArguments.parent = taggedTemplate;

  const program = makeProgram([makeExpressionStatement(taggedTemplate, [0, 35])], [0, source.length]);
  taggedTemplate.parent = program.body[0];
  program.body[0].parent = program;

  const reports: RuleReportDescriptor[] = [];
  const rule = createCheckSqlRule({
    runBridge(request) {
      return {
        protocol_version: request.protocol_version,
        file: request.file,
        db_mode: request.db_mode,
        results: [
          {
            candidate_id: request.candidates[0].id,
            host: request.candidates[0].host,
            entrypoint: request.candidates[0].entrypoint,
            lowered: { status: "lowered", sql: "select id from users", positional_params: [], source_map: [], ir: { fragments: [] } },
            parse: { status: "parsed", baseline: "pg17", normalized_sql: "select id from users", fingerprint: "deadbeef", detail: null },
            analysis: {
              status: "succeeded",
              db_mode: request.db_mode,
              parameters: [],
              result_columns: [{ name: "id", ts_type: "string", nullable: false }],
              cardinality: "zero_or_more",
              schema_fingerprint: "fixture",
            },
            diagnostics: [
              {
                category: "invalid_type_annotation",
                severity: "error",
                message: "supported Waddler query has a type annotation that cannot be validated soundly",
                primary_span: { start: 3, end: 12 },
                related_spans: [],
                notes: [
                  "type annotation contains named references that cannot be validated soundly in the current phase",
                ],
                suggestion: {
                  message: "Replace with inferred row type annotation",
                  replacement: "<{\n  id: string;\n}>",
                  span: { start: 3, end: 12 },
                },
              },
            ],
          },
        ],
      };
    },
  });

  const visitor = rule.create(
    makeContext({
      sourceCode,
      filename: "/repo/src/example.ts",
      options: [{ dbMode: "offline_catalog" }],
      onReport(report) {
        reports.push(report);
      },
    }),
  );

  visitor.TaggedTemplateExpression(taggedTemplate);
  visitor["Program:exit"](program);

  assert.equal(reports.length, 1);
  const report = getOnlyReport(reports);
  assert.equal(report.suggest?.length, 1);
  assert.ok(report.fix);
  const fixed = report.fix({
    replaceTextRange(range, text) {
      return { range, text };
    },
  });
  assert.deepEqual(fixed, { range: [3, 12], text: "<{\n  id: string;\n}>" });
  assert.match(
    report.message,
    /error invalid_type_annotation: supported Waddler query has a type annotation that cannot be validated soundly/,
  );
});
