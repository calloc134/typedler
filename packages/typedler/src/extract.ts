import { createHash } from "node:crypto";
import { extname } from "node:path";

import type {
  AnalyzeRequest,
  AstNode,
  CallExpressionNode,
  ComparableTypeAnnotationNode,
  ExistingTypeAnnotation,
  ExpressionNode,
  ExportNamedDeclarationNode,
  FrontendExpr,
  HostKind,
  IdentifierNode,
  LiteralValue,
  LiteralNode,
  MemberExpressionNode,
  MemberProperty,
  NormalizedRuleConfig,
  ObjectKey,
  PropertyNode,
  ProgramNode,
  QueryCandidate,
  RuntimeProfile,
  RuleTarget,
  SourceCodeLike,
  SourceLanguage,
  SourceSpan,
  StaticValue,
  TaggedTemplateExpressionNode,
  TemplateLiteralNode,
  TemplateLiteralPayload,
  TSTypeNode,
  TSTypeParameterInstantiationNode,
  TSPropertySignatureNode,
  TypeAnnotationSite,
  TypeAnnotationUnsupportedReason,
  UnaryExpressionNode,
  VariableDeclarationNode,
  VariableDeclaratorNode,
} from "./types.js";

const PROTOCOL_VERSION = 2;

type TopLevelConstBindings = Map<string, FrontendExpr>;

interface BuildAnalyzeRequestOptions {
  program: ProgramNode;
  taggedTemplates: TaggedTemplateExpressionNode[];
  sourceCode: SourceCodeLike;
  filename: string;
  config: NormalizedRuleConfig;
}

interface SerializeExpressionContext {
  topLevelConsts: ReadonlyMap<string, FrontendExpr> | null;
}

interface UnsupportedComparableTypeAnnotation {
  kind: "unsupported";
  reason: TypeAnnotationUnsupportedReason;
}

type ComparableTypeAnnotationSerialization =
  | ComparableTypeAnnotationNode
  | UnsupportedComparableTypeAnnotation;

type MatchedTarget =
  | {
      kind: "tag";
      host: HostKind;
      runtimeProfile: RuntimeProfile;
      name: string;
      span: SourceSpan;
      helperReceiver?: string;
    }
  | {
      kind: "wrapper";
      host: HostKind;
      runtimeProfile: RuntimeProfile;
      name: string;
      span: SourceSpan;
      maxDepth: number;
      helperReceiver?: string;
    };

export function buildAnalyzeRequest({
  program,
  taggedTemplates,
  sourceCode,
  filename,
  config,
}: BuildAnalyzeRequestOptions): AnalyzeRequest {
  const topLevelConsts = collectTopLevelConstBindings(program);
  const candidates: QueryCandidate[] = [];

  for (const taggedTemplate of taggedTemplates) {
    const candidate = buildCandidate({
      taggedTemplate,
      sourceCode,
      targets: config.targets,
      topLevelConsts,
      candidateId: `candidate-${candidates.length + 1}`,
    });

    if (candidate !== null) {
      candidates.push(candidate);
    }
  }

  return {
    protocol_version: PROTOCOL_VERSION,
    file: {
      path: filename,
      language: inferSourceLanguage(filename),
      text_digest: `sha256:${createHash("sha256").update(getFullText(sourceCode)).digest("hex")}`,
    },
    db_mode: config.dbMode,
    candidates,
  };
}

export function inferSourceLanguage(filename: string): SourceLanguage {
  switch (extname(filename)) {
    case ".js":
    case ".mjs":
    case ".cjs":
      return "java_script";
    case ".jsx":
      return "java_script_react";
    case ".ts":
    case ".mts":
    case ".cts":
      return "type_script";
    case ".tsx":
      return "type_script_react";
    default:
      return "unknown";
  }
}

