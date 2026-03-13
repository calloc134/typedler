const SECRET_FILE_RE = /(^|\/)(\.env(\..*)?|id_rsa|id_ed25519|.*\.pem|.*\.key)$/i;
const DESTRUCTIVE_BASH_RE = /(drop\s+(database|schema)\b|rm\s+-rf\s+\/|git\s+reset\s+--hard\b)/i;

export const RepoGuardrails = async () => {
  return {
    "tool.execute.before": async (input, output) => {
      if (input.tool === "read") {
        const filePath = String(output.args.filePath || "");
        if (SECRET_FILE_RE.test(filePath)) {
          throw new Error(`Blocked reading sensitive file: ${filePath}`);
        }
      }

      if (input.tool === "bash") {
        const command = String(output.args.command || "");
        if (DESTRUCTIVE_BASH_RE.test(command)) {
          throw new Error(`Blocked destructive command: ${command}`);
        }
      }
    },

    "shell.env": async (_input, output) => {
      output.env.PGHOST ??= "127.0.0.1";
      output.env.PGPORT ??= "55432";
      output.env.PGUSER ??= "sql_lint";
      output.env.PGPASSWORD ??= "sql_lint";
      output.env.PGDATABASE ??= "sql_lint";
    }
  };
};
