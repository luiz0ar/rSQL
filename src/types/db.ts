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
  name: string;
  host: string;
  port: number;
  user: string;
  database: string | null;
  useSsl: boolean;
};

export type SaveConnectionInput = {
  name: string;
  host: string;
  port: number;
  user: string;
  password: string;
  database: string | null;
  useSsl: boolean;
};

export type QueryState =
  | { status: "idle" }
  | { status: "running"; startedAt: number; cancelling: boolean }
  | { status: "rows"; result: QueryResult }
  | { status: "affected"; affectedRows: number; elapsedMs: number }
  | { status: "cancelled"; elapsedMs: number }
  | { status: "error"; error: AppError };
