import { sql } from "../../db.ts";

export function selectRuntimeSensitiveTypes() {
  return sql<{
  total: string;
  price: string;
  created_on: Date;
  created_at: Date;
  payload: unknown;
  blob: Uint8Array;
}>`
    select
      1::bigint as total,
      1.25::numeric as price,
      '2026-03-11'::date as created_on,
      '2026-03-11 09:08:07.123+00'::timestamptz as created_at,
      '{"active": true, "roles": ["admin"]}'::jsonb as payload,
      decode('deadbeef', 'hex') as blob
  `;
}
