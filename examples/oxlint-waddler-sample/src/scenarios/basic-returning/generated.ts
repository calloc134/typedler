import { sql, type DemoRole } from "../../db.ts";

export function listUsersByRole(role: DemoRole) {
  return sql<{
  id: string;
  email: string;
  role: 'admin' | 'member';
}>`
    select id, email, role
    from oxlint_waddler_sample.users
    where role = ${role}
    order by id
  `;
}

export function insertUser(email: string, name: string, role: DemoRole) {
  return sql<{
  id: string;
  email: string;
  role: 'admin' | 'member';
}>`
    insert into oxlint_waddler_sample.users (email, name, role)
    values (${email}, ${name}, ${role})
    returning id, email, role
  `;
}

export function insertUserWithDefaultCreatedAt(email: string, name: string, role: DemoRole) {
  return sql<{
  id: string;
  email: string;
  created_at: Date;
}>`
    insert into oxlint_waddler_sample.users (email, name, role, created_at)
    values (${email}, ${name}, ${role}, ${sql.default})
    returning id, email, created_at
  `;
}

export function renameUser(email: string, name: string) {
  return sql<{
  id: string;
  email: string;
  name: string;
  role: 'admin' | 'member';
}>`
    update oxlint_waddler_sample.users
    set name = ${name}
    where email = ${email}
    returning id, email, name, role
  `;
}

export function deleteUser(email: string) {
  return sql<{
  id: string;
  email: string;
}>`
    delete from oxlint_waddler_sample.users
    where email = ${email}
    returning id, email
  `;
}
