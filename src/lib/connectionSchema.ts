import * as z from "zod";
import type { SaveConnectionInput } from "@/types/db";

export const DEFAULT_MYSQL_PORT = 3306;

export const connectionFormSchema = z.object({
  name: z.string().trim().min(1, "Name is required"),
  host: z.string().trim().min(1, "Host is required"),
  port: z.coerce
    .number({ invalid_type_error: "Port must be a number" })
    .int("Port must be a whole number")
    .min(1, "Port must be between 1 and 65535")
    .max(65535, "Port must be between 1 and 65535"),
  user: z.string().trim().min(1, "User is required"),
  password: z.string(),
  database: z.string().trim().optional(),
  useSsl: z.boolean(),
});

export type ConnectionFormValues = z.input<typeof connectionFormSchema>;
export type ParsedConnectionForm = z.output<typeof connectionFormSchema>;

export function toSaveConnectionInput(
  parsed: ParsedConnectionForm
): SaveConnectionInput {
  const db = parsed.database?.trim() ?? "";
  return {
    name: parsed.name,
    host: parsed.host,
    port: parsed.port,
    user: parsed.user,
    password: parsed.password,
    database: db.length > 0 ? db : null,
    useSsl: parsed.useSsl,
  };
}
