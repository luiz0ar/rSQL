import { invoke } from "@tauri-apps/api/core";
import type {
  AppError,
  ConnectionSummary,
  ImportCommitResult,
  ImportPreviewResponse,
  ImportSource,
  QueryResult,
  SaveConnectionInput,
  TableDetails,
  TableSummary,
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

export async function clearAllData(): Promise<void> {
  return invoke<void>("clear_all_data");
}

export async function previewImportConnections(
  content: string,
  source: ImportSource = "auto"
): Promise<ImportPreviewResponse> {
  return invoke<ImportPreviewResponse>("preview_import_connections", {
    content,
    source,
  });
}

export async function commitImportConnections(
  selectedIds: string[]
): Promise<ImportCommitResult> {
  return invoke<ImportCommitResult>("commit_import_connections", {
    selectedIds,
  });
}

export async function clearPendingImport(): Promise<void> {
  return invoke<void>("clear_pending_import");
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

export async function listDatabases(): Promise<string[]> {
  return invoke<string[]>("list_databases");
}

export async function listTables(database: string): Promise<TableSummary[]> {
  return invoke<TableSummary[]>("list_tables", { database });
}

export async function describeTable(
  database: string,
  table: string
): Promise<TableDetails> {
  return invoke<TableDetails>("describe_table", { database, table });
}

export async function previewTable(
  database: string,
  table: string
): Promise<QueryResult> {
  return invoke<QueryResult>("preview_table", { database, table });
}
