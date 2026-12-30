import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import {
  cancelQuery,
  clearAllData,
  clearPendingImport,
  commitImportConnections,
  connect,
  deleteConnection,
  describeTable,
  executeQuery,
  listConnections,
  listDatabases,
  listTables,
  normalizeAppError,
  previewImportConnections,
  previewTable,
  saveConnection,
  testConnection,
  updateConnection,
} from "@/lib/tauri";
import type {
  AppError,
  ConnectionSummary,
  DatabaseEngine,
  ImportCommitResult,
  ImportPreviewResponse,
  ImportSource,
  QueryState,
  QueryTab,
  SaveConnectionInput,
  TableSummary,
  TableTab,
  TestConnectionInput,
  UpdateConnectionInput,
  WorkspaceTab,
} from "@/types/db";

const MYSQL_ACCESS_DENIED_CODE = 1045;
const MSSQL_LOGIN_FAILED_CODE = 18456;
const SYSTEM_SCHEMAS = new Set([
  "information_schema",
  "mysql",
  "performance_schema",
  "sys",
  "pg_catalog",
  "pg_toast",
  "guest",
  "db_owner",
  "db_accessadmin",
  "db_securityadmin",
  "db_ddladmin",
  "db_backupoperator",
  "db_datareader",
  "db_datawriter",
  "db_denydatareader",
  "db_denydatawriter",
]);

function isAuthOrCredentialError(error: AppError): boolean {
  if (
    error.code === MYSQL_ACCESS_DENIED_CODE ||
    error.code === MSSQL_LOGIN_FAILED_CODE
  ) {
    return true;
  }
  const msg = error.message.toLowerCase();
  return (
    msg.includes("credential manager") ||
    msg.includes("saved password was not found") ||
    msg.includes("access denied") ||
    msg.includes("28p01") ||
    msg.includes("password authentication failed") ||
    msg.includes("login failed for user")
  );
}

function createInitialQueryTab(
  index: number,
  initialSql = ""
): QueryTab {
  return {
    id: `query-${index}`,
    kind: "query",
    title: `Query ${index}`,
    sql: initialSql,
    queryState: { status: "idle" },
  };
}

function nextAvailableQueryIndex(tabs: WorkspaceTab[]): number {
  const used = new Set<number>();
  for (const tab of tabs) {
    if (tab.kind === "query") {
      const match = /^Query (\d+)$/.exec(tab.title);
      if (match?.[1]) {
        used.add(Number(match[1]));
      }
    }
  }
  let candidate = 1;
  while (used.has(candidate)) {
    candidate += 1;
  }
  return candidate;
}

function tableTabId(database: string, table: string): string {
  return `table:${database}.${table}`;
}

export function isSystemSchema(name: string): boolean {
  const lower = name.toLowerCase();
  return (
    SYSTEM_SCHEMAS.has(lower) ||
    lower.startsWith("pg_temp_") ||
    lower.startsWith("pg_toast_temp_")
  );
}