export function collectTopLevelConstBindings(program: ProgramNode): TopLevelConstBindings {
  const bindings: TopLevelConstBindings = new Map();

  for (const declaration of topLevelConstDeclarations(program.body ?? [])) {
    const declarationId = declaration.id;
    if (!isIdentifierNode(declarationId) || declaration.init == null) {
      continue;
    }

    const expression = serializeExpression(declaration.init, { topLevelConsts: bindings });
    if (staticValueFromFrontendExpr(expression) !== null) {
      bindings.set(declarationId.name, expression);
    }
  }

  return bindings;
}

function topLevelConstDeclarations(statements: readonly AstNode[]): VariableDeclaratorNode[] {
  const declarations: VariableDeclaratorNode[] = [];

  for (const statement of statements) {
    const declaration =
      isExportNamedDeclarationNode(statement) ? statement.declaration : statement;

    if (!isVariableDeclarationNode(declaration) || declaration.kind !== "const") {
      continue;
    }

    declarations.push(...(declaration.declarations ?? []));
  }

  return declarations;
}

function buildCandidate({
  taggedTemplate,
  sourceCode,
  targets,
  topLevelConsts,
  candidateId,
}: {
  taggedTemplate: TaggedTemplateExpressionNode;
  sourceCode: SourceCodeLike;
  targets: RuleTarget[];
  topLevelConsts: TopLevelConstBindings;
  candidateId: string;
}): QueryCandidate | null {
  const matchedTarget = matchTarget(taggedTemplate, targets, sourceCode);
  if (matchedTarget === null) {
    return null;
  }

  const template = serializeTemplate(taggedTemplate.quasi, topLevelConsts);
  const sqlSpan = toSpan(taggedTemplate);

  if (matchedTarget.kind === "wrapper") {
    return {
      id: candidateId,
      host: matchedTarget.host,
      runtime_profile: matchedTarget.runtimeProfile,
      entrypoint: {
        kind: "wrapper",
        name: matchedTarget.name,
        span: matchedTarget.span,
        max_depth: matchedTarget.maxDepth,
        helper_receiver: matchedTarget.helperReceiver ?? undefined,
      },
      annotation_site: serializeAnnotationSite(taggedTemplate, sourceCode),
      sql_span: sqlSpan,
      template,
    };
  }

  return {
    id: candidateId,
    host: matchedTarget.host,
    runtime_profile: matchedTarget.runtimeProfile,
    entrypoint: {
      kind: "tag",
      name: matchedTarget.name,
      span: matchedTarget.span,
      helper_receiver: matchedTarget.helperReceiver ?? undefined,
    },
    annotation_site: serializeAnnotationSite(taggedTemplate, sourceCode),
    sql_span: sqlSpan,
    template,
  };
}

function serializeAnnotationSite(
  taggedTemplate: TaggedTemplateExpressionNode,
  sourceCode: SourceCodeLike,
): TypeAnnotationSite {
  const typeArguments = taggedTemplate.typeArguments ?? null;
  return {
    tag_span: toSpan(taggedTemplate.tag),
    type_argument_span: typeArguments ? toSpan(typeArguments) : undefined,
    type_argument_text: typeArguments ? getNodeText(sourceCode, typeArguments) : undefined,
    existing_annotation: typeArguments
      ? serializeExistingTypeAnnotation(typeArguments)
      : undefined,
  };
}

function serializeExistingTypeAnnotation(
  typeArguments: TSTypeParameterInstantiationNode,
): ExistingTypeAnnotation {
  const params = typeArguments.params ?? [];
  if (params.length !== 1) {
    return unsupportedExistingAnnotation("unsupported_type_argument_arity");
  }

  const comparable = serializeComparableTypeAnnotationNode(params[0], { topLevel: true });
  if (comparable === null) {
    return unsupportedExistingAnnotation("unsupported_syntax");
  }

  if (comparable.kind === "unsupported") {
    return {
      kind: "unsupported",
      version: "v1",
      reason: comparable.reason,
    };
  }

  if (comparable.kind !== "object") {
    return unsupportedExistingAnnotation("non_object_root");
  }

  return {
    kind: "comparable",
    version: "v1",
    properties: comparable.properties,
  };
}

