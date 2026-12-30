export type DatabaseEngine = "mysql" | "mariadb" | "postgres" | "mssql";

export type QueryResult = {
  columns: string[];
  rows: (string | null)[][];
  affectedRows: number;
  elapsedMs: number;
  truncated: boolean;
};

export type AppError = {
  code: number | null;
  message: string;
};

export type ConnectionSummary = {
  id: string;
  engine: DatabaseEngine;
  name: string;
  host: string;
  port: number;
  user: string;
  database: string | null;
  useSsl: boolean;
};

export type SaveConnectionInput = {
  engine: DatabaseEngine;
  name: string;
  host: string;
  port: number;
  user: string;
  password: string;
  database: string | null;
  useSsl: boolean;
};

export type UpdateConnectionInput = {
  id: string;
  engine: DatabaseEngine;
  name: string;
  host: string;
  port: number;
  user: string;
  password: string | null;
  database: string | null;
  useSsl: boolean;
};

export type TestConnectionInput = {
  id: string | null;
  engine: DatabaseEngine;
  name: string;
  host: string;
  port: number;
  user: string;
  password: string | null;
  database: string | null;
  useSsl: boolean;
};

export type ImportSource =
  | "auto"
  | "dbeaver"
  | "datagrip"
  | "heidisql"
  | "beekeeper"
  | "pgadmin"
  | "workbench"
  | "urls";

export type ImportCandidatePreview = {
  tempId: string;
  engine: DatabaseEngine;
  name: string;
  host: string;
  port: number;
  user: string;
  database: string | null;
  useSsl: boolean;
  hasPassword: boolean;
  isDuplicate: boolean;
};

export type ImportPreviewResponse = {
  detectedSource: ImportSource;
  candidates: ImportCandidatePreview[];
};

export type ImportCommitResult = {
  importedCount: number;
  needingPasswordCount: number;
};

export type TableSummary = {
  name: string;
  tableType: string;
  estimatedRows: number | null;
};

export type ColumnDetail = {
  name: string;
  dataType: string;
  nullable: boolean;
  key: string;
  defaultValue: string | null;
  extra: string;
};

export type IndexDetail = {
  name: string;
  unique: boolean;
  columns: string[];
};

export type TableDetails = {
  database: string;
  table: string;
  columns: ColumnDetail[];
  indexes: IndexDetail[];
};

export type QueryState =
  | { status: "idle" }
  | { status: "running"; startedAt: number; cancelling: boolean }
  | { status: "rows"; result: QueryResult }
  | { status: "affected"; affectedRows: number; elapsedMs: number }
  | { status: "cancelled"; elapsedMs: number }
  | { status: "error"; error: AppError };

export type TableDetailsState =
  | { status: "loading" }
  | { status: "loaded"; details: TableDetails }
  | { status: "error"; error: AppError };

export type QueryTab = {
  id: string;
  kind: "query";
  title: string;
  sql: string;
  queryState: QueryState;
};

export type TableTab = {
  id: string;
  kind: "table";
  database: string;
  table: string;
  view: "data" | "structure";
  dataState: QueryState;
  detailsState: TableDetailsState;
};

export type WorkspaceTab = QueryTab | TableTab;
