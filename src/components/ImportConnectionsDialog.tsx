import { useId, useRef, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  CheckCircle2,
  ClipboardPaste,
  FileUp,
  KeyRound,
  Loader2,
  Lock,
  Upload,
} from "lucide-react";
import { DatabaseIcon } from "@/components/DatabaseIcon";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type {
  ImportCandidatePreview,
  ImportCommitResult,
  ImportPreviewResponse,
  ImportSource,
} from "@/types/db";

const MAX_IMPORT_BYTES = 2 * 1024 * 1024;

type SourceMeta = {
  value: ImportSource;
  label: string;
  hint: string;
};

const DEFAULT_SOURCE_OPTION: SourceMeta = {
  value: "auto",
  label: "Auto-detect format",
  hint: "Supports DBeaver, DataGrip, HeidiSQL, Beekeeper Studio JSON, pgAdmin 4, MySQL Workbench, and Connection URLs / .env.",
};

const SOURCE_OPTIONS: SourceMeta[] = [
  DEFAULT_SOURCE_OPTION,
  {
    value: "dbeaver",
    label: "DBeaver (data-sources.json)",
    hint: "Located in your DBeaver workspace under .metadata/dbeaver/.dbeaver/data-sources.json.",
  },
  {
    value: "datagrip",
    label: "DataGrip / JetBrains (dataSources.xml)",
    hint: "Upload .idea/dataSources.xml or copy a data source in DataGrip (Ctrl+C) and paste it here.",
  },
  {
    value: "heidisql",
    label: "HeidiSQL (exported .txt)",
    hint: "In HeidiSQL, use File → Export settings... or upload portable_settings.txt.",
  },
  {
    value: "beekeeper",
    label: "Beekeeper Studio (JSON export)",
    hint: "Export the saved_connection table from Beekeeper's app.db as JSON.",
  },
  {
    value: "pgadmin",
    label: "pgAdmin 4 (servers.json)",
    hint: "In pgAdmin 4, use Tools → Import/Export Servers... to export servers.json.",
  },
  {
    value: "workbench",
    label: "MySQL Workbench (connections.xml)",
    hint: "Located in %APPDATA%\\MySQL\\Workbench\\connections.xml (or ~/Library/Application Support/MySQL/Workbench).",
  },
  {
    value: "urls",
    label: "Connection URLs / .env",
    hint: "Paste one or more mysql://, postgres://, or sqlserver:// URLs (or .env lines like DATABASE_URL=...).",
  },
];

function sourceLabel(source: ImportSource): string {
  return (
    SOURCE_OPTIONS.find((item) => item.value === source)?.label ?? source
  );
}

type ImportConnectionsDialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onPreview: (
    content: string,
    source: ImportSource
  ) => Promise<ImportPreviewResponse>;
  onCommit: (selectedIds: string[]) => Promise<ImportCommitResult | null>;
  onClearPending: () => void;
};

