export type DbMode = "live_db" | "shadow_db" | "offline_catalog";

export type HostKind = "waddler" | "postgres_js";

export type RuntimeProfile = "waddler_node_postgres_default" | "postgres_js_default";

export type SourceLanguage =
  | "java_script"
  | "java_script_react"
  | "type_script"
  | "type_script_react"
  | "unknown";

export interface SourceSpan {
  start: number;
  end: number;
}

export interface SourceFile {
  path: string;
  language: SourceLanguage;
  text_digest?: string | null;
}

export interface BridgeConfig {
  addonPath?: string;
}

export interface RuleTagTargetOption {
  tag: string;
  host?: HostKind;
  runtimeProfile?: RuntimeProfile;
  wrapper?: never;
  maxDepth?: never;
}

export interface RuleWrapperTargetOption {
  wrapper: string;
  host?: HostKind;
  runtimeProfile?: RuntimeProfile;
  maxDepth?: number;
  tag?: never;
}

export type RuleTargetOption = RuleTagTargetOption | RuleWrapperTargetOption;

export interface RuleOptionsObject {
  dbMode?: DbMode;
  targets?: RuleTargetOption[];
  bridge?: Partial<BridgeConfig>;
}

export interface TagTarget {
  kind: "tag";
  name: string;
  host: HostKind;
  runtimeProfile: RuntimeProfile;
}

export interface WrapperTarget {
  kind: "wrapper";
  name: string;
  host: HostKind;
  runtimeProfile: RuntimeProfile;
  maxDepth: number;
}

export type RuleTarget = TagTarget | WrapperTarget;

export interface NormalizedRuleConfig {
  dbMode: DbMode;
  targets: RuleTarget[];
  bridge: BridgeConfig;
}

export interface ComparableTypeAnnotationProperty {
  name: string;
  optional: boolean;
  annotation: ComparableTypeAnnotationNode;
}

export type ComparableTypeAnnotationNode =
  | {
      kind: "object";
      properties: ComparableTypeAnnotationProperty[];
    }
  | {
      kind: "union";
      members: ComparableTypeAnnotationNode[];
    }
  | {
      kind: "array";
      element: ComparableTypeAnnotationNode;
    }
  | {
      kind: "string_literal";
      value: string;
    }
  | {
      kind: "number_literal";
      raw: string;
    }
  | {
      kind: "boolean_literal";
      value: boolean;
    }
  | {
      kind: "keyword";
      keyword: "string" | "number" | "boolean" | "null" | "unknown" | "void" | "bigint";
    }
  | {
      kind: "builtin_reference";
      name: "record" | "uint8_array" | "date";
      type_arguments: ComparableTypeAnnotationNode[];
    };

export type TypeAnnotationUnsupportedReason =
  | "unsupported_type_argument_arity"
  | "non_object_root"
  | "named_reference"
  | "qualified_reference"
  | "unsupported_builtin_reference"
  | "intersection_type"
  | "conditional_type"
  | "indexed_access_type"
  | "mapped_type"
  | "tuple_type"
  | "function_type"
  | "unsupported_member"
  | "unsupported_property_key"
  | "missing_property_type"
  | "unsupported_literal"
  | "unsupported_syntax";

export type ExistingTypeAnnotation =
  | {
      kind: "comparable";
      version: "v1";
      properties: ComparableTypeAnnotationProperty[];
    }
  | {
      kind: "unsupported";
      version: "v1";
      reason: TypeAnnotationUnsupportedReason;
    };

export interface TypeAnnotationSite {
  tag_span: SourceSpan;
  type_argument_span?: SourceSpan;
  type_argument_text?: string;
  existing_annotation?: ExistingTypeAnnotation;
}

export interface TemplateChunk {
  cooked: string;
  raw: string;
  span: SourceSpan;
}

export type LiteralValue =
  | { kind: "null" }
  | { kind: "boolean"; value: boolean }
  | { kind: "string"; value: string }
  | { kind: "number"; value: { raw: string } }
  | { kind: "big_int"; value: string };

export type StaticValue =
  | {
      kind: "literal";
      value: LiteralValue;
    }
  | {
      kind: "array";
      value: StaticValue[];
    }
  | {
      kind: "object";
      value: StaticObjectField[];
    };

export interface StaticObjectField {
  key: string;
  value: StaticValue;
}

export type ObjectKey =
  | {
      kind: "identifier";
      value: string;
    }
  | {
      kind: "string";
      value: string;
    };

export interface ObjectProperty {
  key: ObjectKey;
  value: FrontendExpr;
  span: SourceSpan;
}

export type MemberProperty =
  | {
      kind: "identifier";
      name: string;
      span: SourceSpan;
    }
  | {
      kind: "computed";
      expression: FrontendExpr;
      span: SourceSpan;
    };

