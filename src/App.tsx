import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Plus } from "lucide-react";
import { CommandPalette } from "@/components/CommandPalette";
import { ConnectionDialog } from "@/components/ConnectionDialog";
import { ImportConnectionsDialog } from "@/components/ImportConnectionsDialog";
import { ResultPane } from "@/components/ResultPane";
import { RsqlLogo } from "@/components/RsqlLogo";
import { SchemaSidebar } from "@/components/SchemaSidebar";
import { ShortcutsDialog } from "@/components/ShortcutsDialog";
import { SqlEditor, type SqlEditorHandle } from "@/components/SqlEditor";
import { StatusBar } from "@/components/StatusBar";
import { TabBar } from "@/components/TabBar";
import { TableTabView } from "@/components/TableTabView";
import { TopBar } from "@/components/TopBar";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { Toaster } from "@/components/ui/sonner";
import { useTheme } from "@/hooks/useTheme";
import { useWorkspace } from "@/hooks/useWorkspace";
import type {
  QueryState,
  SaveConnectionInput,
  UpdateConnectionInput,
} from "@/types/db";

const IDLE_STATE: QueryState = { status: "idle" };

export function App() {
  const {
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
    setDialogOpen,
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
  } = useWorkspace();

  const { preference, resolvedTheme, toggleTheme, resetToSystemTheme } =
    useTheme();

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [importDialogOpen, setImportDialogOpen] = useState(false);
  const [clearDataDialogOpen, setClearDataDialogOpen] = useState(false);
  const [isClearingData, setIsClearingData] = useState(false);
  const editorRef = useRef<SqlEditorHandle | null>(null);

  const openTableKeys = useMemo(() => {
    const keys = new Set<string>();
    for (const tab of tabs) {
      if (tab.kind === "table") {
        keys.add(`${tab.database}.${tab.table}`);
      }
    }
    return keys;
  }, [tabs]);

  const activeTableKey =
    activeTab?.kind === "table"
      ? `${activeTab.database}.${activeTab.table}`
      : null;

  const activeQueryState: QueryState = activeTab
    ? activeTab.kind === "query"
      ? activeTab.queryState
      : activeTab.dataState
    : IDLE_STATE;

  const focusEditor = useCallback(() => {
    window.requestAnimationFrame(() => {
      editorRef.current?.focus();
    });
  }, []);

  const handleOpenQueryTab = useCallback(
    (initialSql = "") => {
      openQueryTab(initialSql);
      focusEditor();
    },
    [focusEditor, openQueryTab]
  );

  const handleConnectAndSave = useCallback(
    async (input: SaveConnectionInput) => {
      const ok = await connectAndSave(input);
      if (ok) focusEditor();
    },
    [connectAndSave, focusEditor]
  );

  const handleUpdateAndConnect = useCallback(
    async (input: UpdateConnectionInput) => {
      const ok = await updateAndConnect(input);
      if (ok) focusEditor();
    },
    [focusEditor, updateAndConnect]
  );

  const handleSelectConnection = useCallback(
    async (id: string) => {
      const ok = await selectConnection(id);
      if (ok) focusEditor();
    },
    [focusEditor, selectConnection]
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "F1") {
        event.preventDefault();
        setPaletteOpen(false);
        setShortcutsOpen((prev) => !prev);
        return;
      }

      if (event.key === "Escape") {
        const hasOpenOverlay =
          dialogOpen ||
          importDialogOpen ||
          paletteOpen ||
          shortcutsOpen ||
          clearDataDialogOpen ||
          Boolean(
            document.querySelector(
              '[role="dialog"], [role="alertdialog"], [role="menu"]'
            )
          );
        if (
          !hasOpenOverlay &&
          !event.defaultPrevented &&
          isRunning &&
          !isCancelling
        ) {
          event.preventDefault();
          void cancelRunningQuery();
        }
        return;
      }

      if (!event.ctrlKey || event.altKey) {
        return;
      }

      const key = event.key.toLowerCase();

      if (event.shiftKey && key === "l") {
        event.preventDefault();
        toggleTheme();
        return;
      }

      if (event.shiftKey) {
        return;
      }

      if (key === "k") {
        event.preventDefault();
        setShortcutsOpen(false);
        setPaletteOpen((prev) => !prev);
      } else if (key === "n") {
        event.preventDefault();
        setPaletteOpen(false);
        setShortcutsOpen(false);
        openNewConnection();
      } else if (key === "l") {
        event.preventDefault();
        setPaletteOpen(false);
        setShortcutsOpen(false);
        focusEditor();
      } else if (key === "t") {
        event.preventDefault();
        setPaletteOpen(false);
        setShortcutsOpen(false);
        handleOpenQueryTab();
      } else if (key === "w") {
        event.preventDefault();
        if (activeTabId) {
          closeTab(activeTabId);
        }
      } else if (key === "b") {
        event.preventDefault();
        setSidebarOpen((prev) => !prev);
      }
    };

    // Capture phase blocks default WebView2 and editor shortcuts before they trigger.
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [
    activeTabId,
    cancelRunningQuery,
    clearDataDialogOpen,
    closeTab,
    dialogOpen,
    focusEditor,
    handleOpenQueryTab,
    importDialogOpen,
    isCancelling,
    isRunning,
    openNewConnection,
    paletteOpen,
    shortcutsOpen,
    toggleTheme,
  ]);

  const workspaceContent = (
    <div className="flex h-full flex-col overflow-hidden">
      <TabBar
        tabs={tabs}
        activeTabId={activeTabId}
        onSelectTab={setActiveTabId}
        onCloseTab={closeTab}
        onNewQueryTab={() => handleOpenQueryTab()}
      />

      <div className="min-h-0 flex-1 overflow-hidden">
        {activeTab?.kind === "table" ? (
          <TableTabView
            tab={activeTab}
            engine={activeConnection?.engine ?? "mysql"}
            isConnected={Boolean(activeConnection)}
            isBusy={activeTab.dataState.status === "running"}
            onChangeView={(view) => setTableTabView(activeTab.id, view)}
            onRefresh={() => refreshTableTab(activeTab.id)}
            onOpenInQuery={(selectSql) => handleOpenQueryTab(selectSql)}
            onOpenNewConnection={openNewConnection}
          />
        ) : activeTab?.kind === "query" ? (
          <ResizablePanelGroup orientation="vertical">
            <ResizablePanel defaultSize="42%" minSize="18%">
              <SqlEditor
                key={activeTab.id}
                ref={editorRef}
                value={activeTab.sql}
                engine={activeConnection?.engine ?? "mysql"}
                resolvedTheme={resolvedTheme}
                onChange={setActiveQuerySql}
                onRun={(selectedOrAll) => void runQuery(selectedOrAll)}
              />
            </ResizablePanel>

            <ResizableHandle withHandle />

            <ResizablePanel defaultSize="58%" minSize="20%">
              <ResultPane
                isConnected={Boolean(activeConnection)}
                queryState={activeTab.queryState}
                onOpenNewConnection={openNewConnection}
              />
            </ResizablePanel>
          </ResizablePanelGroup>
        ) : (
          <section
            aria-label="Welcome"
            className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center"
          >
            <RsqlLogo variant="stacked" size="lg" className="mb-1" />
            <p className="max-w-sm text-xs text-muted-foreground">
              Open a new query tab with{" "}
              <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[11px]">
                Ctrl+T
              </kbd>{" "}
              or select a table from the sidebar.
            </p>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => handleOpenQueryTab()}
              className="gap-1.5"
            >
              <Plus className="size-3.5" aria-hidden="true" />
              New query
            </Button>
          </section>
        )}
      </div>
    </div>
  );

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground">
      <TopBar
        connections={connections}
        activeConnection={activeConnection}
        isSwitchingConnection={isSwitchingConnection}
        isRunning={isRunning}
        isCancelling={isCancelling}
        isTableTabActive={activeTab?.kind === "table"}
        sidebarOpen={sidebarOpen}
        onToggleSidebar={() => setSidebarOpen((prev) => !prev)}
        onSelectConnection={(id) => void handleSelectConnection(id)}
        onEditConnection={(conn) => openEditConnection(conn)}
        onOpenNewConnection={openNewConnection}
        onOpenImportConnections={() => setImportDialogOpen(true)}
        onOpenCommandPalette={() => {
          setShortcutsOpen(false);
          setPaletteOpen(true);
        }}
        onRun={() => void runQuery()}
        onCancel={() => void cancelRunningQuery()}
      />

      <main className="min-h-0 flex-1 overflow-hidden">
        {sidebarOpen ? (
          <ResizablePanelGroup orientation="horizontal">
            <ResizablePanel defaultSize="22%" minSize="14%" maxSize="45%">
              <SchemaSidebar
                isConnected={Boolean(activeConnection)}
                isBusy={isSwitchingConnection}
                databases={databases}
                selectedDatabase={selectedDatabase}
                tables={tables}
                openTableKeys={openTableKeys}
                activeTableKey={activeTableKey}
                isLoading={isLoadingSchema}
                error={schemaError}
                onSelectDatabase={(db) => void selectDatabase(db)}
                onRefresh={() => void refreshSchema()}
                onOpenTable={openTableTab}
              />
            </ResizablePanel>

            <ResizableHandle />

            <ResizablePanel defaultSize="78%" minSize="40%">
              {workspaceContent}
            </ResizablePanel>
          </ResizablePanelGroup>
        ) : (
          workspaceContent
        )}
      </main>

      <StatusBar
        isConnected={Boolean(activeConnection)}
        useSsl={activeConnection?.useSsl ?? null}
        queryState={activeQueryState}
      />

      <ConnectionDialog
        open={dialogOpen}
        editingConnection={editingConnection}
        onOpenChange={setDialogOpen}
        onTestConnection={testConnectionInput}
        onConnect={handleConnectAndSave}
        onUpdate={handleUpdateAndConnect}
        onDelete={removeConnection}
        isTesting={isTesting}
        testSucceeded={testSucceeded}
        isSubmitting={isConnecting}
        isDeleting={isDeleting}
        serverError={connectionError}
      />

      <CommandPalette
        open={paletteOpen}
        onOpenChange={setPaletteOpen}
        connections={connections}
        activeConnectionId={activeConnection?.id ?? null}
        isRunning={isRunning}
        themePreference={preference}
        resolvedTheme={resolvedTheme}
        onRunQuery={() => void runQuery()}
        onCancelQuery={() => void cancelRunningQuery()}
        onFocusEditor={focusEditor}
        onNewQueryTab={() => handleOpenQueryTab()}
        onCloseActiveTab={() => {
          if (activeTabId) closeTab(activeTabId);
        }}
        onToggleSidebar={() => setSidebarOpen((prev) => !prev)}
        onRefreshSchema={() => void refreshSchema()}
        onOpenNewConnection={openNewConnection}
        onOpenImportConnections={() => setImportDialogOpen(true)}
        onSelectConnection={(id) => void handleSelectConnection(id)}
        onToggleTheme={toggleTheme}
        onResetSystemTheme={resetToSystemTheme}
        onOpenShortcuts={() => setShortcutsOpen(true)}
        onRequestClearAllData={() => setClearDataDialogOpen(true)}
      />

      <ShortcutsDialog open={shortcutsOpen} onOpenChange={setShortcutsOpen} />

      <ImportConnectionsDialog
        open={importDialogOpen}
        onOpenChange={setImportDialogOpen}
        onPreview={previewImport}
        onCommit={commitImport}
        onClearPending={clearImport}
      />

      <AlertDialog
        open={clearDataDialogOpen}
        onOpenChange={setClearDataDialogOpen}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Clear all local data?</AlertDialogTitle>
            <AlertDialogDescription>
              This permanently removes all saved connections, passwords stored
              in Windows Credential Manager, local preferences, and open
              workspace tabs.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel
              disabled={isClearingData}
              className="hover:cursor-pointer"
            >
              Cancel
            </AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={isClearingData}
              className="hover:cursor-pointer"
              onClick={async () => {
                setIsClearingData(true);
                try {
                  const ok = await clearAllLocalData();
                  if (ok) {
                    resetToSystemTheme();
                    setClearDataDialogOpen(false);
                  }
                } finally {
                  setIsClearingData(false);
                }
              }}
            >
              {isClearingData ? "Clearing..." : "Clear all data"}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <Toaster theme={resolvedTheme} position="bottom-right" />
    </div>
  );
}

export default App;