export function ImportConnectionsDialog({
  open,
  onOpenChange,
  onPreview,
  onCommit,
  onClearPending,
}: ImportConnectionsDialogProps) {
  const sourceSelectId = useId();
  const pasteTextareaId = useId();
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const [source, setSource] = useState<ImportSource>("auto");
  const [inputTab, setInputTab] = useState<"file" | "paste">("file");
  const [rawContent, setRawContent] = useState("");
  const [fileName, setFileName] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);

  const [preview, setPreview] = useState<ImportPreviewResponse | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [isParsing, setIsParsing] = useState(false);
  const [isCommitting, setIsCommitting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const resetState = () => {
    setSource("auto");
    setInputTab("file");
    setRawContent("");
    setFileName(null);
    setIsDragOver(false);
    setPreview(null);
    setSelectedIds(new Set());
    setIsParsing(false);
    setIsCommitting(false);
    setErrorMessage(null);
    onClearPending();
  };

  const handleDialogOpenChange = (nextOpen: boolean) => {
    if (!nextOpen) {
      resetState();
    }
    onOpenChange(nextOpen);
  };

  const activeSourceMeta =
    SOURCE_OPTIONS.find((item) => item.value === source) ??
    DEFAULT_SOURCE_OPTION;

  const loadFile = async (file: File) => {
    setErrorMessage(null);
    if (file.size > MAX_IMPORT_BYTES) {
      setErrorMessage("Selected file exceeds the 2 MB size limit.");
      return;
    }
    try {
      const text = await file.text();
      setFileName(file.name);
      setRawContent(text);
    } catch {
      setErrorMessage("Could not read the selected file.");
    }
  };

  const handlePreview = async () => {
    setErrorMessage(null);
    if (!rawContent.trim()) {
      setErrorMessage("Choose a configuration file or paste connection text first.");
      return;
    }

    setIsParsing(true);
    try {
      const response = await onPreview(rawContent, source);
      setPreview(response);
      // Duplicates are unchecked by default so re-importing never creates surprises.
      const defaultSelected = new Set(
        response.candidates
          .filter((c) => !c.isDuplicate)
          .map((c) => c.tempId)
      );
      setSelectedIds(defaultSelected);
    } catch (err) {
      const msg =
        typeof err === "object" &&
        err !== null &&
        "message" in err &&
        typeof (err as { message: unknown }).message === "string"
          ? (err as { message: string }).message
          : "Failed to parse the provided configuration.";
      setErrorMessage(msg);
    } finally {
      setIsParsing(false);
    }
  };

  const handleToggleCandidate = (tempId: string, checked: boolean) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (checked) {
        next.add(tempId);
      } else {
        next.delete(tempId);
      }
      return next;
    });
  };

  const handleToggleAll = () => {
    if (!preview) return;
    if (selectedIds.size === preview.candidates.length) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(preview.candidates.map((c) => c.tempId)));
    }
  };

  const handleBack = () => {
    setPreview(null);
    setSelectedIds(new Set());
    setErrorMessage(null);
    onClearPending();
  };

  const handleCommit = async () => {
    if (!preview || selectedIds.size === 0) return;
    setIsCommitting(true);
    setErrorMessage(null);
    try {
      const result = await onCommit(Array.from(selectedIds));
      if (result) {
        handleDialogOpenChange(false);
      }
    } catch (err) {
      const msg =
        typeof err === "object" &&
        err !== null &&
        "message" in err &&
        typeof (err as { message: unknown }).message === "string"
          ? (err as { message: string }).message
          : "Failed to save imported connections.";
      setErrorMessage(msg);
    } finally {
      setIsCommitting(false);
    }
  };

  const allSelected =
    preview !== null &&
    preview.candidates.length > 0 &&
    selectedIds.size === preview.candidates.length;

  return (
    <Dialog open={open} onOpenChange={handleDialogOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Import connections</DialogTitle>
          <DialogDescription>
            {preview
              ? "Review the detected servers and choose which ones to add to rSQL."
              : "Import saved servers from another SQL client or paste connection URLs. Unsupported database engines fail fast before import."}
          </DialogDescription>
        </DialogHeader>

        {errorMessage && (
          <Alert variant="destructive" role="alert">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription>{errorMessage}</AlertDescription>
          </Alert>
        )}

        {!preview ? (
          <div className="space-y-4">
            <div className="space-y-1.5">
              <Label htmlFor={sourceSelectId}>Source format</Label>
              <Select
                value={source}
                onValueChange={(value) => {
                  if (value) setSource(value as ImportSource);
                }}
                disabled={isParsing}
              >
                <SelectTrigger id={sourceSelectId} className="w-full">
                  <SelectValue>{activeSourceMeta.label}</SelectValue>
                </SelectTrigger>
                <SelectContent>
                  {SOURCE_OPTIONS.map((option) => (
                    <SelectItem key={option.value} value={option.value}>
                      {option.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <p className="text-xs text-muted-foreground">
                {activeSourceMeta.hint}
              </p>
            </div>

            <Tabs
              value={inputTab}
              onValueChange={(val) => {
                if (val === "file" || val === "paste") {
                  setInputTab(val);
                  setErrorMessage(null);
                }
              }}
            >
              <TabsList className="grid w-full grid-cols-2">
                <TabsTrigger
                  value="file"
                  className="gap-1.5 hover:cursor-pointer"
                >
                  <FileUp className="size-3.5" aria-hidden="true" />
                  Upload file
                </TabsTrigger>
                <TabsTrigger
                  value="paste"
                  className="gap-1.5 hover:cursor-pointer"
                >
                  <ClipboardPaste className="size-3.5" aria-hidden="true" />
                  Paste text
                </TabsTrigger>
              </TabsList>

              <TabsContent value="file" className="mt-3">
                <input
                  ref={fileInputRef}
                  type="file"
                  accept=".json,.xml,.txt,.env,.ini"
                  className="sr-only"
                  aria-label="Choose configuration file"
                  onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) {
                      void loadFile(file);
                    }
                    event.target.value = "";
                  }}
                />
                <button
                  type="button"
                  disabled={isParsing}
                  onClick={() => fileInputRef.current?.click()}
                  onDragOver={(event) => {
                    event.preventDefault();
                    setIsDragOver(true);
                  }}
                  onDragLeave={() => setIsDragOver(false)}
                  onDrop={(event) => {
                    event.preventDefault();
                    setIsDragOver(false);
                    const file = event.dataTransfer.files?.[0];
                    if (file) {
                      void loadFile(file);
                    }
                  }}
                  className={`flex w-full flex-col items-center justify-center gap-2 rounded-lg border border-dashed px-4 py-7 text-center transition-colors hover:cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring ${
                    isDragOver
                      ? "border-primary bg-primary/5"
                      : "border-border bg-muted/20 hover:bg-muted/40"
                  }`}
                >
                  {fileName ? (
                    <>
                      <CheckCircle2
                        className="size-6 text-emerald-500"
                        aria-hidden="true"
                      />
                      <span className="text-sm font-medium text-foreground">
                        {fileName}
                      </span>
                      <span className="text-xs text-muted-foreground">
                        Click or drop another file to replace
                      </span>
                    </>
                  ) : (
                    <>
                      <Upload
                        className="size-6 text-muted-foreground"
                        aria-hidden="true"
                      />
                      <span className="text-sm font-medium text-foreground">
                        Click to choose a file or drag and drop
                      </span>
                      <span className="text-xs text-muted-foreground">
                        .json, .xml, .txt, .env, .ini (max 2 MB)
                      </span>
                    </>
                  )}
                </button>
              </TabsContent>

              <TabsContent value="paste" className="mt-3 space-y-1.5">
                <Label htmlFor={pasteTextareaId}>
                  Configuration or connection URLs
                </Label>
                <Textarea
                  id={pasteTextareaId}
                  value={rawContent}
                  onChange={(event) => {
                    setFileName(null);
                    setRawContent(event.target.value);
                  }}
                  placeholder="Paste data-sources.json, dataSources.xml, HeidiSQL settings, or postgres://user:pass@host:5432/db"
                  className="min-h-36 font-mono text-xs"
                  disabled={isParsing}
                />
              </TabsContent>
            </Tabs>

            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                onClick={() => handleDialogOpenChange(false)}
                disabled={isParsing}
                className="hover:cursor-pointer"
              >
                Cancel
              </Button>
              <Button
                type="button"
                onClick={() => void handlePreview()}
                disabled={isParsing || !rawContent.trim()}
                className="gap-1.5 hover:cursor-pointer"
              >
                {isParsing && (
                  <Loader2
                    className="size-3.5 animate-spin"
                    aria-hidden="true"
                  />
                )}
                {isParsing ? "Parsing..." : "Preview connections"}
              </Button>
            </DialogFooter>
          </div>
        ) : (
          <div className="space-y-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-xs text-muted-foreground">
                <span>Detected:</span>
                <Badge variant="secondary">
                  {sourceLabel(preview.detectedSource)}
                </Badge>
              </div>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={handleToggleAll}
                className="h-7 px-2 text-xs hover:cursor-pointer"
              >
                {allSelected ? "Deselect all" : "Select all"}
              </Button>
            </div>

            <div className="max-h-72 space-y-1.5 overflow-y-auto pr-1">
              {preview.candidates.map((candidate) => (
                <CandidateRow
                  key={candidate.tempId}
                  candidate={candidate}
                  checked={selectedIds.has(candidate.tempId)}
                  disabled={isCommitting}
                  onToggle={(checked) =>
                    handleToggleCandidate(candidate.tempId, checked)
                  }
                />
              ))}
            </div>

            <DialogFooter className="sm:justify-between">
              <Button
                type="button"
                variant="ghost"
                onClick={handleBack}
                disabled={isCommitting}
                className="gap-1.5 hover:cursor-pointer"
              >
                <ArrowLeft className="size-3.5" aria-hidden="true" />
                Back
              </Button>
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  variant="outline"
                  onClick={() => handleDialogOpenChange(false)}
                  disabled={isCommitting}
                  className="hover:cursor-pointer"
                >
                  Cancel
                </Button>
                <Button
                  type="button"
                  onClick={() => void handleCommit()}
                  disabled={isCommitting || selectedIds.size === 0}
                  className="gap-1.5 hover:cursor-pointer"
                >
                  {isCommitting && (
                    <Loader2
                      className="size-3.5 animate-spin"
                      aria-hidden="true"
                    />
                  )}
                  {isCommitting
                    ? "Importing..."
                    : `Import ${selectedIds.size} ${
                        selectedIds.size === 1 ? "connection" : "connections"
                      }`}
                </Button>
              </div>
            </DialogFooter>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}

type CandidateRowProps = {
  candidate: ImportCandidatePreview;
  checked: boolean;
  disabled: boolean;
  onToggle: (checked: boolean) => void;
};

function CandidateRow({
  candidate,
  checked,
  disabled,
  onToggle,
}: CandidateRowProps) {
  const checkboxId = useId();
  return (
    <div className="flex items-start gap-2.5 rounded-md border border-border bg-card/50 p-2.5 transition-colors hover:bg-muted/40">
      <Checkbox
        id={checkboxId}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(value) => onToggle(value === true)}
        aria-label={`Select ${candidate.name}`}
        className="mt-0.5 hover:cursor-pointer"
      />
      <label
        htmlFor={checkboxId}
        className="min-w-0 flex-1 space-y-1 hover:cursor-pointer"
      >
        <div className="flex flex-wrap items-center gap-1.5">
          <DatabaseIcon
            engine={candidate.engine}
            className="size-3.5 shrink-0"
          />
          <span className="truncate text-sm font-medium text-foreground">
            {candidate.name}
          </span>
          {candidate.isDuplicate && (
            <Badge variant="outline" className="text-[10px]">
              Already exists
            </Badge>
          )}
          {!candidate.hasPassword && (
            <Badge
              variant="secondary"
              className="gap-1 text-[10px] font-normal"
            >
              <KeyRound className="size-2.5" aria-hidden="true" />
              Password on connect
            </Badge>
          )}
          {candidate.useSsl && (
            <Badge
              variant="secondary"
              className="gap-1 text-[10px] font-normal text-emerald-600 dark:text-emerald-400"
            >
              <Lock className="size-2.5" aria-hidden="true" />
              TLS
            </Badge>
          )}
        </div>
        <p className="truncate font-mono text-[11px] text-muted-foreground">
          {candidate.user ? `${candidate.user}@` : ""}
          {candidate.host}:{candidate.port}
          {candidate.database ? `/${candidate.database}` : ""}
        </p>
      </label>
    </div>
  );
}