function unsupportedExistingAnnotation(reason: TypeAnnotationUnsupportedReason): ExistingTypeAnnotation {
  return {
    kind: "unsupported",
    version: "v1",
    reason,
  };
}

function serializeComparableTypeAnnotationNode(
  node: TSTypeNode | null | undefined,
  context: { topLevel?: boolean } = {},
): ComparableTypeAnnotationSerialization | null {
  if (node == null) {
    return null;
  }

  switch (node.type) {
    case "TSTypeLiteral":
      return serializeComparableTypeLiteral(node);
    case "TSUnionType": {
      const members = [];
      for (const member of node.types ?? []) {
        const serialized = serializeComparableTypeAnnotationNode(member);
        if (serialized == null) {
          return null;
        }
        if (serialized.kind === "unsupported") {
          return serialized;
        }
        members.push(serialized);
      }
      return { kind: "union", members };
    }
    case "TSArrayType": {
      const element = serializeComparableTypeAnnotationNode(node.elementType);
      if (element == null || element.kind === "unsupported") {
        return element;
      }
      return { kind: "array", element };
    }
    case "TSParenthesizedType":
      return serializeComparableTypeAnnotationNode(node.typeAnnotation, context);
    case "TSLiteralType":
      return serializeComparableLiteralType(node.literal);
    case "TSStringKeyword":
      return keywordType("string");
    case "TSNumberKeyword":
      return keywordType("number");
    case "TSBooleanKeyword":
      return keywordType("boolean");
    case "TSNullKeyword":
      return keywordType("null");
    case "TSUnknownKeyword":
      return keywordType("unknown");
    case "TSVoidKeyword":
      return keywordType("void");
    case "TSBigIntKeyword":
      return keywordType("bigint");
    case "TSTypeReference":
      return serializeComparableTypeReference(node);
    case "TSIntersectionType":
      return { kind: "unsupported", reason: "intersection_type" };
    case "TSConditionalType":
      return { kind: "unsupported", reason: "conditional_type" };
    case "TSIndexedAccessType":
      return { kind: "unsupported", reason: "indexed_access_type" };
    case "TSMappedType":
      return { kind: "unsupported", reason: "mapped_type" };
    case "TSTupleType":
      return { kind: "unsupported", reason: "tuple_type" };
    case "TSFunctionType":
    case "TSConstructorType":
      return { kind: "unsupported", reason: "function_type" };
    default:
      return { kind: "unsupported", reason: "unsupported_syntax" };
  }
}

function serializeComparableTypeLiteral(
  node: TSTypeNode,
): ComparableTypeAnnotationSerialization | null {
  if (node.type !== "TSTypeLiteral") {
    return { kind: "unsupported", reason: "unsupported_syntax" };
  }

  const properties: Extract<ComparableTypeAnnotationNode, { kind: "object" }>["properties"] = [];

  for (const member of node.members ?? []) {
    if (!isTSPropertySignatureNode(member)) {
      return { kind: "unsupported", reason: "unsupported_member" };
    }
    if (member.computed) {
      return { kind: "unsupported", reason: "unsupported_property_key" };
    }
    if (member.typeAnnotation == null) {
      return { kind: "unsupported", reason: "missing_property_type" };
    }

    const name = serializeTypePropertyKey(member.key);
    if (name === null) {
      return { kind: "unsupported", reason: "unsupported_property_key" };
    }

    const annotation = serializeComparableTypeAnnotationNode(member.typeAnnotation.typeAnnotation);
    if (annotation == null) {
      return null;
    }
    if (annotation.kind === "unsupported") {
      return annotation;
    }

    properties.push({
      name,
      optional: Boolean(member.optional),
      annotation,
    });
  }

  return { kind: "object", properties };
}

