import { sql } from "../../db.ts";

export function listUsersWithOptionalPostTitle(email: string) {
  return sql`
    select u.id, p.title
    from oxlint_waddler_sample.users as u
    left join oxlint_waddler_sample.posts as p
      on p.user_id = u.id
    where u.email = ${email}
    order by p.id
  `;
}

export function listPostTitlesWithRenarrowedNullability(email: string) {
  return sql`
    select p.title
    from oxlint_waddler_sample.users as u
    left join oxlint_waddler_sample.posts as p
      on p.user_id = u.id
    where u.email = ${email}
      and p.title is not null
    order by p.id
  `;
}

export function selectLatestTitleOrFallback(email: string) {
  return sql`
    select coalesce(max(p.title), 'untitled') as latest_title
    from oxlint_waddler_sample.users as u
    left join oxlint_waddler_sample.posts as p
      on p.user_id = u.id
    where u.email = ${email}
  `;
}

export function selectPostCountAndLatestTitle(email: string) {
  return sql`
    select count(*) as total, max(p.title) as latest
    from oxlint_waddler_sample.posts as p
    where p.user_id = (
      select u.id
      from oxlint_waddler_sample.users as u
      where u.email = ${email}
    )
  `;
}

export function selectUserJsonPayload(email: string) {
  return sql`
    select json_build_object('kind', 'user', 'active', true) as payload
    from oxlint_waddler_sample.users as u
    where u.email = ${email}
  `;
}

export function selectNestedPostPayload() {
  return sql`
    select jsonb_build_object('kind', 'post', 'nested', jsonb_build_object('flag', true)) as payload
  `;
}

export function selectAggregatedPostKinds(email: string) {
  return sql`
    select coalesce(jsonb_agg(jsonb_build_object('kind', 'post')), '[]'::jsonb) as payload
    from oxlint_waddler_sample.posts as p
    where p.user_id = (
      select u.id
      from oxlint_waddler_sample.users as u
      where u.email = ${email}
    )
  `;
}

export function selectAggregatedPostKindsJson(email: string) {
  return sql`
    select coalesce(json_agg(json_build_object('kind', 'post')), '[]'::json) as payload
    from oxlint_waddler_sample.posts as p
    where p.user_id = (
      select u.id
      from oxlint_waddler_sample.users as u
      where u.email = ${email}
    )
  `;
}

export function selectUserRolesArray(email: string) {
  return sql`
    select array[u.role] as roles
    from oxlint_waddler_sample.users as u
    where u.email = ${email}
  `;
}
