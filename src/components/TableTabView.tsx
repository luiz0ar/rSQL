import { Code2, RefreshCw } from "lucide-react";
import { ResultPane } from "@/components/ResultPane";
import { TableStructureView } from "@/components/TableStructureView";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import type { DatabaseEngine, TableTab } from "@/types/db";

type TableTabViewProps = {
  tab: TableTab;
  engine?: DatabaseEngine;
  isConnected: boolean;
  isBusy: boolean;
  onChangeView: (view: "data" | "structure") => void;
  onRefresh: () => void;
  onOpenInQuery: (sql: string) => void;
  onOpenNewConnection: () => void;
};

function quoteIdentifier(identifier: string, engine: DatabaseEngine): string {
  if (engine === "postgres") {
    return `"${identifier.replaceAll('"', '""')}"`;
  }
  if (engine === "mssql") {
    return `[${identifier.replaceAll("]", "]]")}]`;
  }
  return `\`${identifier.replaceAll("`", "``")}\``;
}

export function TableTabView({
  tab,
  engine = "mysql",
  isConnected,
  isBusy,
  onChangeView,
  onRefresh,
  onOpenInQuery,
  onOpenNewConnection,
}: TableTabViewProps) {
  const selectSql = `SELECT * FROM ${quoteIdentifier(tab.database, engine)}.${quoteIdentifier(tab.table, engine)};`;

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="flex h-10 shrink-0 items-center justify-between gap-2 border-b border-border bg-background px-3">
        <div className="flex min-w-0 items-center gap-3">
          <span className="truncate font-mono text-xs font-medium text-foreground">
            {tab.database}.{tab.table}
          </span>
          <Tabs
            value={tab.view}
            onValueChange={(value) => {
              if (value === "data" || value === "structure") {
                onChangeView(value);
              }
            }}
          >
            <TabsList className="h-7">
              <TabsTrigger
                value="data"
                className="h-6 px-2.5 text-xs hover:cursor-pointer"
              >
                Data
              </TabsTrigger>
              <TabsTrigger
                value="structure"
                className="h-6 px-2.5 text-xs hover:cursor-pointer"
              >
                Structure
              </TabsTrigger>
            </TabsList>
          </Tabs>
        </div>

        <div className="flex items-center gap-1.5">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={isBusy}
            onClick={onRefresh}
            className="h-7 gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
          >
            <RefreshCw
              className={isBusy ? "size-3.5 animate-spin" : "size-3.5"}
              aria-hidden="true"
            />
            Refresh
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onOpenInQuery(selectSql)}
            className="h-7 gap-1.5 px-2.5 text-xs"
          >
            <Code2 className="size-3.5" aria-hidden="true" />
            Open in Query
          </Button>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-hidden">
        {tab.view === "data" ? (
          <ResultPane
            isConnected={isConnected}
            queryState={tab.dataState}
            onOpenNewConnection={onOpenNewConnection}
          />
        ) : (
          <TableStructureView detailsState={tab.detailsState} />
        )}
      </div>
    </div>
  );
}
