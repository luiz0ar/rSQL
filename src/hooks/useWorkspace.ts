import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import {
  cancelQuery,
  connect,
  deleteConnection,
  executeQuery,
  listConnections,
  normalizeAppError,
  saveConnection,
  testConnection,
  updateConnection,
} from "@/lib/tauri";
import type {
  AppError,
  ConnectionSummary,
  QueryState,
  SaveConnectionInput,
  TestConnectionInput,
  UpdateConnectionInput,
} from "@/types/db";

const MYSQL_ACCESS_DENIED_CODE = 1045;

function isAuthOrCredentialError(error: AppError): boolean {
  if (error.code === MYSQL_ACCESS_DENIED_CODE) {
    return true;
  }
  const msg = error.message.toLowerCase();
  return (
    msg.includes("credential manager") ||
    msg.includes("saved password was not found") ||
    msg.includes("access denied")
  );
}

export function useWorkspace() {
  const [connections, setConnections] = useState<ConnectionSummary[]>([]);
  const [activeConnectionId, setActiveConnectionId] = useState<string | null>(
    null
  );
  const [sql, setSql] = useState("SELECT * FROM users;");
  const [queryState, setQueryState] = useState<QueryState>({ status: "idle" });
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingConnection, setEditingConnection] =
    useState<ConnectionSummary | null>(null);
  const [isConnecting, setIsConnecting] = useState(false);
  const [isTesting, setIsTesting] = useState(false);
  const [isDeleting, setIsDeleting] = useState(false);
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
    setEditingConnection(null);
    setConnectionError(null);
    setTestSucceeded(false);
    setDialogOpen(true);
  }, []);

  const openEditConnection = useCallback(
    (connection: ConnectionSummary, initialError: AppError | null = null) => {
      setEditingConnection(connection);
      setConnectionError(initialError);
      setTestSucceeded(false);
      setDialogOpen(true);
    },
    []
  );

  const handleDialogOpenChange = useCallback((open: boolean) => {
    setDialogOpen(open);
    if (!open) {
      setEditingConnection(null);
      setConnectionError(null);
      setTestSucceeded(false);
    }
  }, []);

  const testConnectionInput = useCallback(async (input: TestConnectionInput) => {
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
      setEditingConnection(null);
      toast.success(`Connected to ${input.name}`);
      return true;
    } catch (err) {
      setConnectionError(normalizeAppError(err));
      return false;
    } finally {
      setIsConnecting(false);
    }
  }, []);

  const updateAndConnect = useCallback(async (input: UpdateConnectionInput) => {
    setIsConnecting(true);
    setConnectionError(null);
    setTestSucceeded(false);
    try {
      await updateConnection(input);
      await connect(input.id);
      const updated = await listConnections();
      setConnections(updated);
      setActiveConnectionId(input.id);
      setDialogOpen(false);
      setEditingConnection(null);
      toast.success(`Updated and connected to ${input.name}`);
      return true;
    } catch (err) {
      setConnectionError(normalizeAppError(err));
      return false;
    } finally {
      setIsConnecting(false);
    }
  }, []);

  const removeConnection = useCallback(
    async (id: string) => {
      setIsDeleting(true);
      setConnectionError(null);
      try {
        const target = connections.find((c) => c.id === id);
        await deleteConnection(id);
        const updated = await listConnections();
        setConnections(updated);
        if (activeConnectionId === id) {
          setActiveConnectionId(null);
          setQueryState({ status: "idle" });
        }
        setDialogOpen(false);
        setEditingConnection(null);
        toast.info(
          target ? `Deleted connection "${target.name}"` : "Connection deleted"
        );
      } catch (err) {
        setConnectionError(normalizeAppError(err));
      } finally {
        setIsDeleting(false);
      }
    },
    [activeConnectionId, connections]
  );

  const selectConnection = useCallback(
    async (id: string) => {
      if (
        id === activeConnectionId ||
        isSwitchingConnection ||
        isRunningRef.current
      ) {
        return false;
      }
      setIsSwitchingConnection(true);
      const chosen = connections.find((c) => c.id === id) ?? null;
      try {
        await connect(id);
        setActiveConnectionId(id);
        if (chosen) {
          toast.success(`Connected to ${chosen.name}`);
        }
        return true;
      } catch (err) {
        const appErr = normalizeAppError(err);
        if (chosen && isAuthOrCredentialError(appErr)) {
          openEditConnection(chosen, appErr);
        } else if (chosen) {
          toast.error(appErr.message, {
            action: {
              label: "Edit",
              onClick: () => openEditConnection(chosen, appErr),
            },
          });
        } else {
          toast.error(appErr.message);
        }
        return false;
      } finally {
        setIsSwitchingConnection(false);
      }
    },
    [activeConnectionId, connections, isSwitchingConnection, openEditConnection]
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
    editingConnection,
    setDialogOpen: handleDialogOpenChange,
    isConnecting,
    isTesting,
    isDeleting,
    testSucceeded,
    isSwitchingConnection,
    connectionError,
    openNewConnection,
    openEditConnection,
    testConnectionInput,
    connectAndSave,
    updateAndConnect,
    removeConnection,
    selectConnection,
    runQuery,
    cancelRunningQuery,
  };
}
