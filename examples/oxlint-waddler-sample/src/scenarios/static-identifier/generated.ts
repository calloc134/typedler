import { sql } from "../../db.ts";

export const usersTable = {
  schema: "oxlint_waddler_sample",
  table: "users",
} as const;

export function listUsersFromStaticIdentifier() {
  return sql<{
  id: string;
  email: string;
  role: 'admin' | 'member';
}>`
    select id, email, role
    from ${sql.identifier(usersTable)}
    order by id
  `;
}
