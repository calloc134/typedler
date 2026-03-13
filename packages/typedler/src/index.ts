import { analyzeWithBridge } from "./bridge.js";
import { normalizeRuleOptions } from "./config.js";
import { loadNearestEnvForFilename } from "./env.js";
import { buildAnalyzeRequest } from "./extract.js";
import { reportAnalyzeResponse, reportPluginError } from "./report.js";
import type {
  CheckSqlPlugin,
  CheckSqlRuleModule,
  CreateCheckSqlRuleOptions,
  ProgramNode,
  TaggedTemplateExpressionNode,
} from "./types.js";

export function createCheckSqlRule(
  { runBridge = analyzeWithBridge }: CreateCheckSqlRuleOptions = {},
): CheckSqlRuleModule {
  return {
    meta: {
      fixable: "code",
      hasSuggestions: true,
      schema: false,
    },
    create(context) {
      const taggedTemplates: TaggedTemplateExpressionNode[] = [];

      return {
        TaggedTemplateExpression(node: TaggedTemplateExpressionNode) {
          taggedTemplates.push(node);
        },
        "Program:exit"(program: ProgramNode) {
          let config;
          try {
            config = normalizeRuleOptions(context.options);
          } catch (error: unknown) {
            reportPluginError(
              context,
              program,
              `invalid typedler plugin configuration: ${toErrorMessage(error)}`,
            );
            return;
          }

          if (taggedTemplates.length === 0) {
            return;
          }

          try {
            loadNearestEnvForFilename(context.filename);
          } catch (error: unknown) {
            reportPluginError(
              context,
              program,
              `typedler local .env load failure: ${toErrorMessage(error)}`,
            );
            return;
          }

          const request = buildAnalyzeRequest({
            program,
            taggedTemplates,
            sourceCode: context.sourceCode,
            filename: context.filename,
            config,
          });

          if (request.candidates.length === 0) {
            return;
          }

          try {
            const response = runBridge(request, config.bridge);
            reportAnalyzeResponse(context, response);
          } catch (error: unknown) {
            reportPluginError(context, program, `typedler bridge failure: ${toErrorMessage(error)}`);
          }
        },
      };
    },
  };
}

export const checkSqlRule = createCheckSqlRule();

const plugin: CheckSqlPlugin = {
  meta: {
    name: "typedler",
  },
  rules: {
    "check-sql": checkSqlRule,
  },
};

export default plugin;
export type {
  AnalyzeBridgeFn,
  AnalyzeRequest,
  AnalyzeResponse,
  BridgeConfig,
  CheckSqlPlugin,
  CreateCheckSqlRuleOptions,
  DbMode,
  HostKind,
  NormalizedRuleConfig,
  RuntimeProfile,
  RuleOptionsObject,
  RuleTarget,
  RuleTargetOption,
} from "./types.js";

function toErrorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }

  return String(error);
}
