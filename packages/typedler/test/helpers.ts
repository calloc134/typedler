import type {
  ArrayExpressionNode,
  AstNode,
  CallExpressionNode,
  ExportNamedDeclarationNode,
  ExpressionNode,
  IdentifierNode,
  LiteralNode,
  MemberExpressionNode,
  NodeBase,
  ProgramNode,
  RuleContextLike,
  RuleReportDescriptor,
  SourceCodeLike,
  SpreadElementNode,
  TSArrayTypeNode,
  TSAsExpressionNode,
  TSBigIntKeywordNode,
  TSBooleanKeywordNode,
  TSNullKeywordNode,
  TSNumberKeywordNode,
  TSPropertySignatureNode,
  TSStringKeywordNode,
  TSTypeAnnotationNode,
  TSTypeLiteralNode,
  TSTypeNode,
  TSTypeParameterInstantiationNode,
  TSTypeReferenceNode,
  TSUnionTypeNode,
  TSUnknownKeywordNode,
  TSVoidKeywordNode,
  TaggedTemplateExpressionNode,
  TemplateElementNode,
  VariableDeclarationNode,
  VariableDeclaratorNode,
} from "../src/types.ts";

type Range = [number, number];
type TypeKeywordName = "string" | "number" | "boolean" | "null" | "unknown" | "void" | "bigint";
type TypeKeywordNode =
  | TSStringKeywordNode
  | TSNumberKeywordNode
  | TSBooleanKeywordNode
  | TSNullKeywordNode
  | TSUnknownKeywordNode
  | TSVoidKeywordNode
  | TSBigIntKeywordNode;

export interface TestExpressionStatementNode extends NodeBase {
  type: "ExpressionStatement";
  expression: ExpressionNode;
}

export interface TestProgramNode extends ProgramNode {
  body: AstNode[];
}

export interface TestTSAsExpressionNode extends TSAsExpressionNode {
  typeAnnotation: TSTypeReferenceNode;
}

export interface TestTypeLiteralPropertyNode extends TSPropertySignatureNode {
  key: AstNode;
  typeAnnotation: TSTypeAnnotationNode;
  readonly: false;
  accessibility: null;
  static: false;
}

export function createSourceCode(text: string): SourceCodeLike {
  return {
    text,
    getText(node?: AstNode | null) {
      if (node === undefined || node === null) {
        return text;
      }
      if (typeof node.__text === "string") {
        return node.__text;
      }
      if (Array.isArray(node.range)) {
        return text.slice(node.range[0], node.range[1]);
      }
      return text;
    },
    getLocFromIndex(index: number) {
      let line = 1;
      let column = 0;

      for (let cursor = 0; cursor < index; cursor += 1) {
        if (text[cursor] === "\n") {
          line += 1;
          column = 0;
        } else {
          column += 1;
        }
      }

      return { line, column };
    },
  };
}

export function makeContext({
  sourceCode,
  filename,
  options,
  onReport,
}: {
  sourceCode: SourceCodeLike;
  filename: string;
  options: readonly unknown[];
  onReport: (descriptor: RuleReportDescriptor) => void;
}): RuleContextLike {
  return {
    sourceCode,
    filename,
    options,
    report(descriptor) {
      onReport(descriptor);
    },
  };
}

export function makeIdentifier(name: string, range: Range, text = name): IdentifierNode {
  return {
    type: "Identifier",
    name,
    range,
    __text: text,
  };
}

export function makeLiteral(value: LiteralNode["value"], raw: string, range: Range): LiteralNode {
  return {
    type: "Literal",
    value,
    raw,
    range,
    __text: raw,
  };
}

export function makeArrayExpression(
  elements: Array<ExpressionNode | SpreadElementNode | null>,
  range: Range,
): ArrayExpressionNode {
  const node: ArrayExpressionNode = {
    type: "ArrayExpression",
    elements,
    range,
  };
  for (const element of elements) {
    if (element !== null) {
      element.parent = node;
    }
  }
  return node;
}

export function makeVariableDeclarator(
  id: IdentifierNode,
  init: ExpressionNode,
  range: Range,
): VariableDeclaratorNode {
  const node: VariableDeclaratorNode = {
    type: "VariableDeclarator",
    id,
    init,
    range,
  };
  id.parent = node;
  init.parent = node;
  return node;
}

export function makeVariableDeclaration(
  kind: string,
  declarations: VariableDeclaratorNode[],
  range: Range,
): VariableDeclarationNode {
  const node: VariableDeclarationNode = {
    type: "VariableDeclaration",
    kind,
    declarations,
    range,
  };
  for (const declaration of declarations) {
    declaration.parent = node;
  }
  return node;
}

export function makeExportNamedDeclaration(
  declaration: AstNode,
  range: Range,
): ExportNamedDeclarationNode {
  const node: ExportNamedDeclarationNode = {
    type: "ExportNamedDeclaration",
    declaration,
    range,
  };
  declaration.parent = node;
  return node;
}

export function makeExpressionStatement(
  expression: ExpressionNode,
  range: Range,
): TestExpressionStatementNode {
  const node: TestExpressionStatementNode = {
    type: "ExpressionStatement",
    expression,
    range,
  };
  expression.parent = node;
  return node;
}

export function makeProgram(body: AstNode[], range: Range): TestProgramNode {
  return {
    type: "Program",
    body,
    range,
  };
}