export interface CallArgument {
  spread: boolean;
  expression: FrontendExpr;
  span: SourceSpan;
}

export type UnknownExprReason =
  | "dynamic_value"
  | "frontend_fold_failed"
  | "non_serializable_syntax"
  | "unsupported_syntax";

export type FrontendExpr =
  | {
      kind: "literal";
      value: StaticValue;
      span: SourceSpan;
    }
  | {
      kind: "array";
      items: FrontendExpr[];
      span: SourceSpan;
    }
  | {
      kind: "object";
      properties: ObjectProperty[];
      span: SourceSpan;
    }
  | {
      kind: "identifier";
      name: string;
      span: SourceSpan;
    }
  | {
      kind: "member";
      object: FrontendExpr;
      property: MemberProperty;
      optional: boolean;
      span: SourceSpan;
    }
  | {
      kind: "call";
      callee: FrontendExpr;
      arguments: CallArgument[];
      span: SourceSpan;
    }
  | {
      kind: "unknown";
      reason: UnknownExprReason;
      span: SourceSpan;
      text?: string;
    };

export interface Interpolation {
  index: number;
  span: SourceSpan;
  expression: FrontendExpr;
  static_value?: StaticValue;
}

export interface TemplateLiteralPayload {
  quasis: TemplateChunk[];
  interpolations: Interpolation[];
}

export interface QueryEntrypointTag {
  kind: "tag";
  name: string;
  span: SourceSpan;
  helper_receiver?: string;
}

export interface QueryEntrypointWrapper {
  kind: "wrapper";
  name: string;
  span: SourceSpan;
  max_depth: number;
  helper_receiver?: string;
}

export type QueryEntrypoint = QueryEntrypointTag | QueryEntrypointWrapper;

export interface QueryCandidate {
  id: string;
  host: HostKind;
  runtime_profile: RuntimeProfile;
  entrypoint: QueryEntrypoint;
  annotation_site?: TypeAnnotationSite | null;
  sql_span: SourceSpan;
  template: TemplateLiteralPayload;
}

export interface AnalyzeRequest {
  protocol_version: number;
  file: SourceFile;
  db_mode: DbMode;
  candidates: QueryCandidate[];
}

export type DiagnosticCategory =
  | "unsupported_helper_pattern"
  | "dynamic_shape_not_enumerable"
  | "wrapper_target_not_configured"
  | "unsupported_sql_syntax"
  | "parser_version_mismatch"
  | "db_metadata_unavailable"
  | "analysis_timeout"
  | "analysis_precision_degraded"
  | "missing_type_annotation"
  | "incorrect_type_annotation"
  | "invalid_type_annotation";

export type DiagnosticSeverity = "error" | "warning" | "info";

export interface RelatedSpan {
  span: SourceSpan;
  label: string;
}

export interface DiagnosticSuggestion {
  message: string;
  replacement: string;
  span: SourceSpan;
}

export interface Diagnostic {
  category: DiagnosticCategory;
  severity: DiagnosticSeverity;
  message: string;
  primary_span: SourceSpan;
  related_spans?: RelatedSpan[];
  notes?: string[];
  suggestion?: DiagnosticSuggestion | null;
}

export interface QueryAnalysis {
  candidate_id: string;
  host: HostKind;
  entrypoint: QueryEntrypoint;
  lowered: {
    status: "not_run" | "lowered" | "degraded";
    sql?: string | null;
  };
  parse: {
    status: "not_run" | "parsed" | "unsupported_sql_syntax" | "parser_version_mismatch";
    baseline: "pg17";
    normalized_sql?: string | null;
    fingerprint?: string | null;
    detail?: string | null;
  };
  analysis: {
    status: "not_run" | "succeeded" | "db_metadata_unavailable" | "timed_out" | "precision_degraded";
    db_mode: DbMode;
  };
  diagnostics?: Diagnostic[];
}

export interface AnalyzeResponse {
  protocol_version: number;
  file: SourceFile;
  db_mode: DbMode;
  results: QueryAnalysis[];
}

export interface SourceLocation {
  line: number;
  column: number;
}

export interface SourceLocationRange {
  start: SourceLocation;
  end: SourceLocation;
}

export interface RuleFixer {
  replaceTextRange(range: [number, number], replacement: string): unknown;
}

export type RuleFix = (fixer: RuleFixer) => unknown;

export interface RuleSuggestionDescriptor {
  desc: string;
  fix: RuleFix;
}

export interface RuleReportDescriptor {
  node?: AstNode;
  message: string;
  loc?: SourceLocationRange;
  suggest?: RuleSuggestionDescriptor[];
  fix?: RuleFix;
}

