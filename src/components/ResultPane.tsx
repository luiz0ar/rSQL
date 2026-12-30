import { useEffect, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { AlertCircle, Ban, Database, Loader2 } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { QueryResult, QueryState } from "@/types/db";

const ROW_HEIGHT_PX = 32;

type ResultPaneProps = {
  isConnected: boolean;
  queryState: QueryState;
  onOpenNewConnection: () => void;
};

type RunningNoticeProps = {
  startedAt: number;
  cancelling: boolean;
};

function RunningNotice({ startedAt, cancelling }: RunningNoticeProps) {
  const [elapsedMs, setElapsedMs] = useState(() =>
    Math.max(0, Date.now() - startedAt)
  );

  useEffect(() => {
    const id = window.setInterval(() => {
      setElapsedMs(Math.max(0, Date.now() - startedAt));
    }, 200);
    return () => window.clearInterval(id);
  }, [startedAt]);

  const seconds = (elapsedMs / 1000).toFixed(1);

  return (
    <section
      aria-label="Result area"
      role="status"
      className="flex h-full flex-col items-center justify-center gap-2 p-6 text-xs text-muted-foreground"
    >
      <div className="flex items-center gap-2">
        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
        <span>
          {cancelling
            ? "Cancelling query..."
            : `Executing query... ${seconds} s`}
        </span>
      </div>
      {!cancelling && (
        <p className="text-[11px] text-muted-foreground/80">
          Press{" "}
          <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[10px]">
            Esc
          </kbd>{" "}
          to cancel
        </p>
      )}
    </section>
  );
}

type VirtualResultGridProps = {
  result: QueryResult;
};

function VirtualResultGrid({ result }: VirtualResultGridProps) {
  const scrollRef = useRef<HTMLDivElement | null>(null);

  const virtualizer = useVirtualizer({
    count: result.rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT_PX,
    overscan: 12,
  });

  const virtualItems = virtualizer.getVirtualItems();
  const totalSize = virtualizer.getTotalSize();

  // In jsdom (tests) scroll containers report 0 height, so render the first page directly as fallback.
  const rowsToRender =
    virtualItems.length > 0
      ? virtualItems.map((item) => ({
          index: item.index,
          start: item.start,
        }))
      : result.rows.slice(0, 50).map((_, index) => ({
          index,
          start: index * ROW_HEIGHT_PX,
        }));

  const paddingTop = rowsToRender[0]?.start ?? 0;
  const lastRow = rowsToRender[rowsToRender.length - 1];
  const paddingBottom =
    virtualItems.length > 0 && lastRow
      ? Math.max(0, totalSize - (lastRow.start + ROW_HEIGHT_PX))
      : 0;

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {result.truncated && (
        <div
          role="status"
          className="shrink-0 border-b border-border bg-muted/50 px-3 py-1.5 text-xs text-muted-foreground"
        >
          Showing the first 1000 rows
        </div>
      )}
      <div
        ref={scrollRef}
        className="flex-1 overflow-auto"
        role="region"
        aria-label="Query results"
      >
        <Table className="font-mono text-xs">
          <TableHeader className="sticky top-0 z-10 bg-muted/90 backdrop-blur-xs">
            <TableRow>
              {result.columns.map((column, colIdx) => (
                <TableHead
                  key={`${column}-${colIdx}`}
                  className="h-8 whitespace-nowrap px-3 font-medium text-foreground"
                >
                  {column}
                </TableHead>
              ))}
            </TableRow>
          </TableHeader>
          <TableBody>
            {paddingTop > 0 && (
              <TableRow aria-hidden="true">
                <TableCell
                  colSpan={Math.max(1, result.columns.length)}
                  style={{ height: `${paddingTop}px`, padding: 0 }}
                />
              </TableRow>
            )}
            {rowsToRender.map(({ index }) => {
              const row = result.rows[index];
              if (!row) return null;
              return (
                <TableRow key={index} className="h-8">
                  {row.map((cell, cellIdx) => (
                    <TableCell
                      key={cellIdx}
                      className="max-w-96 truncate whitespace-nowrap px-3 py-1"
                    >
                      {cell === null ? (
                        <span className="italic text-muted-foreground/70">
                          NULL
                        </span>
                      ) : (
                        cell
                      )}
                    </TableCell>
                  ))}
                </TableRow>
              );
            })}
            {paddingBottom > 0 && (
              <TableRow aria-hidden="true">
                <TableCell
                  colSpan={Math.max(1, result.columns.length)}
                  style={{ height: `${paddingBottom}px`, padding: 0 }}
                />
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
    </div>
  );
}

export function ResultPane({
  isConnected,
  queryState,
  onOpenNewConnection,
}: ResultPaneProps) {
  if (!isConnected && queryState.status === "idle") {
    return (
      <section
        aria-label="Result area"
        className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center"
      >
        <Database
          className="size-8 text-muted-foreground/60"
          aria-hidden="true"
        />
        <div className="space-y-1">
          <p className="text-sm font-medium text-foreground">
            No active connection
          </p>
          <p className="text-xs text-muted-foreground">
            Connect to a MySQL server or press{" "}
            <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[11px]">
              Ctrl+N
            </kbd>{" "}
            to get started.
          </p>
        </div>
        <Button size="sm" variant="outline" onClick={onOpenNewConnection}>
          New connection
        </Button>
      </section>
    );
  }

  switch (queryState.status) {
    case "idle":
      return (
        <section
          aria-label="Result area"
          className="flex h-full items-center justify-center p-6 text-xs text-muted-foreground"
        >
          Write a SQL statement and press{" "}
          <kbd className="mx-1 rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[11px]">
            Ctrl+Enter
          </kbd>{" "}
          or click Run.
        </section>
      );

    case "running":
      return (
        <RunningNotice
          startedAt={queryState.startedAt}
          cancelling={queryState.cancelling}
        />
      );

    case "rows":
      return <VirtualResultGrid result={queryState.result} />;

    case "affected":
      return (
        <section
          aria-label="Result area"
          role="status"
          className="flex h-full items-center justify-center p-6 text-sm text-muted-foreground"
        >
          {queryState.affectedRows === 1
            ? "1 row affected"
            : `${queryState.affectedRows} rows affected`}{" "}
          · {queryState.elapsedMs} ms
        </section>
      );

    case "cancelled":
      return (
        <section
          aria-label="Result area"
          role="status"
          className="flex h-full items-center justify-center gap-2 p-6 text-sm text-muted-foreground"
        >
          <Ban className="size-4 text-muted-foreground/80" aria-hidden="true" />
          <span>Query cancelled · {queryState.elapsedMs} ms</span>
        </section>
      );

    case "error":
      return (
        <section aria-label="Result area" className="p-4">
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertTitle>
              {queryState.error.code !== null
                ? `MySQL Error ${queryState.error.code}`
                : "Execution Error"}
            </AlertTitle>
            <AlertDescription className="font-mono text-xs">
              {queryState.error.message}
            </AlertDescription>
          </Alert>
        </section>
      );

    default: {
      const _exhaustive: never = queryState;
      return _exhaustive;
    }
  }
}
