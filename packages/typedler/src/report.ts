import type {
  AnalyzeResponse,
  Diagnostic,
  RuleContextLike,
  RuleReportDescriptor,
  RuleSuggestionDescriptor,
  SourceCodeLike,
  SourceLocationRange,
  SourceSpan,
} from "./types.js";

export function reportAnalyzeResponse(context: RuleContextLike, response: AnalyzeResponse): void {
  for (const result of response.results ?? []) {
    for (const diagnostic of result.diagnostics ?? []) {
      reportDiagnostic(context, diagnostic);
    }
  }
}

export function reportPluginError(
  context: RuleContextLike,
  node: Parameters<RuleContextLike["report"]>[0]["node"],
  message: string,
): void {
  context.report({
    node,
    message,
  });
}

function reportDiagnostic(context: RuleContextLike, diagnostic: Diagnostic): void {
  const descriptor: RuleReportDescriptor = {
    message: formatDiagnosticMessage(diagnostic),
    loc: spanToLoc(context.sourceCode, diagnostic.primary_span),
  };

  const suggestion = toOxlintSuggestion(diagnostic);
  if (suggestion !== null) {
    descriptor.suggest = [suggestion];
    descriptor.fix = suggestion.fix;
  }

  context.report(descriptor);
}

function formatDiagnosticMessage(diagnostic: Diagnostic): string {
  const lines = [`${diagnostic.severity} ${diagnostic.category}: ${diagnostic.message}`];
  for (const note of diagnostic.notes ?? []) {
    lines.push(`note: ${note}`);
  }
  return lines.join("\n");
}

function spanToLoc(sourceCode: SourceCodeLike, span: SourceSpan): SourceLocationRange {
  const start = sourceCode.getLocFromIndex(span.start);
  const end = sourceCode.getLocFromIndex(span.end);

  return {
    start,
    end,
  };
}

function toOxlintSuggestion(diagnostic: Diagnostic): RuleSuggestionDescriptor | null {
  const suggestion = diagnostic.suggestion;
  if (suggestion == null) {
    return null;
  }

  return {
    desc: suggestion.message,
    fix(fixer) {
      return fixer.replaceTextRange(
        [suggestion.span.start, suggestion.span.end],
        suggestion.replacement,
      );
    },
  };
}