export function useWorkspace() {
  const [connections, setConnections] = useState<ConnectionSummary[]>([]);
  const [activeConnectionId, setActiveConnectionId] = useState<string | null>(
    null
  );

  // Multi-tab workspace state
  const [tabs, setTabs] = useState<WorkspaceTab[]>(() => [
    createInitialQueryTab(1),
  ]);
  const [activeTabId, setActiveTabId] = useState<string | null>("query-1");

  // Schema explorer sidebar state
  const [databases, setDatabases] = useState<string[]>([]);
  const [selectedDatabase, setSelectedDatabase] = useState<string | null>(null);
  const [tables, setTables] = useState<TableSummary[]>([]);
  const [isLoadingSchema, setIsLoadingSchema] = useState(false);
  const [schemaError, setSchemaError] = useState<AppError | null>(null);

  // Connection dialog state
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

  const activeTab = tabs.find((t) => t.id === activeTabId) ?? tabs[0] ?? null;

  const isRunning = tabs.some(
    (t) => t.kind === "query" && t.queryState.status === "running"
  );
  const isCancelling = tabs.some(
    (t) =>
      t.kind === "query" &&
      t.queryState.status === "running" &&
      t.queryState.cancelling
  );

  useEffect(() => {
    void listConnections()
      .then(setConnections)
      .catch(() => {
        // Ignore when running outside Tauri webview (e.g. plain browser preview).
      });
  }, []);

  const loadSchemaForConnection = useCallback(
    async (preferredDb: string | null, engine: DatabaseEngine = "mysql") => {
      setIsLoadingSchema(true);
      setSchemaError(null);
      try {
        const dbs = await listDatabases();
        setDatabases(dbs);
        const userDbs = dbs.filter((db) => !isSystemSchema(db));
        const preferred =
          engine === "postgres"
            ? dbs.includes("public")
              ? "public"
              : preferredDb
            : engine === "mssql"
              ? dbs.includes("dbo")
                ? "dbo"
                : preferredDb
              : preferredDb;
        const targetDb =
          (preferred && dbs.includes(preferred) ? preferred : null) ??
          userDbs[0] ??
          dbs[0] ??
          null;
        setSelectedDatabase(targetDb);
        if (targetDb) {
          const tableList = await listTables(targetDb);
          setTables(tableList);
        } else {
          setTables([]);
        }
      } catch (err) {
        setSchemaError(normalizeAppError(err));
      } finally {
        setIsLoadingSchema(false);
      }
    },
    []
  );

  const selectDatabase = useCallback(async (database: string) => {
    setSelectedDatabase(database);
    setIsLoadingSchema(true);
    setSchemaError(null);
    try {
      const tableList = await listTables(database);
      setTables(tableList);
    } catch (err) {
      setSchemaError(normalizeAppError(err));
    } finally {
      setIsLoadingSchema(false);
    }
  }, []);

  const refreshSchema = useCallback(async () => {
    if (!activeConnectionId) return;
    await loadSchemaForConnection(
      selectedDatabase,
      activeConnection?.engine ?? "mysql"
    );
  }, [
    activeConnection?.engine,
    activeConnectionId,
    loadSchemaForConnection,
    selectedDatabase,
  ]);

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

  const clearResultsOnConnectionSwitch = useCallback(() => {
    setTabs((prev) => {
      const nextTabs: WorkspaceTab[] = prev
        .filter((t): t is QueryTab => t.kind === "query")
        .map((t) => ({ ...t, queryState: { status: "idle" } }));
      setActiveTabId((prevActive) => {
        if (prevActive && nextTabs.some((t) => t.id === prevActive)) {
          return prevActive;
        }
        return nextTabs[0]?.id ?? null;
      });
      return nextTabs;
    });
  }, []);

  const connectAndSave = useCallback(
    async (input: SaveConnectionInput) => {
      setIsConnecting(true);
      setConnectionError(null);
      setTestSucceeded(false);
      try {
        const id = await saveConnection(input);
        await connect(id);
        const updated = await listConnections();
        setConnections(updated);
        if (activeConnectionId !== null && activeConnectionId !== id) {
          clearResultsOnConnectionSwitch();
        }
        setActiveConnectionId(id);
        setDialogOpen(false);
        setEditingConnection(null);
        toast.success(`Connected to ${input.name}`);
        void loadSchemaForConnection(input.database, input.engine);
        return true;
      } catch (err) {
        setConnectionError(normalizeAppError(err));
        return false;
      } finally {
        setIsConnecting(false);
      }
    },
    [activeConnectionId, clearResultsOnConnectionSwitch, loadSchemaForConnection]
  );

  const updateAndConnect = useCallback(
    async (input: UpdateConnectionInput) => {
      setIsConnecting(true);
      setConnectionError(null);
      setTestSucceeded(false);
      try {
        await updateConnection(input);
        await connect(input.id);
        const updated = await listConnections();
        setConnections(updated);
        if (activeConnectionId !== null && activeConnectionId !== input.id) {
          clearResultsOnConnectionSwitch();
        }
        setActiveConnectionId(input.id);
        setDialogOpen(false);
        setEditingConnection(null);
        toast.success(`Updated and connected to ${input.name}`);
        void loadSchemaForConnection(input.database, input.engine);
        return true;
      } catch (err) {
        setConnectionError(normalizeAppError(err));
        return false;
      } finally {
        setIsConnecting(false);
      }
    },
    [activeConnectionId, clearResultsOnConnectionSwitch, loadSchemaForConnection]
  );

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
          setDatabases([]);
          setSelectedDatabase(null);
          setTables([]);
          setSchemaError(null);
          setTabs([]);
          setActiveTabId(null);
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

  const clearAllLocalData = useCallback(async () => {
    if (isRunningRef.current) return false;
    try {
      await clearAllData();
      setConnections([]);
      setActiveConnectionId(null);
      setDatabases([]);
      setSelectedDatabase(null);
      setTables([]);
      setSchemaError(null);
      setTabs([]);
      setActiveTabId(null);
      setDialogOpen(false);
      setEditingConnection(null);
      try {
        window.localStorage.clear();
      } catch {
        // Ignore storage errors in restricted contexts.
      }
      toast.info("All local data cleared");
      return true;
    } catch (err) {
      toast.error(normalizeAppError(err).message);
      return false;
    }
  }, []);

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
        if (activeConnectionId !== null) {
          clearResultsOnConnectionSwitch();
        }
        setActiveConnectionId(id);
        if (chosen) {
          toast.success(`Connected to ${chosen.name}`);
          void loadSchemaForConnection(chosen.database, chosen.engine);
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
    [
      activeConnectionId,
      clearResultsOnConnectionSwitch,
      connections,
      isSwitchingConnection,
      loadSchemaForConnection,
      openEditConnection,
    ]
  );

  // Tab helpers
  const updateTab = useCallback(
    (id: string, updater: (tab: WorkspaceTab) => WorkspaceTab) => {
      setTabs((prev) => prev.map((t) => (t.id === id ? updater(t) : t)));
    },
    []
  );

  const openQueryTab = useCallback(
    (initialSql = "") => {
      const index = nextAvailableQueryIndex(tabs);
      const newTab = createInitialQueryTab(index, initialSql);
      setTabs((prev) => [...prev, newTab]);
      setActiveTabId(newTab.id);
      return newTab.id;
    },
    [tabs]
  );

  const loadTableTab = useCallback(
    async (id: string, database: string, table: string) => {
      const startedAt = Date.now();

      updateTab(id, (tab) =>
        tab.kind === "table"
          ? {
              ...tab,
              dataState: { status: "running", startedAt, cancelling: false },
              detailsState: { status: "loading" },
            }
          : tab
      );

      try {
        const dataResult = await previewTable(database, table);
        const nextDataState: QueryState =
          dataResult.columns.length > 0
            ? { status: "rows", result: dataResult }
            : {
                status: "affected",
                affectedRows: dataResult.affectedRows,
                elapsedMs: dataResult.elapsedMs,
              };
        updateTab(id, (tab) =>
          tab.kind === "table" ? { ...tab, dataState: nextDataState } : tab
        );
      } catch (err) {
        const appErr = normalizeAppError(err);
        updateTab(id, (tab) =>
          tab.kind === "table"
            ? { ...tab, dataState: { status: "error", error: appErr } }
            : tab
        );
      }

      try {
        const details = await describeTable(database, table);
        updateTab(id, (tab) =>
          tab.kind === "table"
            ? { ...tab, detailsState: { status: "loaded", details } }
            : tab
        );
      } catch (err) {
        const appErr = normalizeAppError(err);
        updateTab(id, (tab) =>
          tab.kind === "table"
            ? { ...tab, detailsState: { status: "error", error: appErr } }
            : tab
        );
      }
    },
    [updateTab]
  );

  const openTableTab = useCallback(
    (database: string, table: string) => {
      const id = tableTabId(database, table);
      const existing = tabs.find((t) => t.id === id);
      if (existing) {
        setActiveTabId(id);
        return;
      }

      const newTab: TableTab = {
        id,
        kind: "table",
        database,
        table,
        view: "data",
        dataState: { status: "running", startedAt: Date.now(), cancelling: false },
        detailsState: { status: "loading" },
      };
      setTabs((prev) => [...prev, newTab]);
      setActiveTabId(id);
      void loadTableTab(id, database, table);
    },
    [loadTableTab, tabs]
  );

  const closeTab = useCallback(
    (id: string) => {
      setTabs((prev) => {
        const idx = prev.findIndex((t) => t.id === id);
        if (idx === -1) return prev;

        const remaining = prev.filter((t) => t.id !== id);
        if (remaining.length === 0) {
          setActiveTabId(null);
          return [];
        }

        if (activeTabId === id) {
          const nextTab = remaining[Math.min(idx, remaining.length - 1)];
          setActiveTabId(nextTab ? nextTab.id : null);
        }
        return remaining;
      });
    },
    [activeTabId]
  );

  const setActiveQuerySql = useCallback(
    (nextSql: string) => {
      if (!activeTabId) return;
      updateTab(activeTabId, (tab) =>
        tab.kind === "query" ? { ...tab, sql: nextSql } : tab
      );
    },
    [activeTabId, updateTab]
  );

  const setTableTabView = useCallback(
    (id: string, view: "data" | "structure") => {
      updateTab(id, (tab) => (tab.kind === "table" ? { ...tab, view } : tab));
    },
    [updateTab]
  );

  const refreshTableTab = useCallback(
    (id: string) => {
      const target = tabs.find((t) => t.id === id);
      if (!target || target.kind !== "table") return;
      void loadTableTab(id, target.database, target.table);
    },
    [loadTableTab, tabs]
  );

  const runQuery = useCallback(
    async (sqlOverride?: string) => {
      if (isRunningRef.current) return;

      if (!activeConnectionId) {
        openNewConnection();
        return;
      }

      if (!activeTab) return;

      if (activeTab.kind === "table") {
        await loadTableTab(activeTab.id, activeTab.database, activeTab.table);
        return;
      }

      const tabId = activeTab.id;
      const statement = sqlOverride ?? activeTab.sql;
      const startedAt = Date.now();
      isRunningRef.current = true;
      cancelRequestedRef.current = false;

      updateTab(tabId, (tab) =>
        tab.kind === "query"
          ? {
              ...tab,
              queryState: { status: "running", startedAt, cancelling: false },
            }
          : tab
      );

      try {
        const result = await executeQuery(statement);
        const nextState: QueryState =
          result.columns.length > 0
            ? { status: "rows", result }
            : {
                status: "affected",
                affectedRows: result.affectedRows,
                elapsedMs: result.elapsedMs,
              };
        updateTab(tabId, (tab) =>
          tab.kind === "query" ? { ...tab, queryState: nextState } : tab
        );
      } catch (err) {
        const appErr = normalizeAppError(err);
        if (
          cancelRequestedRef.current ||
          appErr.message.toLowerCase() === "query cancelled"
        ) {
          updateTab(tabId, (tab) =>
            tab.kind === "query"
              ? {
                  ...tab,
                  queryState: {
                    status: "cancelled",
                    elapsedMs: Math.max(0, Date.now() - startedAt),
                  },
                }
              : tab
          );
          toast.info("Query cancelled");
        } else {
          updateTab(tabId, (tab) =>
            tab.kind === "query"
              ? { ...tab, queryState: { status: "error", error: appErr } }
              : tab
          );
        }
      } finally {
        isRunningRef.current = false;
        cancelRequestedRef.current = false;
      }
    },
    [activeConnectionId, activeTab, loadTableTab, openNewConnection, updateTab]
  );

  const cancelRunningQuery = useCallback(async () => {
    if (!isRunningRef.current || cancelRequestedRef.current) return;

    cancelRequestedRef.current = true;
    setTabs((prev) =>
      prev.map((tab) => {
        if (tab.kind === "query" && tab.queryState.status === "running") {
          return {
            ...tab,
            queryState: { ...tab.queryState, cancelling: true },
          };
        }
        if (tab.kind === "table" && tab.dataState.status === "running") {
          return {
            ...tab,
            dataState: { ...tab.dataState, cancelling: true },
          };
        }
        return tab;
      })
    );

    try {
      await cancelQuery();
    } catch (err) {
      cancelRequestedRef.current = false;
      setTabs((prev) =>
        prev.map((tab) => {
          if (tab.kind === "query" && tab.queryState.status === "running") {
            return {
              ...tab,
              queryState: { ...tab.queryState, cancelling: false },
            };
          }
          if (tab.kind === "table" && tab.dataState.status === "running") {
            return {
              ...tab,
              dataState: { ...tab.dataState, cancelling: false },
            };
          }
          return tab;
        })
      );
      toast.error(normalizeAppError(err).message);
    }
  }, []);

  const previewImport = useCallback(
    async (
      content: string,
      source: ImportSource
    ): Promise<ImportPreviewResponse> => {
      try {
        return await previewImportConnections(content, source);
      } catch (err) {
        throw normalizeAppError(err);
      }
    },
    []
  );

  const commitImport = useCallback(
    async (selectedIds: string[]): Promise<ImportCommitResult | null> => {
      try {
        const result = await commitImportConnections(selectedIds);
        const updated = await listConnections();
        setConnections(updated);
        if (result.importedCount > 0) {
          const noun =
            result.importedCount === 1 ? "connection" : "connections";
          const suffix =
            result.needingPasswordCount > 0
              ? " You'll be prompted for passwords on first connect."
              : "";
          toast.success(
            `Imported ${result.importedCount} ${noun}.${suffix}`
          );
        }
        return result;
      } catch (err) {
        throw normalizeAppError(err);
      }
    },
    []
  );

  const clearImport = useCallback(() => {
    void clearPendingImport().catch(() => {
      // Best-effort cleanup of temporary Rust import buffer.
    });
  }, []);

  return {
    connections,
    activeConnection,
    tabs,
    activeTab,
    activeTabId,
    setActiveTabId,
    openQueryTab,
    openTableTab,
    closeTab,
    setActiveQuerySql,
    setTableTabView,
    refreshTableTab,
    databases,
    selectedDatabase,
    tables,
    isLoadingSchema,
    schemaError,
    selectDatabase,
    refreshSchema,
    isRunning,
    isCancelling,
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
    clearAllLocalData,
    previewImport,
    commitImport,
    clearImport,
    selectConnection,
    runQuery,
    cancelRunningQuery,
  };
}