function serializeTypePropertyKey(node: AstNode | null | undefined): string | null {
  if (isIdentifierNode(node)) {
    return node.name;
  }

  if (isLiteralNode(node) && typeof node.value === "string") {
    return node.value;
  }

  return null;
}

function serializeComparableLiteralType(
  node: AstNode | null | undefined,
): ComparableTypeAnnotationSerialization {
  if (isLiteralNode(node)) {
    switch (typeof node.value) {
      case "string":
        return { kind: "string_literal", value: node.value };
      case "number":
        return {
          kind: "number_literal",
          raw: node.raw ?? String(node.value),
        };
      case "boolean":
        return { kind: "boolean_literal", value: node.value };
      default:
        if (node.value === null) {
          return keywordType("null");
        }
        return { kind: "unsupported", reason: "unsupported_literal" };
    }
  }

  if (isUnaryExpressionNode(node) && isLiteralNode(node.argument) && typeof node.argument.value === "number") {
    if (node.operator !== "-" || node.prefix !== true) {
      return { kind: "unsupported", reason: "unsupported_literal" };
    }

    return {
      kind: "number_literal",
      raw: node.raw ?? `-${node.argument.raw ?? String(node.argument.value)}`,
    };
  }

  return { kind: "unsupported", reason: "unsupported_literal" };
}

function serializeComparableTypeReference(
  node: TSTypeNode,
): ComparableTypeAnnotationSerialization | null {
  if (node.type !== "TSTypeReference") {
    return { kind: "unsupported", reason: "unsupported_syntax" };
  }

  const referenceName = readTypeReferenceName(node.typeName);
  if (referenceName == null) {
    return { kind: "unsupported", reason: "qualified_reference" };
  }

  if (referenceName === "Uint8Array") {
    return serializeBuiltinReference("uint8_array", node.typeArguments);
  }

  if (referenceName === "Record") {
    return serializeBuiltinReference("record", node.typeArguments);
  }

  if (referenceName === "Date") {
    return serializeBuiltinReference("date", node.typeArguments);
  }

  return { kind: "unsupported", reason: "named_reference" };
}

function serializeBuiltinReference(
  name: "record" | "uint8_array" | "date",
  typeArguments: TSTypeParameterInstantiationNode | null | undefined,
): ComparableTypeAnnotationSerialization | null {
  const serializedArguments: ComparableTypeAnnotationNode[] = [];
  for (const argument of typeArguments?.params ?? []) {
    const serialized = serializeComparableTypeAnnotationNode(argument);
    if (serialized == null) {
      return null;
    }
    if (serialized.kind === "unsupported") {
      return serialized;
    }
    serializedArguments.push(serialized);
  }

  if (name === "uint8_array" && serializedArguments.length !== 0) {
    return { kind: "unsupported", reason: "unsupported_builtin_reference" };
  }

  if (name === "record" && serializedArguments.length !== 2) {
    return { kind: "unsupported", reason: "unsupported_builtin_reference" };
  }

  if (name === "date" && serializedArguments.length !== 0) {
    return { kind: "unsupported", reason: "unsupported_builtin_reference" };
  }

  return {
    kind: "builtin_reference",
    name,
    type_arguments: serializedArguments,
  };
}

function readTypeReferenceName(typeName: AstNode | null | undefined): string | null {
  if (isIdentifierNode(typeName)) {
    return typeName.name;
  }

  return null;
}

function keywordType(
  keyword: Extract<ComparableTypeAnnotationNode, { kind: "keyword" }>["keyword"],
): Extract<ComparableTypeAnnotationNode, { kind: "keyword" }> {
  return {
    kind: "keyword",
    keyword,
  };
}

