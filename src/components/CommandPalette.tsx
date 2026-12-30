import {
  Code2,
  FilePlus2,
  Keyboard,
  Monitor,
  Moon,
  PanelLeft,
  Play,
  Plus,
  RefreshCw,
  Square,
  Sun,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { DatabaseIcon } from "@/components/DatabaseIcon";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from "@/components/ui/command";
import type { ResolvedTheme, ThemePreference } from "@/hooks/useTheme";
import type { ConnectionSummary } from "@/types/db";

type CommandPaletteProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  connections: ConnectionSummary[];
  activeConnectionId: string | null;
  isRunning: boolean;
  themePreference: ThemePreference;
  resolvedTheme: ResolvedTheme;
  onRunQuery: () => void;
  onCancelQuery: () => void;
  onFocusEditor: () => void;
  onNewQueryTab: () => void;
  onCloseActiveTab: () => void;
  onToggleSidebar: () => void;
  onRefreshSchema: () => void;
  onOpenNewConnection: () => void;
  onOpenImportConnections?: () => void;
  onSelectConnection: (id: string) => void;
  onToggleTheme: () => void;
  onResetSystemTheme: () => void;
  onOpenShortcuts: () => void;
  onRequestClearAllData?: () => void;
};

export function CommandPalette({
  open,
  onOpenChange,
  connections,
  activeConnectionId,
  isRunning,
  themePreference,
  resolvedTheme,
  onRunQuery,
  onCancelQuery,
  onFocusEditor,
  onNewQueryTab,
  onCloseActiveTab,
  onToggleSidebar,
  onRefreshSchema,
  onOpenNewConnection,
  onOpenImportConnections,
  onSelectConnection,
  onToggleTheme,
  onResetSystemTheme,
  onOpenShortcuts,
  onRequestClearAllData,
}: CommandPaletteProps) {
  const runAndClose = (action: () => void) => {
    onOpenChange(false);
    action();
  };

  return (
    <CommandDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Command Palette"
      description="Run commands, switch connections, or change appearance."
    >
      <Command>
        <CommandInput placeholder="Type a command or connection..." />
        <CommandList>
          <CommandEmpty>No matching commands.</CommandEmpty>

          <CommandGroup heading="Query & Tabs">
            {isRunning ? (
              <CommandItem onSelect={() => runAndClose(onCancelQuery)}>
                <Square className="size-4" aria-hidden="true" />
                <span>Cancel running query</span>
                <CommandShortcut>Esc</CommandShortcut>
              </CommandItem>
            ) : (
              <CommandItem onSelect={() => runAndClose(onRunQuery)}>
                <Play className="size-4" aria-hidden="true" />
                <span>Run query</span>
                <CommandShortcut>Ctrl+Enter</CommandShortcut>
              </CommandItem>
            )}
            <CommandItem onSelect={() => runAndClose(onNewQueryTab)}>
              <FilePlus2 className="size-4" aria-hidden="true" />
              <span>New query tab</span>
              <CommandShortcut>Ctrl+T</CommandShortcut>
            </CommandItem>
            <CommandItem onSelect={() => runAndClose(onCloseActiveTab)}>
              <X className="size-4" aria-hidden="true" />
              <span>Close active tab</span>
              <CommandShortcut>Ctrl+W</CommandShortcut>
            </CommandItem>
            <CommandItem onSelect={() => runAndClose(onFocusEditor)}>
              <Code2 className="size-4" aria-hidden="true" />
              <span>Focus SQL editor</span>
              <CommandShortcut>Ctrl+L</CommandShortcut>
            </CommandItem>
            <CommandItem onSelect={() => runAndClose(onToggleSidebar)}>
              <PanelLeft className="size-4" aria-hidden="true" />
              <span>Toggle sidebar</span>
              <CommandShortcut>Ctrl+B</CommandShortcut>
            </CommandItem>
            {activeConnectionId && (
              <CommandItem onSelect={() => runAndClose(onRefreshSchema)}>
                <RefreshCw className="size-4" aria-hidden="true" />
                <span>Refresh schema</span>
              </CommandItem>
            )}
          </CommandGroup>

          <CommandSeparator />

          <CommandGroup heading="Connections">
            <CommandItem onSelect={() => runAndClose(onOpenNewConnection)}>
              <Plus className="size-4" aria-hidden="true" />
              <span>New connection</span>
              <CommandShortcut>Ctrl+N</CommandShortcut>
            </CommandItem>
            {onOpenImportConnections && (
              <CommandItem
                onSelect={() => runAndClose(onOpenImportConnections)}
              >
                <Upload className="size-4" aria-hidden="true" />
                <span>Import connections...</span>
              </CommandItem>
            )}
            {connections.map((conn) => (
              <CommandItem
                key={conn.id}
                value={`connect ${conn.engine} ${conn.name} ${conn.host}:${conn.port}`}
                data-checked={conn.id === activeConnectionId ? "true" : undefined}
                disabled={isRunning}
                onSelect={() => runAndClose(() => onSelectConnection(conn.id))}
              >
                <DatabaseIcon engine={conn.engine} className="size-4 shrink-0" />
                <span className="truncate">{conn.name}</span>
                <span className="ml-auto font-mono text-[11px] text-muted-foreground">
                  {conn.host}:{conn.port}
                </span>
              </CommandItem>
            ))}
          </CommandGroup>

          <CommandSeparator />

          <CommandGroup heading="Appearance & Help">
            <CommandItem onSelect={() => runAndClose(onToggleTheme)}>
              {resolvedTheme === "dark" ? (
                <Sun className="size-4" aria-hidden="true" />
              ) : (
                <Moon className="size-4" aria-hidden="true" />
              )}
              <span>
                {resolvedTheme === "dark"
                  ? "Switch to light theme"
                  : "Switch to dark theme"}
              </span>
              <CommandShortcut>Ctrl+Shift+L</CommandShortcut>
            </CommandItem>
            {themePreference !== "system" && (
              <CommandItem onSelect={() => runAndClose(onResetSystemTheme)}>
                <Monitor className="size-4" aria-hidden="true" />
                <span>Use system theme</span>
              </CommandItem>
            )}
            <CommandItem onSelect={() => runAndClose(onOpenShortcuts)}>
              <Keyboard className="size-4" aria-hidden="true" />
              <span>Keyboard shortcuts</span>
              <CommandShortcut>F1</CommandShortcut>
            </CommandItem>
          </CommandGroup>

          {onRequestClearAllData && (
            <>
              <CommandSeparator />
              <CommandGroup heading="Privacy & Data">
                <CommandItem
                  disabled={isRunning}
                  onSelect={() => runAndClose(onRequestClearAllData)}
                >
                  <Trash2
                    className="size-4 text-destructive"
                    aria-hidden="true"
                  />
                  <span className="text-destructive">
                    Clear all local data...
                  </span>
                </CommandItem>
              </CommandGroup>
            </>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