export function makeMember(
  object: ExpressionNode,
  property: ExpressionNode,
  range: Range,
  text: string,
): MemberExpressionNode {
  const node: MemberExpressionNode = {
    type: "MemberExpression",
    object,
    property,
    computed: false,
    optional: false,
    range,
    __text: text,
  };
  object.parent = node;
  property.parent = node;
  return node;
}

export function makeCall(
  callee: ExpressionNode,
  args: Array<ExpressionNode | SpreadElementNode>,
  range: Range,
  text: string,
): CallExpressionNode {
  const node: CallExpressionNode = {
    type: "CallExpression",
    callee,
    arguments: args,
    optional: false,
    range,
    __text: text,
  };
  callee.parent = node;
  for (const arg of args) {
    arg.parent = node;
  }
  return node;
}

export function makeTemplateElement(cooked: string, raw: string, range: Range): TemplateElementNode {
  return {
    type: "TemplateElement",
    value: { cooked, raw },
    range,
  };
}

export function makeTaggedTemplate(
  tag: ExpressionNode,
  quasis: TemplateElementNode[],
  expressions: ExpressionNode[],
  range: Range,
  text: string,
): TaggedTemplateExpressionNode {
  const quasi: TaggedTemplateExpressionNode["quasi"] = {
    type: "TemplateLiteral",
    quasis,
    expressions,
    range,
  };
  for (const quasiElement of quasis) {
    quasiElement.parent = quasi;
  }
  for (const expression of expressions) {
    expression.parent = quasi;
  }

  const node: TaggedTemplateExpressionNode = {
    type: "TaggedTemplateExpression",
    tag,
    typeArguments: null,
    quasi,
    range,
    __text: text,
  };
  tag.parent = node;
  quasi.parent = node;
  return node;
}

export function makeTsAsExpression(
  expression: ExpressionNode,
  range: Range,
  text?: string,
): TestTSAsExpressionNode {
  const typeAnnotation: TSTypeReferenceNode = {
    type: "TSTypeReference",
    typeName: makeIdentifier("const", range, "const"),
    typeArguments: null,
    range,
  };
  const node: TestTSAsExpressionNode = {
    type: "TSAsExpression",
    expression,
    typeAnnotation,
    range,
    __text: text,
  };
  expression.parent = node;
  node.typeAnnotation.parent = node;
  node.typeAnnotation.typeName.parent = node.typeAnnotation;
  return node;
}

export function makeTypeArguments(
  range: Range,
  text = "<{ id: number }>",
): TSTypeParameterInstantiationNode {
  return {
    type: "TSTypeParameterInstantiation",
    params: [],
    range,
    __text: text,
  };
}

export function makeTypeKeyword(name: TypeKeywordName, range: Range = [0, 0]): TypeKeywordNode {
  switch (name) {
    case "string":
      return { type: "TSStringKeyword", range };
    case "number":
      return { type: "TSNumberKeyword", range };
    case "boolean":
      return { type: "TSBooleanKeyword", range };
    case "null":
      return { type: "TSNullKeyword", range };
    case "unknown":
      return { type: "TSUnknownKeyword", range };
    case "void":
      return { type: "TSVoidKeyword", range };
    case "bigint":
      return { type: "TSBigIntKeyword", range };
  }
}

export function makeTypeLiteralProperty(
  name: string | AstNode,
  typeAnnotation: TSTypeNode,
  range: Range = [0, 0],
): TestTypeLiteralPropertyNode {
  return {
    type: "TSPropertySignature",
    computed: false,
    optional: false,
    readonly: false,
    key: typeof name === "string" ? makeIdentifier(name, range, name) : name,
    typeAnnotation: {
      type: "TSTypeAnnotation",
      typeAnnotation,
      range,
    },
    accessibility: null,
    static: false,
    range,
  };
}

export function makeTypeLiteral(
  members: TestTypeLiteralPropertyNode[],
  range: Range = [0, 0],
): TSTypeLiteralNode {
  const node: TSTypeLiteralNode = {
    type: "TSTypeLiteral",
    members,
    range,
  };
  for (const member of members) {
    member.parent = node;
    member.key.parent = member;
    member.typeAnnotation.parent = member;
    member.typeAnnotation.typeAnnotation.parent = member.typeAnnotation;
  }
  return node;
}

export function makeTypeUnion(types: TSTypeNode[], range: Range = [0, 0]): TSUnionTypeNode {
  const node: TSUnionTypeNode = {
    type: "TSUnionType",
    types,
    range,
  };
  for (const type of types) {
    type.parent = node;
  }
  return node;
}

export function makeTypeArray(elementType: TSTypeNode, range: Range = [0, 0]): TSArrayTypeNode {
  const node: TSArrayTypeNode = {
    type: "TSArrayType",
    elementType,
    range,
  };
  elementType.parent = node;
  return node;
}

export function makeTypeReference(
  name: string,
  typeArguments: TSTypeParameterInstantiationNode | null = null,
  range: Range = [0, 0],
  text = name,
): TSTypeReferenceNode {
  const node: TSTypeReferenceNode = {
    type: "TSTypeReference",
    typeName: makeIdentifier(name, range, name),
    typeArguments,
    range,
    __text: text,
  };
  node.typeName.parent = node;
  if (typeArguments !== null) {
    typeArguments.parent = node;
  }
  return node;
}
