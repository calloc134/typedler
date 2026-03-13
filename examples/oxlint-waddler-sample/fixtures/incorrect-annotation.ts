import { sql } from "../src/db.ts";

export function listUsersByRole(role: "admin" | "member") {
  return sql<{
    id: number;
    email: string;
    role: "admin" | "member";
  }>`
    select id, email, role
    from oxlint_waddler_sample.users
    where role = ${role}
    order by id
  `;
}