export interface SourceCodeLike {
  text?: string;
  getText(node?: AstNode | null): string;
  getLocFromIndex(index: number): SourceLocation;
}

export interface RuleContextLike {
  options: readonly unknown[];
  sourceCode: SourceCodeLike;
  filename: string;
  report(descriptor: RuleReportDescriptor): void;
}

export interface CreateCheckSqlRuleOptions {
  runBridge?: AnalyzeBridgeFn;
}

export interface RuleVisitor {
  TaggedTemplateExpression(node: TaggedTemplateExpressionNode): void;
  "Program:exit"(program: ProgramNode): void;
}

export interface CheckSqlRuleModule {
  meta: {
    fixable: "code";
    hasSuggestions: true;
    schema: false;
  };
  create(context: RuleContextLike): RuleVisitor;
}

export interface CheckSqlPlugin {
  meta: {
    name: "typedler";
  };
  rules: {
    "check-sql": CheckSqlRuleModule;
  };
}

export interface NativeBridgeModule {
  analyzeRequestJson(requestJson: string): string;
}

export interface AnalyzeWithBridgeDependencies {
  loadNativeModule?: (addonPath: string) => NativeBridgeModule;
  loadPackagedNativeModule?: (packageName: string) => NativeBridgeModule;
  pathExists?: (path: import("node:fs").PathLike) => boolean;
}

export type AnalyzeBridgeFn = (request: AnalyzeRequest, bridgeConfig: BridgeConfig) => AnalyzeResponse;

export interface NodeBase {
  type: string;
  range?: [number, number];
  parent?: AstNode;
  __text?: string;
}

export interface ProgramNode extends NodeBase {
  type: "Program";
  body?: AstNode[];
}

export interface ExportNamedDeclarationNode extends NodeBase {
  type: "ExportNamedDeclaration";
  declaration?: AstNode | null;
}

export interface VariableDeclarationNode extends NodeBase {
  type: "VariableDeclaration";
  kind: string;
  declarations?: VariableDeclaratorNode[];
}

export interface VariableDeclaratorNode extends NodeBase {
  type: "VariableDeclarator";
  id?: AstNode | null;
  init?: ExpressionNode | null;
}

export interface IdentifierNode extends NodeBase {
  type: "Identifier";
  name: string;
}

export interface LiteralNode extends NodeBase {
  type: "Literal";
  value: string | number | boolean | bigint | null;
  raw?: string;
  bigint?: string;
}

export interface SpreadElementNode extends NodeBase {
  type: "SpreadElement";
  argument: ExpressionNode;
}

export interface UnaryExpressionNode extends NodeBase {
  type: "UnaryExpression";
  operator: string;
  prefix: boolean;
  argument: ExpressionNode;
  raw?: string;
}

export interface ArrayExpressionNode extends NodeBase {
  type: "ArrayExpression";
  elements: Array<ExpressionNode | SpreadElementNode | null>;
}

export interface PropertyNode extends NodeBase {
  type: "Property";
  kind: string;
  computed: boolean;
  shorthand: boolean;
  key: ExpressionNode;
  value: ExpressionNode;
}

export interface ObjectExpressionNode extends NodeBase {
  type: "ObjectExpression";
  properties?: AstNode[];
}

export interface MemberExpressionNode extends NodeBase {
  type: "MemberExpression";
  object: ExpressionNode;
  property: ExpressionNode;
  computed: boolean;
  optional?: boolean;
}

export interface CallExpressionNode extends NodeBase {
  type: "CallExpression";
  callee: ExpressionNode;
  arguments?: Array<ExpressionNode | SpreadElementNode>;
  optional?: boolean;
}

export interface TemplateElementNode extends NodeBase {
  type: "TemplateElement";
  value?: {
    cooked?: string | null;
    raw?: string;
  };
}

export interface TemplateLiteralNode extends NodeBase {
  type: "TemplateLiteral";
  quasis?: TemplateElementNode[];
  expressions?: ExpressionNode[];
}

export interface TaggedTemplateExpressionNode extends NodeBase {
  type: "TaggedTemplateExpression";
  tag: ExpressionNode;
  quasi: TemplateLiteralNode;
  typeArguments?: TSTypeParameterInstantiationNode | null;
}

export interface ParenthesizedExpressionNode extends NodeBase {
  type: "ParenthesizedExpression";
  expression: ExpressionNode;
}

export interface TSAsExpressionNode extends NodeBase {
  type: "TSAsExpression";
  expression: ExpressionNode;
}

export interface TSSatisfiesExpressionNode extends NodeBase {
  type: "TSSatisfiesExpression";
  expression: ExpressionNode;
}