function matchTarget(
  taggedTemplate: TaggedTemplateExpressionNode,
  targets: RuleTarget[],
  sourceCode: SourceCodeLike,
): MatchedTarget | null {
  for (const target of targets) {
    if (target.kind !== "wrapper") {
      continue;
    }

    const wrapperCall = findWrapperCall(taggedTemplate.parent, target.maxDepth);
    if (wrapperCall === null) {
      continue;
    }

    const wrapperName = normalizeTargetText(getNodeText(sourceCode, wrapperCall.callee));
    if (wrapperName !== target.name) {
      continue;
    }

    return {
      kind: "wrapper",
      host: target.host,
      runtimeProfile: target.runtimeProfile,
      name: wrapperName,
      span: toSpan(wrapperCall.callee),
      maxDepth: target.maxDepth,
      helperReceiver: getHelperReceiverName(taggedTemplate.tag),
    };
  }

  for (const target of targets) {
    if (target.kind !== "tag") {
      continue;
    }

    const tagName = normalizeTargetText(getNodeText(sourceCode, taggedTemplate.tag));
    if (tagName !== target.name) {
      continue;
    }

    return {
      kind: "tag",
      host: target.host,
      runtimeProfile: target.runtimeProfile,
      name: tagName,
      span: toSpan(taggedTemplate.tag),
      helperReceiver: getHelperReceiverName(taggedTemplate.tag),
    };
  }

  return null;
}

function findWrapperCall(node: AstNode | undefined, maxDepth: number): CallExpressionNode | null {
  if (node == null) {
    return null;
  }

  if (isCallExpressionNode(node)) {
    return node;
  }

  if (maxDepth <= 0) {
    return null;
  }

  return findWrapperCall(node.parent, maxDepth - 1);
}

function serializeTemplate(
  templateLiteral: TemplateLiteralNode,
  topLevelConsts: TopLevelConstBindings,
): TemplateLiteralPayload {
  return {
    quasis: (templateLiteral.quasis ?? []).map((quasi) => ({
      cooked: quasi.value?.cooked ?? "",
      raw: quasi.value?.raw ?? "",
      span: toSpan(quasi),
    })),
    interpolations: (templateLiteral.expressions ?? []).map((expression, index) => {
      const serializedExpression = serializeExpression(expression, { topLevelConsts });
      return {
        index,
        span: toSpan(expression),
        expression: serializedExpression,
        static_value: staticValueFromFrontendExpr(serializedExpression) ?? undefined,
      };
    }),
  };
}

export function serializeExpression(
  node: ExpressionNode | null | undefined,
  context: SerializeExpressionContext = { topLevelConsts: null },
): FrontendExpr {
  if (node == null) {
    return unknownExpression({ type: "Unknown", range: [0, 0] }, "non_serializable_syntax");
  }

  const unwrappedNode = unwrapTransparentExpression(node);
  if (unwrappedNode !== node) {
    return serializeExpression(unwrappedNode, context);
  }

  switch (node.type) {
    case "Literal":
      return serializeLiteral(node);
    case "Identifier": {
      const folded = context.topLevelConsts?.get(node.name);
      if (folded !== undefined) {
        return cloneSerializable(folded);
      }

      return {
        kind: "identifier",
        name: node.name,
        span: toSpan(node),
      };
    }
    case "UnaryExpression":
      return serializeUnaryExpression(node);
    case "ArrayExpression":
      return {
        kind: "array",
        items: node.elements.map((item) => {
          if (item == null) {
            return unknownExpression(node, "non_serializable_syntax");
          }

          if (item.type === "SpreadElement") {
            return unknownExpression(item, "non_serializable_syntax");
          }

          return serializeExpression(item, context);
        }),
        span: toSpan(node),
      };
    case "ObjectExpression": {
      const properties = [];
      for (const property of node.properties ?? []) {
        if (!isPropertyNode(property) || property.kind !== "init" || property.computed) {
          return unknownExpression(property, "non_serializable_syntax");
        }

        const key = serializeObjectKey(property.key);
        if (key === null) {
          return unknownExpression(property.key, "non_serializable_syntax");
        }

        const valueNode = property.shorthand ? property.key : property.value;
        properties.push({
          key,
          value: serializeExpression(valueNode, context),
          span: toSpan(property),
        });
      }

      return {
        kind: "object",
        properties,
        span: toSpan(node),
      };
    }
    case "MemberExpression":
      return serializeMemberExpression(node, context);
    case "CallExpression":
      return serializeCallExpression(node, context);
    case "TemplateLiteral":
    case "ChainExpression":
    default:
      return unknownExpression(node, "unsupported_syntax");
  }
}

