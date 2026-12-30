import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import {
  cancelQuery,
  connect,
  executeQuery,
  listConnections,
  normalizeAppError,
  saveConnection,
  testConnection,
} from "@/lib/tauri";
import type {
  AppError,
  ConnectionSummary,
  QueryState,
  SaveConnectionInput,
} from "@/types/db";

export function useWorkspace() {
  const [connections, setConnections] = useState<ConnectionSummary[]>([]);
  const [activeConnectionId, setActiveConnectionId] = useState<string | null>(
    null
  );
  const [sql, setSql] = useState("SELECT * FROM users;");
  const [queryState, setQueryState] = useState<QueryState>({ status: "idle" });
  const [dialogOpen, setDialogOpen] = useState(false);
  const [isConnecting, setIsConnecting] = useState(false);
  const [isTesting, setIsTesting] = useState(false);
  const [testSucceeded, setTestSucceeded] = useState(false);
  const [isSwitchingConnection, setIsSwitchingConnection] = useState(false);
  const [connectionError, setConnectionError] = useState<AppError | null>(null);

  const isRunningRef = useRef(false);
  const cancelRequestedRef = useRef(false);

  const activeConnection =
    connections.find((c) => c.id === activeConnectionId) ?? null;

  useEffect(() => {
    void listConnections()
      .then(setConnections)
      .catch(() => {
        // Ignore when running outside Tauri webview (e.g. plain browser preview).
      });
  }, []);

  const openNewConnection = useCallback(() => {
    setConnectionError(null);
    setTestSucceeded(false);
    setDialogOpen(true);
  }, []);

  const testConnectionInput = useCallback(async (input: SaveConnectionInput) => {
    setIsTesting(true);
    setConnectionError(null);
    setTestSucceeded(false);
    try {
      await testConnection(input);
      setTestSucceeded(true);
    } catch (err) {
      setConnectionError(normalizeAppError(err));
    } finally {
      setIsTesting(false);
    }
  }, []);

  const connectAndSave = useCallback(async (input: SaveConnectionInput) => {
    setIsConnecting(true);
    setConnectionError(null);
    setTestSucceeded(false);
    try {
      const id = await saveConnection(input);
      await connect(id);
      const updated = await listConnections();
      setConnections(updated);
      setActiveConnectionId(id);
      setDialogOpen(false);
      toast.success(`Connected to ${input.name}`);
    } catch (err) {
      setConnectionError(normalizeAppError(err));
    } finally {
      setIsConnecting(false);
    }
  }, []);

  const selectConnection = useCallback(
    async (id: string) => {
      if (id === activeConnectionId || isSwitchingConnection || isRunningRef.current) {
        return;
      }
      setIsSwitchingConnection(true);
      try {
        await connect(id);
        setActiveConnectionId(id);
        const chosen = connections.find((c) => c.id === id);
        if (chosen) {
          toast.success(`Connected to ${chosen.name}`);
        }
      } catch (err) {
        const appErr = normalizeAppError(err);
        toast.error(appErr.message);
      } finally {
        setIsSwitchingConnection(false);
      }
    },
    [activeConnectionId, connections, isSwitchingConnection]
  );

  const runQuery = useCallback(
    async (sqlOverride?: string) => {
      if (isRunningRef.current) return;

      if (!activeConnectionId) {
        openNewConnection();
        return;
      }

      const statement = sqlOverride ?? sql;
      const startedAt = Date.now();
      isRunningRef.current = true;
      cancelRequestedRef.current = false;
      setQueryState({ status: "running", startedAt, cancelling: false });

      try {
        const result = await executeQuery(statement);
        if (result.columns.length > 0) {
          setQueryState({ status: "rows", result });
        } else {
          setQueryState({
            status: "affected",
            affectedRows: result.affectedRows,
            elapsedMs: result.elapsedMs,
          });
        }
      } catch (err) {
        const appErr = normalizeAppError(err);
        if (
          cancelRequestedRef.current ||
          appErr.message.toLowerCase() === "query cancelled"
        ) {
          setQueryState({
            status: "cancelled",
            elapsedMs: Math.max(0, Date.now() - startedAt),
          });
          toast.info("Query cancelled");
        } else {
          setQueryState({ status: "error", error: appErr });
        }
      } finally {
        isRunningRef.current = false;
        cancelRequestedRef.current = false;
      }
    },
    [activeConnectionId, openNewConnection, sql]
  );

  const cancelRunningQuery = useCallback(async () => {
    if (!isRunningRef.current || cancelRequestedRef.current) return;

    cancelRequestedRef.current = true;
    setQueryState((prev) =>
      prev.status === "running" ? { ...prev, cancelling: true } : prev
    );

    try {
      await cancelQuery();
    } catch (err) {
      cancelRequestedRef.current = false;
      setQueryState((prev) =>
        prev.status === "running" ? { ...prev, cancelling: false } : prev
      );
      toast.error(normalizeAppError(err).message);
    }
  }, []);

  return {
    connections,
    activeConnection,
    sql,
    setSql,
    queryState,
    dialogOpen,
    setDialogOpen,
    isConnecting,
    isTesting,
    testSucceeded,
    isSwitchingConnection,
    connectionError,
    openNewConnection,
    testConnectionInput,
    connectAndSave,
    selectConnection,
    runQuery,
    cancelRunningQuery,
  };
}
