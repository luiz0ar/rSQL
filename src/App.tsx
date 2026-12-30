import { useCallback, useEffect, useRef, useState } from "react";
import { CommandPalette } from "@/components/CommandPalette";
import { ConnectionDialog } from "@/components/ConnectionDialog";
import { ResultPane } from "@/components/ResultPane";
import { ShortcutsDialog } from "@/components/ShortcutsDialog";
import { SqlEditor, type SqlEditorHandle } from "@/components/SqlEditor";
import { StatusBar } from "@/components/StatusBar";
import { TopBar } from "@/components/TopBar";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { Toaster } from "@/components/ui/sonner";
import { useTheme } from "@/hooks/useTheme";
import { useWorkspace } from "@/hooks/useWorkspace";
import type { SaveConnectionInput } from "@/types/db";

export function App() {
  const {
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
  } = useWorkspace();

  const { preference, resolvedTheme, toggleTheme, resetToSystemTheme } =
    useTheme();

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const editorRef = useRef<SqlEditorHandle | null>(null);

  const isRunning = queryState.status === "running";
  const isCancelling =
    queryState.status === "running" && queryState.cancelling;

  const focusEditor = useCallback(() => {
    window.requestAnimationFrame(() => {
      editorRef.current?.focus();
    });
  }, []);

  const handleConnectAndSave = useCallback(
    async (input: SaveConnectionInput) => {
      await connectAndSave(input);
      focusEditor();
    },
    [connectAndSave, focusEditor]
  );

  const handleSelectConnection = useCallback(
    async (id: string) => {
      await selectConnection(id);
      focusEditor();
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
        // Open dialogs, command palette, and menus take priority over cancelling a query (SPEC §3.3).
        const hasOpenOverlay =
          dialogOpen ||
          paletteOpen ||
          shortcutsOpen ||
          Boolean(document.querySelector('[role="dialog"], [role="menu"]'));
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
      }
    };

    // Capture phase blocks default WebView2 and editor shortcuts before they trigger.
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [
    cancelRunningQuery,
    dialogOpen,
    focusEditor,
    isCancelling,
    isRunning,
    openNewConnection,
    paletteOpen,
    shortcutsOpen,
    toggleTheme,
  ]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground">
      <TopBar
        connections={connections}
        activeConnection={activeConnection}
        isSwitchingConnection={isSwitchingConnection}
        isRunning={isRunning}
        isCancelling={isCancelling}
        onSelectConnection={(id) => void handleSelectConnection(id)}
        onOpenNewConnection={openNewConnection}
        onOpenCommandPalette={() => {
          setShortcutsOpen(false);
          setPaletteOpen(true);
        }}
        onRun={() => void runQuery()}
        onCancel={() => void cancelRunningQuery()}
      />

      <main className="min-h-0 flex-1">
        <ResizablePanelGroup orientation="vertical">
          <ResizablePanel defaultSize={42} minSize={18}>
            <SqlEditor
              ref={editorRef}
              value={sql}
              resolvedTheme={resolvedTheme}
              onChange={setSql}
              onRun={(selectedOrAll) => void runQuery(selectedOrAll)}
            />
          </ResizablePanel>

          <ResizableHandle withHandle />

          <ResizablePanel defaultSize={58} minSize={20}>
            <ResultPane
              isConnected={Boolean(activeConnection)}
              queryState={queryState}
              onOpenNewConnection={openNewConnection}
            />
          </ResizablePanel>
        </ResizablePanelGroup>
      </main>

      <StatusBar
        isConnected={Boolean(activeConnection)}
        queryState={queryState}
      />

      <ConnectionDialog
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        onTestConnection={testConnectionInput}
        onConnect={handleConnectAndSave}
        isTesting={isTesting}
        testSucceeded={testSucceeded}
        isSubmitting={isConnecting}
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
        onOpenNewConnection={openNewConnection}
        onSelectConnection={(id) => void handleSelectConnection(id)}
        onToggleTheme={toggleTheme}
        onResetSystemTheme={resetToSystemTheme}
        onOpenShortcuts={() => setShortcutsOpen(true)}
      />

      <ShortcutsDialog open={shortcutsOpen} onOpenChange={setShortcutsOpen} />

      <Toaster theme={resolvedTheme} position="bottom-right" />
    </div>
  );
}

export default App;
