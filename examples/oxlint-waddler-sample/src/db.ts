import postgres, { type Options, type PostgresType } from "postgres";
import { waddler } from "waddler/postgres-js";
import { loadNearestEnvForModule } from "../../../packages/typedler/src/env.ts";

loadNearestEnvForModule(import.meta.url);

export type DemoRole = "admin" | "member";

export function createClientOptions(): Options<Record<string, PostgresType>> {
  return {
    host: process.env.PGHOST ?? "127.0.0.1",
    port: Number(process.env.PGPORT ?? "55432"),
    user: process.env.PGUSER ?? "sql_lint",
    password: process.env.PGPASSWORD ?? "sql_lint",
    database: process.env.PGDATABASE ?? "sql_lint",
    max: 1,
  };
}

export const client = postgres(createClientOptions());
export const sql = waddler({ client });

export async function ensureDemoSchema() {
  await client.unsafe(`
    create schema if not exists oxlint_waddler_sample;
    do $$
    begin
      if not exists (
        select 1
        from pg_catalog.pg_type
        join pg_catalog.pg_namespace
          on pg_namespace.oid = pg_type.typnamespace
        where pg_namespace.nspname = 'oxlint_waddler_sample'
          and pg_type.typname = 'demo_role'
      ) then
        create type oxlint_waddler_sample.demo_role as enum ('admin', 'member');
      end if;
    end
    $$;
    create table if not exists oxlint_waddler_sample.users (
      id bigserial primary key,
      email text not null unique,
      name text not null,
      role oxlint_waddler_sample.demo_role not null,
      created_at timestamptz not null default now()
    );
    alter table oxlint_waddler_sample.users
      add column if not exists created_at timestamptz not null default now();
    alter table oxlint_waddler_sample.users
      alter column created_at set default now();
    create table if not exists oxlint_waddler_sample.posts (
      id bigserial primary key,
      user_id bigint not null references oxlint_waddler_sample.users(id),
      title text not null
    );
  `);
}

export async function seedDemoPosts() {
  await client.unsafe(`
    insert into oxlint_waddler_sample.posts (user_id, title)
    values
      ((select id from oxlint_waddler_sample.users where email = 'alice@example.com'), 'Alpha'),
      ((select id from oxlint_waddler_sample.users where email = 'alice@example.com'), 'Omega')
  `);
}

export async function resetDemoData() {
  await client.unsafe(
    "truncate table oxlint_waddler_sample.posts, oxlint_waddler_sample.users restart identity cascade",
  );
}

export async function closeClient() {
  await client.end();
}
