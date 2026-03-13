import { sql, type DemoRole } from "../../db.ts";

export const seedUsers: Array<[string, string, DemoRole]> = [
  ["alice@example.com", "Alice", "admin"],
  ["bob@example.com", "Bob", "member"],
];

export const userPatches: Array<[string, string, DemoRole]> = [
  ["alice@example.com", "Alicia", "admin"],
  ["bob@example.com", "Robert", "admin"],
];

export function insertUsersWithValuesReturning() {
  return sql<{
  id: string;
  email: string;
  name: string;
  role: 'admin' | 'member';
}>`
    insert into oxlint_waddler_sample.users (email, name, role)
    values ${sql.values(seedUsers)}
    returning id, email, name, role
  `;
}

export function updateUsersWithValuesReturning() {
  return sql<{
  id: string;
  email: string;
  name: string;
  role: 'admin' | 'member';
}>`
    update oxlint_waddler_sample.users as users
    set name = patch.name,
        role = patch.role
    from (
      select
        patch.email::text as email,
        patch.name::text as name,
        patch.role::oxlint_waddler_sample.demo_role as role
      from (values ${sql.values(userPatches)}) as patch(email, name, role)
    ) as patch
    where users.email = patch.email
    returning users.id, users.email, users.name, users.role
  `;
}
