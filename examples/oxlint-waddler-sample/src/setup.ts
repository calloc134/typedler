import { closeClient, ensureDemoSchema } from "./db.ts";

await ensureDemoSchema();
await closeClient();