function unwrapTransparentExpression(node: ExpressionNode): ExpressionNode {
  let current = node;

  while (current != null) {
    switch (current.type) {
      case "ParenthesizedExpression":
        current = current.expression;
        continue;
      case "TSAsExpression":
      case "TSSatisfiesExpression":
      case "TSTypeAssertion":
      case "TSNonNullExpression":
        current = current.expression;
        continue;
      default:
        return current;
    }
  }

  return node;
}

function serializeLiteral(node: LiteralNode): FrontendExpr {
  if (node.value === null) {
    return literalExpression({ kind: "null" }, node);
  }

  switch (typeof node.value) {
    case "boolean":
      return literalExpression({ kind: "boolean", value: node.value }, node);
    case "string":
      return literalExpression({ kind: "string", value: node.value }, node);
    case "number":
      return literalExpression(
        {
          kind: "number",
          value: {
            raw: node.raw ?? String(node.value),
          },
        },
        node,
      );
    case "bigint":
      return literalExpression(
        {
          kind: "big_int",
          value: String(node.value),
        },
        node,
      );
    default:
      if (typeof node.bigint === "string") {
        return literalExpression(
          {
            kind: "big_int",
            value: node.bigint.replace(/n$/, ""),
          },
          node,
        );
      }

      return unknownExpression(node, "non_serializable_syntax");
  }
}

function serializeUnaryExpression(node: UnaryExpressionNode): FrontendExpr {
  if (node.operator !== "-" || node.prefix !== true) {
    return unknownExpression(node, "unsupported_syntax");
  }

  if (node.argument.type !== "Literal") {
    return unknownExpression(node, "unsupported_syntax");
  }

  if (typeof node.argument.value === "number") {
    return literalExpression(
      {
        kind: "number",
        value: {
          raw: node.raw ?? `-${node.argument.raw ?? String(node.argument.value)}`,
        },
      },
      node,
    );
  }

  if (typeof node.argument.bigint === "string") {
    return literalExpression(
      {
        kind: "big_int",
        value: `-${node.argument.bigint.replace(/n$/, "")}`,
      },
      node,
    );
  }

  return unknownExpression(node, "unsupported_syntax");
}

function serializeMemberExpression(
  node: MemberExpressionNode,
  context: SerializeExpressionContext,
): FrontendExpr {
  const object = serializeExpression(node.object, context);
  const property: MemberProperty | null = node.computed
    ? {
        kind: "computed",
        expression: serializeExpression(node.property, context),
        span: toSpan(node.property),
      }
    : node.property.type === "Identifier"
      ? {
          kind: "identifier",
          name: node.property.name,
          span: toSpan(node.property),
        }
      : null;

  if (property === null) {
    return unknownExpression(node, "non_serializable_syntax");
  }

  return {
    kind: "member",
    object,
    property,
    optional: Boolean(node.optional),
    span: toSpan(node),
  };
}

function serializeCallExpression(
  node: CallExpressionNode,
  context: SerializeExpressionContext,
): FrontendExpr {
  if (node.optional) {
    return unknownExpression(node, "unsupported_syntax");
  }

  return {
    kind: "call",
    callee: serializeExpression(node.callee, context),
    arguments: (node.arguments ?? []).map((argument) => {
      if (argument.type === "SpreadElement") {
        return {
          spread: true,
          expression: serializeExpression(argument.argument, context),
          span: toSpan(argument),
        };
      }

      return {
        spread: false,
        expression: serializeExpression(argument, context),
        span: toSpan(argument),
      };
    }),
    span: toSpan(node),
  };
}

