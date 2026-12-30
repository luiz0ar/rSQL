import { useMemo, useState } from "react";
import {
  AlertCircle,
  ChevronDown,
  Database,
  Eye,
  Loader2,
  RefreshCw,
  Search,
  Table2,
} from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { isSystemSchema } from "@/hooks/useWorkspace";
import type { AppError, TableSummary } from "@/types/db";

type SchemaSidebarProps = {
  isConnected: boolean;
  isBusy: boolean;
  databases: string[];
  selectedDatabase: string | null;
  tables: TableSummary[];
  openTableKeys: ReadonlySet<string>;
  activeTableKey: string | null;
  isLoading: boolean;
  error: AppError | null;
  onSelectDatabase: (database: string) => void;
  onRefresh: () => void;
  onOpenTable: (database: string, table: string) => void;
};

function formatRowEstimate(rows: number | null): string | null {
  if (rows === null) return null;
  if (rows >= 1_000_000) return `~${(rows / 1_000_000).toFixed(1)}M`;
  if (rows >= 1_000) return `~${(rows / 1_000).toFixed(1)}k`;
  return String(rows);
}

export function SchemaSidebar({
  isConnected,
  isBusy,
  databases,
  selectedDatabase,
  tables,
  openTableKeys,
  activeTableKey,
  isLoading,
  error,
  onSelectDatabase,
  onRefresh,
  onOpenTable,
}: SchemaSidebarProps) {
  const [filter, setFilter] = useState("");
  const [showSystemSchemas, setShowSystemSchemas] = useState(false);

  const visibleDatabases = useMemo(
    () =>
      showSystemSchemas
        ? databases
        : databases.filter((db) => !isSystemSchema(db)),
    [databases, showSystemSchemas]
  );

  const hasSystemSchemas = useMemo(
    () => databases.some((db) => isSystemSchema(db)),
    [databases]
  );

  const filteredTables = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return tables;
    return tables.filter((t) => t.name.toLowerCase().includes(q));
  }, [filter, tables]);

  if (!isConnected) {
    return (
      <aside
        aria-label="Database explorer"
        className="flex h-full flex-col items-center justify-center border-r border-border bg-muted/20 p-4 text-center text-xs text-muted-foreground"
      >
        <Database className="mb-2 size-6 opacity-50" aria-hidden="true" />
        <p>Connect to a server to browse tables.</p>
      </aside>
    );
  }

  return (
    <aside
      aria-label="Database explorer"
      className="flex h-full flex-col border-r border-border bg-muted/20"
    >
      <div className="flex items-center gap-1 border-b border-border px-2 py-2">
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="outline"
                size="sm"
                disabled={isBusy || isLoading || databases.length === 0}
                className="h-7 min-w-0 flex-1 justify-between gap-1.5 px-2 text-xs font-medium"
                aria-label="Select database"
              />
            }
          >
            <span className="flex min-w-0 items-center gap-1.5">
              <Database
                className="size-3.5 shrink-0 text-muted-foreground"
                aria-hidden="true"
              />
              <span className="truncate">
                {selectedDatabase ?? "Select database"}
              </span>
            </span>
            <ChevronDown
              className="size-3 shrink-0 text-muted-foreground"
              aria-hidden="true"
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-56">
            {visibleDatabases.map((db) => (
              <DropdownMenuItem
                key={db}
                onClick={() => onSelectDatabase(db)}
                className="font-mono text-xs"
              >
                <span className="truncate">{db}</span>
              </DropdownMenuItem>
            ))}
            {hasSystemSchemas && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  onClick={() => setShowSystemSchemas((prev) => !prev)}
                  className="text-xs text-muted-foreground"
                >
                  {showSystemSchemas
                    ? "Hide system schemas"
                    : "Show system schemas"}
                </DropdownMenuItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>

        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          disabled={isBusy || isLoading}
          onClick={onRefresh}
          aria-label="Refresh schema"
          className="size-7 shrink-0 text-muted-foreground hover:text-foreground"
        >
          <RefreshCw
            className={isLoading ? "size-3.5 animate-spin" : "size-3.5"}
            aria-hidden="true"
          />
        </Button>
      </div>

      <div className="border-b border-border px-2 py-1.5">
        <div className="relative">
          <Search
            className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
            aria-hidden="true"
          />
          <Input
            type="search"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter tables..."
            aria-label="Filter tables"
            className="h-7 pl-7 text-xs"
          />
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto p-1.5">
        {error && (
          <Alert variant="destructive" className="mb-2 p-2">
            <AlertCircle className="size-3.5" aria-hidden="true" />
            <AlertDescription className="text-xs">
              {error.message}
            </AlertDescription>
          </Alert>
        )}

        {isLoading && tables.length === 0 ? (
          <output className="flex items-center justify-center gap-2 py-8 text-xs text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
            <span>Loading tables...</span>
          </output>
        ) : filteredTables.length === 0 ? (
          <p className="px-2 py-6 text-center text-xs text-muted-foreground">
            {tables.length === 0
              ? "No tables in this database."
              : "No matching tables."}
          </p>
        ) : (
          <ul className="space-y-0.5" aria-label="Tables">
            {filteredTables.map((table) => {
              const key = selectedDatabase
                ? `${selectedDatabase}.${table.name}`
                : table.name;
              const isActive = activeTableKey === key;
              const isOpen = openTableKeys.has(key);
              const isView = table.tableType.toUpperCase().includes("VIEW");
              const rowHint = formatRowEstimate(table.estimatedRows);

              return (
                <li key={table.name}>
                  <button
                    type="button"
                    disabled={isBusy || !selectedDatabase}
                    onClick={() => {
                      if (selectedDatabase) {
                        onOpenTable(selectedDatabase, table.name);
                      }
                    }}
                    className={`flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs transition-colors hover:cursor-pointer disabled:pointer-events-none disabled:opacity-50 ${
                      isActive
                        ? "bg-accent font-medium text-accent-foreground"
                        : "text-foreground/90 hover:bg-muted"
                    }`}
                  >
                    {isView ? (
                      <Eye
                        className="size-3.5 shrink-0 text-muted-foreground"
                        aria-hidden="true"
                      />
                    ) : (
                      <Table2
                        className={`size-3.5 shrink-0 ${
                          isOpen ? "text-primary" : "text-muted-foreground"
                        }`}
                        aria-hidden="true"
                      />
                    )}
                    <span className="min-w-0 flex-1 truncate font-mono">
                      {table.name}
                    </span>
                    {rowHint && (
                      <span className="shrink-0 font-mono text-[10px] text-muted-foreground">
                        {rowHint}
                      </span>
                    )}
                  </button>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </aside>
  );
}
