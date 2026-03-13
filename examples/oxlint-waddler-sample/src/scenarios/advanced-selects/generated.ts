import { sql } from "../../db.ts";

export function listUsersWithOptionalPostTitle(email: string) {
  return sql<{
  id: string;
  title: string | null;
}>`
    select u.id, p.title
    from oxlint_waddler_sample.users as u
    left join oxlint_waddler_sample.posts as p
      on p.user_id = u.id
    where u.email = ${email}
    order by p.id
  `;
}

export function listPostTitlesWithRenarrowedNullability(email: string) {
  return sql<{
  title: string;
}>`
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
  return sql<{
  latest_title: string;
}>`
    select coalesce(max(p.title), 'untitled') as latest_title
    from oxlint_waddler_sample.users as u
    left join oxlint_waddler_sample.posts as p
      on p.user_id = u.id
    where u.email = ${email}
  `;
}

export function selectPostCountAndLatestTitle(email: string) {
  return sql<{
  total: string;
  latest: string | null;
}>`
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
  return sql<{
  payload: { kind: string; active: boolean };
}>`
    select json_build_object('kind', 'user', 'active', true) as payload
    from oxlint_waddler_sample.users as u
    where u.email = ${email}
  `;
}

export function selectNestedPostPayload() {
  return sql<{
  payload: { kind: string; nested: { flag: boolean } };
}>`
    select jsonb_build_object('kind', 'post', 'nested', jsonb_build_object('flag', true)) as payload
  `;
}

export function selectAggregatedPostKinds(email: string) {
  return sql<{
  payload: { kind: string }[];
}>`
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
  return sql<{
  payload: { kind: string }[];
}>`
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
  return sql<{
  roles: ('admin' | 'member')[];
}>`
    select array[u.role] as roles
    from oxlint_waddler_sample.users as u
    where u.email = ${email}
  `;
}
