import {
  ChevronDown,
  CircleHelp,
  Loader2,
  PanelLeft,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Square,
  Upload,
} from "lucide-react";
import { DatabaseIcon } from "@/components/DatabaseIcon";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { ConnectionSummary } from "@/types/db";

type TopBarProps = {
  connections: ConnectionSummary[];
  activeConnection: ConnectionSummary | null;
  isSwitchingConnection: boolean;
  isRunning: boolean;
  isCancelling: boolean;
  isTableTabActive: boolean;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  onSelectConnection: (id: string) => void;
  onEditConnection: (connection: ConnectionSummary) => void;
  onOpenNewConnection: () => void;
  onOpenImportConnections?: () => void;
  onOpenCommandPalette: () => void;
  onRun: () => void;
  onCancel: () => void;
};

export function TopBar({
  connections,
  activeConnection,
  isSwitchingConnection,
  isRunning,
  isCancelling,
  isTableTabActive,
  sidebarOpen,
  onToggleSidebar,
  onSelectConnection,
  onEditConnection,
  onOpenNewConnection,
  onOpenImportConnections,
  onOpenCommandPalette,
  onRun,
  onCancel,
}: TopBarProps) {
  return (
    <header className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-background px-3">
      <div className="flex items-center gap-1.5">
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          onClick={onToggleSidebar}
          aria-label={sidebarOpen ? "Hide sidebar (Ctrl+B)" : "Show sidebar (Ctrl+B)"}
          aria-pressed={sidebarOpen}
          title="Toggle sidebar (Ctrl+B)"
          className="size-7 text-muted-foreground hover:text-foreground"
        >
          <PanelLeft className="size-4" aria-hidden="true" />
        </Button>

        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="sm"
                className="gap-2 font-normal"
                disabled={isSwitchingConnection || isRunning}
                aria-label="Select connection"
              />
            }
          >
            {isSwitchingConnection ? (
              <Loader2
                className="size-3.5 animate-spin text-muted-foreground"
                aria-hidden="true"
              />
            ) : activeConnection ? (
              <>
                <span
                  aria-hidden="true"
                  className="size-2 rounded-full bg-emerald-500"
                />
                <DatabaseIcon
                  engine={activeConnection.engine}
                  className="size-3.5 shrink-0"
                />
              </>
            ) : (
              <span
                aria-hidden="true"
                className="size-2 rounded-full bg-muted-foreground/40"
              />
            )}
            <span className="max-w-56 truncate text-sm font-medium">
              {isSwitchingConnection
                ? "Connecting..."
                : activeConnection
                  ? activeConnection.name
                  : "No connection"}
            </span>
            <ChevronDown
              className="size-3.5 text-muted-foreground"
              aria-hidden="true"
            />
          </DropdownMenuTrigger>

          <DropdownMenuContent align="start" className="w-64">
            {connections.map((conn) => (
              <div key={conn.id} className="flex items-center gap-1">
                <DropdownMenuItem
                  className="min-w-0 flex-1"
                  onClick={() => onSelectConnection(conn.id)}
                >
                  <span className="flex w-full min-w-0 items-center justify-between gap-2">
                    <span className="flex min-w-0 items-center gap-1.5">
                      <DatabaseIcon
                        engine={conn.engine}
                        className="size-3.5 shrink-0"
                      />
                      <span className="truncate font-medium">{conn.name}</span>
                    </span>
                    <span className="shrink-0 font-mono text-[11px] text-muted-foreground">
                      {conn.host}:{conn.port}
                    </span>
                  </span>
                </DropdownMenuItem>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  aria-label={`Edit ${conn.name}`}
                  className="size-7 shrink-0 text-muted-foreground hover:text-foreground"
                  onClick={(event) => {
                    event.stopPropagation();
                    onEditConnection(conn);
                  }}
                >
                  <Pencil className="size-3.5" aria-hidden="true" />
                </Button>
              </div>
            ))}
            {connections.length > 0 && <DropdownMenuSeparator />}
            <DropdownMenuItem onClick={onOpenNewConnection}>
              <Plus className="mr-2 size-4" aria-hidden="true" />
              New connection...
            </DropdownMenuItem>
            {onOpenImportConnections && (
              <DropdownMenuItem onClick={onOpenImportConnections}>
                <Upload className="mr-2 size-4" aria-hidden="true" />
                Import connections...
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      <div className="flex items-center gap-2">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={onOpenCommandPalette}
          aria-label="Open command palette (Ctrl+K)"
          className="h-7 gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
        >
          <CircleHelp className="size-3.5" aria-hidden="true" />
          <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground">
            Ctrl+K
          </kbd>
        </Button>

        {isRunning ? (
          <Button
            size="sm"
            variant="destructive"
            onClick={onCancel}
            disabled={isCancelling}
            className="gap-1.5 px-4"
          >
            {isCancelling ? (
              <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
            ) : (
              <Square className="size-3 fill-current" aria-hidden="true" />
            )}
            {isCancelling ? "Cancelling..." : "Cancel"}
          </Button>
        ) : (
          <Button
            size="sm"
            onClick={onRun}
            disabled={!activeConnection || isSwitchingConnection}
            className="gap-1.5 px-4"
          >
            {isTableTabActive ? (
              <RefreshCw className="size-3.5" aria-hidden="true" />
            ) : (
              <Play className="size-3.5" aria-hidden="true" />
            )}
            {isTableTabActive ? "Refresh" : "Run"}
          </Button>
        )}
      </div>
    </header>
  );
}