function literalExpression(value: LiteralValue, node: AstNode): FrontendExpr {
  return {
    kind: "literal",
    value: {
      kind: "literal",
      value,
    },
    span: toSpan(node),
  };
}

function unknownExpression(
  node: AstNode,
  reason: Extract<FrontendExpr, { kind: "unknown" }>["reason"],
): FrontendExpr {
  return {
    kind: "unknown",
    reason,
    span: toSpan(node),
    text: undefined,
  };
}

function serializeObjectKey(key: ExpressionNode): ObjectKey | null {
  if (key.type === "Identifier") {
    return {
      kind: "identifier",
      value: key.name,
    };
  }

  if (key.type === "Literal") {
    return {
      kind: "string",
      value: String(key.value),
    };
  }

  return null;
}

function staticValueFromFrontendExpr(expression: FrontendExpr): StaticValue | null {
  switch (expression.kind) {
    case "literal":
      return cloneSerializable(expression.value);
    case "array": {
      const items = [];
      for (const item of expression.items) {
        const staticValue = staticValueFromFrontendExpr(item);
        if (staticValue === null) {
          return null;
        }
        items.push(staticValue);
      }
      return { kind: "array", value: items };
    }
    case "object": {
      const fields = [];
      for (const property of expression.properties) {
        const fieldValue = staticValueFromFrontendExpr(property.value);
        if (fieldValue === null) {
          return null;
        }

        fields.push({
          key: property.key.value,
          value: fieldValue,
        });
      }
      return { kind: "object", value: fields };
    }
    default:
      return null;
  }
}

function getHelperReceiverName(tagExpression: ExpressionNode): string | undefined {
  if (tagExpression.type === "Identifier") {
    return undefined;
  }

  if (
    tagExpression.type === "MemberExpression" &&
    tagExpression.computed === false &&
    tagExpression.property.type === "Identifier"
  ) {
    return tagExpression.property.name;
  }

  return undefined;
}

function isCallExpressionNode(node: AstNode | null | undefined): node is CallExpressionNode {
  return node?.type === "CallExpression";
}

function isExportNamedDeclarationNode(
  node: AstNode | null | undefined,
): node is ExportNamedDeclarationNode {
  return node?.type === "ExportNamedDeclaration";
}

function isIdentifierNode(node: AstNode | null | undefined): node is IdentifierNode {
  return node?.type === "Identifier";
}

function isLiteralNode(node: AstNode | null | undefined): node is LiteralNode {
  return node?.type === "Literal";
}

function isPropertyNode(node: AstNode | null | undefined): node is PropertyNode {
  return node?.type === "Property";
}

function isTSPropertySignatureNode(
  node: AstNode | null | undefined,
): node is TSPropertySignatureNode {
  return node?.type === "TSPropertySignature";
}

function isUnaryExpressionNode(node: AstNode | null | undefined): node is UnaryExpressionNode {
  return node?.type === "UnaryExpression";
}

function isVariableDeclarationNode(
  node: AstNode | null | undefined,
): node is VariableDeclarationNode {
  return node?.type === "VariableDeclaration";
}

function normalizeTargetText(text: string): string {
  return text.replace(/^this\./, "");
}

function getNodeText(sourceCode: SourceCodeLike, node: AstNode): string {
  if (typeof sourceCode.getText === "function") {
    return sourceCode.getText(node);
  }

  const range = node.range ?? [0, 0];
  return getFullText(sourceCode).slice(range[0], range[1]);
}

function getFullText(sourceCode: SourceCodeLike): string {
  if (typeof sourceCode.text === "string") {
    return sourceCode.text;
  }

  if (typeof sourceCode.getText === "function") {
    return sourceCode.getText();
  }

  return "";
}

function toSpan(node: AstNode | null | undefined): SourceSpan {
  const range = node?.range;

  return {
    start: range?.[0] ?? 0,
    end: range?.[1] ?? 0,
  };
}

function cloneSerializable<T>(value: T): T {
  return structuredClone(value);
}
