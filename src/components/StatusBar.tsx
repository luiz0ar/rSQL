import { Lock, LockOpen } from "lucide-react";
import type { QueryState } from "@/types/db";

type StatusBarProps = {
  isConnected: boolean;
  useSsl?: boolean | null;
  queryState: QueryState;
};

function formatRowCount(count: number): string {
  return count === 1 ? "1 row" : `${count} rows`;
}

function formatAffectedCount(count: number): string {
  return count === 1 ? "1 row affected" : `${count} rows affected`;
}

export function StatusBar({
  isConnected,
  useSsl = null,
  queryState,
}: StatusBarProps) {
  let text = isConnected ? "Ready" : "Not connected";

  switch (queryState.status) {
    case "idle":
      break;
    case "running":
      text = queryState.cancelling ? "Cancelling query..." : "Running query...";
      break;
    case "rows": {
      const { result } = queryState;
      const base = `${formatRowCount(result.rows.length)} · ${result.elapsedMs} ms`;
      text = result.truncated
        ? `Showing the first 1000 rows · ${result.elapsedMs} ms`
        : base;
      break;
    }
    case "affected":
      text = `${formatAffectedCount(queryState.affectedRows)} · ${queryState.elapsedMs} ms`;
      break;
    case "cancelled":
      text = `Cancelled · ${queryState.elapsedMs} ms`;
      break;
    case "error":
      text =
        queryState.error.code !== null
          ? `Error ${queryState.error.code}`
          : "Query failed";
      break;
    default: {
      const exhaustive: never = queryState;
      return exhaustive;
    }
  }

  return (
    <footer
      aria-live="polite"
      className="flex h-7 shrink-0 items-center justify-between border-t border-border bg-muted/30 px-3 text-xs text-muted-foreground"
    >
      <span>{text}</span>

      {isConnected && useSsl !== null && (
        <span
          className={
            useSsl
              ? "inline-flex items-center gap-1 text-emerald-700 dark:text-emerald-400"
              : "inline-flex items-center gap-1 text-amber-700 dark:text-amber-400"
          }
        >
          {useSsl ? (
            <>
              <Lock className="size-3" aria-hidden="true" />
              <span>TLS</span>
            </>
          ) : (
            <>
              <LockOpen className="size-3" aria-hidden="true" />
              <span>Unencrypted</span>
            </>
          )}
        </span>
      )}
    </footer>
  );
}
