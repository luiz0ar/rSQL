import * as z from "zod";
import type {
  DatabaseEngine,
  SaveConnectionInput,
  TestConnectionInput,
  UpdateConnectionInput,
} from "@/types/db";

export const DEFAULT_MYSQL_PORT = 3306;
export const DEFAULT_POSTGRES_PORT = 5432;
export const DEFAULT_MSSQL_PORT = 1433;

export function defaultPortForEngine(engine: DatabaseEngine): number {
  switch (engine) {
    case "postgres":
      return DEFAULT_POSTGRES_PORT;
    case "mssql":
      return DEFAULT_MSSQL_PORT;
    case "mysql":
    case "mariadb":
      return DEFAULT_MYSQL_PORT;
  }
}

export const connectionFormSchema = z.object({
  engine: z.enum(["mysql", "mariadb", "postgres", "mssql"]).default("mysql"),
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

function normalizeDatabase(database?: string): string | null {
  const trimmed = database?.trim() ?? "";
  return trimmed.length > 0 ? trimmed : null;
}

export function toSaveConnectionInput(
  parsed: ParsedConnectionForm
): SaveConnectionInput {
  return {
    engine: parsed.engine,
    name: parsed.name,
    host: parsed.host,
    port: parsed.port,
    user: parsed.user,
    password: parsed.password,
    database: normalizeDatabase(parsed.database),
    useSsl: parsed.useSsl,
  };
}

export function toUpdateConnectionInput(
  id: string,
  parsed: ParsedConnectionForm
): UpdateConnectionInput {
  return {
    id,
    engine: parsed.engine,
    name: parsed.name,
    host: parsed.host,
    port: parsed.port,
    user: parsed.user,
    password: parsed.password.length > 0 ? parsed.password : null,
    database: normalizeDatabase(parsed.database),
    useSsl: parsed.useSsl,
  };
}

export function toTestConnectionInput(
  editingId: string | null,
  parsed: ParsedConnectionForm
): TestConnectionInput {
  return {
    id: editingId,
    engine: parsed.engine,
    name: parsed.name,
    host: parsed.host,
    port: parsed.port,
    user: parsed.user,
    password:
      editingId !== null && parsed.password.length === 0
        ? null
        : parsed.password,
    database: normalizeDatabase(parsed.database),
    useSsl: parsed.useSsl,
  };
}
