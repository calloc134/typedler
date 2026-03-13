import { sql } from "../src/db.ts";

export function brokenUserLookup() {
  return sql`
    select id, email_address
    from oxlint_waddler_sample.users
    order by id
  `;
}
