import { invoke } from "@tauri-apps/api/core";
import type {
  AppError,
  ConnectionSummary,
  QueryResult,
  SaveConnectionInput,
  TestConnectionInput,
  UpdateConnectionInput,
} from "@/types/db";

export function normalizeAppError(error: unknown): AppError {
  if (
    typeof error === "object" &&
    error !== null &&
    "message" in error &&
    typeof (error as { message: unknown }).message === "string"
  ) {
    const rawCode = "code" in error ? (error as { code: unknown }).code : null;
    return {
      code: typeof rawCode === "number" ? rawCode : null,
      message: (error as { message: string }).message,
    };
  }

  if (error instanceof Error) {
    return { code: null, message: error.message };
  }

  return { code: null, message: String(error) };
}

export async function listConnections(): Promise<ConnectionSummary[]> {
  return invoke<ConnectionSummary[]>("list_connections");
}

export async function saveConnection(
  input: SaveConnectionInput
): Promise<string> {
  return invoke<string>("save_connection", { input });
}

export async function updateConnection(
  input: UpdateConnectionInput
): Promise<void> {
  return invoke<void>("update_connection", { input });
}

export async function deleteConnection(id: string): Promise<void> {
  return invoke<void>("delete_connection", { id });
}

export async function testConnection(
  input: TestConnectionInput
): Promise<void> {
  return invoke<void>("test_connection", { input });
}

export async function connect(id: string): Promise<void> {
  return invoke<void>("connect", { id });
}

export async function executeQuery(sql: string): Promise<QueryResult> {
  return invoke<QueryResult>("execute", { sql });
}

export async function cancelQuery(): Promise<void> {
  return invoke<void>("cancel");
}
