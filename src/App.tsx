import { useEffect } from "react";
import { ConnectionDialog } from "@/components/ConnectionDialog";
import { ResultPane } from "@/components/ResultPane";
import { SqlEditor } from "@/components/SqlEditor";
import { StatusBar } from "@/components/StatusBar";
import { TopBar } from "@/components/TopBar";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@/components/ui/resizable";
import { Toaster } from "@/components/ui/sonner";
import { useWorkspace } from "@/hooks/useWorkspace";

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

  const isRunning = queryState.status === "running";
  const isCancelling =
    queryState.status === "running" && queryState.cancelling;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        // Open dialogs and menus take priority over cancelling a running query (SPEC §3.3).
        const hasOpenOverlay =
          dialogOpen ||
          Boolean(document.querySelector('[role="dialog"], [role="menu"]'));
        if (!hasOpenOverlay && !event.defaultPrevented && isRunning && !isCancelling) {
          event.preventDefault();
          void cancelRunningQuery();
        }
        return;
      }

      if (event.ctrlKey && !event.shiftKey && !event.altKey) {
        if (event.key.toLowerCase() === "n") {
          event.preventDefault();
          openNewConnection();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [cancelRunningQuery, dialogOpen, isCancelling, isRunning, openNewConnection]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-background text-foreground">
      <TopBar
        connections={connections}
        activeConnection={activeConnection}
        isSwitchingConnection={isSwitchingConnection}
        isRunning={isRunning}
        isCancelling={isCancelling}
        onSelectConnection={(id) => void selectConnection(id)}
        onOpenNewConnection={openNewConnection}
        onRun={() => void runQuery()}
        onCancel={() => void cancelRunningQuery()}
      />

      <main className="min-h-0 flex-1">
        <ResizablePanelGroup orientation="vertical">
          <ResizablePanel defaultSize={42} minSize={18}>
            <SqlEditor
              value={sql}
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
        onConnect={connectAndSave}
        isTesting={isTesting}
        testSucceeded={testSucceeded}
        isSubmitting={isConnecting}
        serverError={connectionError}
      />

      <Toaster position="bottom-right" />
    </div>
  );
}

export default App;
