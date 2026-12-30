import { AlertCircle, KeyRound, Loader2 } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { TableDetailsState } from "@/types/db";

type TableStructureViewProps = {
  detailsState: TableDetailsState;
};

function renderKeyBadge(key: string) {
  if (!key) return null;
  if (key === "PRI") {
    return (
      <Badge variant="default" className="gap-1 font-mono text-[10px]">
        <KeyRound className="size-2.5" aria-hidden="true" />
        PK
      </Badge>
    );
  }
  if (key === "UNI") {
    return (
      <Badge variant="secondary" className="font-mono text-[10px]">
        UNI
      </Badge>
    );
  }
  return (
    <Badge variant="outline" className="font-mono text-[10px]">
      {key}
    </Badge>
  );
}

export function TableStructureView({ detailsState }: TableStructureViewProps) {
  if (detailsState.status === "loading") {
    return (
      <output className="flex h-full items-center justify-center gap-2 p-6 text-xs text-muted-foreground">
        <Loader2 className="size-4 animate-spin" aria-hidden="true" />
        <span>Loading table structure...</span>
      </output>
    );
  }

  if (detailsState.status === "error") {
    return (
      <section aria-label="Table structure error" className="p-4">
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertTitle>
            {detailsState.error.code !== null
              ? `MySQL Error ${detailsState.error.code}`
              : "Failed to load table structure"}
          </AlertTitle>
          <AlertDescription className="font-mono text-xs">
            {detailsState.error.message}
          </AlertDescription>
        </Alert>
      </section>
    );
  }

  const { details } = detailsState;

  return (
    <div className="h-full overflow-auto p-4 space-y-6">
      <section aria-label="Table columns" className="space-y-2">
        <h2 className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
          Columns ({details.columns.length})
        </h2>
        <div className="overflow-hidden rounded-lg border border-border">
          <Table className="font-mono text-xs">
            <TableHeader className="bg-muted/60">
              <TableRow>
                <TableHead className="h-8 px-3">Column</TableHead>
                <TableHead className="h-8 px-3">Type</TableHead>
                <TableHead className="h-8 px-3">Nullable</TableHead>
                <TableHead className="h-8 px-3">Key</TableHead>
                <TableHead className="h-8 px-3">Default</TableHead>
                <TableHead className="h-8 px-3">Extra</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {details.columns.map((col) => (
                <TableRow key={col.name} className="h-8">
                  <TableCell className="px-3 py-1 font-medium text-foreground">
                    {col.name}
                  </TableCell>
                  <TableCell className="px-3 py-1 text-muted-foreground">
                    {col.dataType}
                  </TableCell>
                  <TableCell className="px-3 py-1">
                    {col.nullable ? "YES" : "NO"}
                  </TableCell>
                  <TableCell className="px-3 py-1">
                    {renderKeyBadge(col.key)}
                  </TableCell>
                  <TableCell className="px-3 py-1">
                    {col.defaultValue === null ? (
                      <span className="italic text-muted-foreground/70">
                        NULL
                      </span>
                    ) : (
                      col.defaultValue
                    )}
                  </TableCell>
                  <TableCell className="px-3 py-1 text-muted-foreground">
                    {col.extra}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </section>

      <section aria-label="Table indexes" className="space-y-2">
        <h2 className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
          Indexes ({details.indexes.length})
        </h2>
        {details.indexes.length === 0 ? (
          <p className="text-xs text-muted-foreground">No indexes defined.</p>
        ) : (
          <div className="overflow-hidden rounded-lg border border-border">
            <Table className="font-mono text-xs">
              <TableHeader className="bg-muted/60">
                <TableRow>
                  <TableHead className="h-8 px-3">Index</TableHead>
                  <TableHead className="h-8 px-3">Type</TableHead>
                  <TableHead className="h-8 px-3">Columns</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {details.indexes.map((idx) => (
                  <TableRow key={idx.name} className="h-8">
                    <TableCell className="px-3 py-1 font-medium text-foreground">
                      {idx.name}
                    </TableCell>
                    <TableCell className="px-3 py-1">
                      <Badge
                        variant={idx.unique ? "secondary" : "outline"}
                        className="font-mono text-[10px]"
                      >
                        {idx.unique ? "UNIQUE" : "INDEX"}
                      </Badge>
                    </TableCell>
                    <TableCell className="px-3 py-1 text-muted-foreground">
                      {idx.columns.join(", ")}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        )}
      </section>
    </div>
  );
}