export interface TSTypeAssertionNode extends NodeBase {
  type: "TSTypeAssertion";
  expression: ExpressionNode;
}

export interface TSNonNullExpressionNode extends NodeBase {
  type: "TSNonNullExpression";
  expression: ExpressionNode;
}

export interface ChainExpressionNode extends NodeBase {
  type: "ChainExpression";
}

export interface TSTypeAnnotationNode extends NodeBase {
  type: "TSTypeAnnotation";
  typeAnnotation: TSTypeNode;
}

export interface TSTypeParameterInstantiationNode extends NodeBase {
  type: "TSTypeParameterInstantiation";
  params?: TSTypeNode[];
}

export interface TSPropertySignatureNode extends NodeBase {
  type: "TSPropertySignature";
  computed: boolean;
  optional?: boolean;
  key: AstNode;
  typeAnnotation?: TSTypeAnnotationNode | null;
}

export interface TSTypeLiteralNode extends NodeBase {
  type: "TSTypeLiteral";
  members?: AstNode[];
}

export interface TSUnionTypeNode extends NodeBase {
  type: "TSUnionType";
  types?: TSTypeNode[];
}

export interface TSArrayTypeNode extends NodeBase {
  type: "TSArrayType";
  elementType: TSTypeNode;
}

export interface TSParenthesizedTypeNode extends NodeBase {
  type: "TSParenthesizedType";
  typeAnnotation: TSTypeNode;
}

export interface TSLiteralTypeNode extends NodeBase {
  type: "TSLiteralType";
  literal: AstNode;
}

export interface TSTypeReferenceNode extends NodeBase {
  type: "TSTypeReference";
  typeName: AstNode;
  typeArguments?: TSTypeParameterInstantiationNode | null;
}

export interface TSStringKeywordNode extends NodeBase {
  type: "TSStringKeyword";
}

export interface TSNumberKeywordNode extends NodeBase {
  type: "TSNumberKeyword";
}

export interface TSBooleanKeywordNode extends NodeBase {
  type: "TSBooleanKeyword";
}

export interface TSNullKeywordNode extends NodeBase {
  type: "TSNullKeyword";
}

export interface TSUnknownKeywordNode extends NodeBase {
  type: "TSUnknownKeyword";
}

export interface TSVoidKeywordNode extends NodeBase {
  type: "TSVoidKeyword";
}

export interface TSBigIntKeywordNode extends NodeBase {
  type: "TSBigIntKeyword";
}

export interface TSIntersectionTypeNode extends NodeBase {
  type: "TSIntersectionType";
}

export interface TSConditionalTypeNode extends NodeBase {
  type: "TSConditionalType";
}

export interface TSIndexedAccessTypeNode extends NodeBase {
  type: "TSIndexedAccessType";
}

export interface TSMappedTypeNode extends NodeBase {
  type: "TSMappedType";
}

export interface TSTupleTypeNode extends NodeBase {
  type: "TSTupleType";
}

export interface TSFunctionTypeNode extends NodeBase {
  type: "TSFunctionType";
}

export interface TSConstructorTypeNode extends NodeBase {
  type: "TSConstructorType";
}

export type TSTypeNode =
  | TSTypeLiteralNode
  | TSUnionTypeNode
  | TSArrayTypeNode
  | TSParenthesizedTypeNode
  | TSLiteralTypeNode
  | TSStringKeywordNode
  | TSNumberKeywordNode
  | TSBooleanKeywordNode
  | TSNullKeywordNode
  | TSUnknownKeywordNode
  | TSVoidKeywordNode
  | TSBigIntKeywordNode
  | TSTypeReferenceNode
  | TSIntersectionTypeNode
  | TSConditionalTypeNode
  | TSIndexedAccessTypeNode
  | TSMappedTypeNode
  | TSTupleTypeNode
  | TSFunctionTypeNode
  | TSConstructorTypeNode;

export type ExpressionNode =
  | IdentifierNode
  | LiteralNode
  | UnaryExpressionNode
  | ArrayExpressionNode
  | ObjectExpressionNode
  | MemberExpressionNode
  | CallExpressionNode
  | TemplateLiteralNode
  | TaggedTemplateExpressionNode
  | ParenthesizedExpressionNode
  | TSAsExpressionNode
  | TSSatisfiesExpressionNode
  | TSTypeAssertionNode
  | TSNonNullExpressionNode
  | ChainExpressionNode;

export type StatementNode = ExportNamedDeclarationNode | VariableDeclarationNode;

export type AstNode =
  | ProgramNode
  | StatementNode
  | VariableDeclaratorNode
  | SpreadElementNode
  | PropertyNode
  | TemplateElementNode
  | TSTypeAnnotationNode
  | ExpressionNode
  | TSTypeNode
  | NodeBase;
