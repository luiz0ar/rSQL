import { useEffect, useState } from "react";
import { zodResolver } from "@hookform/resolvers/zod";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Loader2,
  Trash2,
} from "lucide-react";
import { Controller, useForm, useWatch } from "react-hook-form";
import {
  DATABASE_ENGINE_LABELS,
  DATABASE_ENGINES,
  DatabaseIcon,
} from "@/components/DatabaseIcon";
import { Alert, AlertDescription } from "@/components/ui/alert";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@/components/ui/select";
import {
  connectionFormSchema,
  DEFAULT_MYSQL_PORT,
  defaultPortForEngine,
  toSaveConnectionInput,
  toTestConnectionInput,
  toUpdateConnectionInput,
  type ConnectionFormValues,
  type ParsedConnectionForm,
} from "@/lib/connectionSchema";
import type {
  AppError,
  ConnectionSummary,
  DatabaseEngine,
  SaveConnectionInput,
  TestConnectionInput,
  UpdateConnectionInput,
} from "@/types/db";

type ConnectionDialogProps = {
  open: boolean;
  editingConnection: ConnectionSummary | null;
  onOpenChange: (open: boolean) => void;
  onTestConnection: (input: TestConnectionInput) => Promise<void>;
  onConnect: (input: SaveConnectionInput) => Promise<void>;
  onUpdate: (input: UpdateConnectionInput) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
  isTesting: boolean;
  testSucceeded: boolean;
  isSubmitting: boolean;
  isDeleting: boolean;
  serverError: AppError | null;
};

const LOOPBACK_HOSTS = new Set(["localhost", "127.0.0.1", "::1", "[::1]"]);

function isLoopbackHost(host: string): boolean {
  return LOOPBACK_HOSTS.has(host.trim().toLowerCase());
}

export function ConnectionDialog({
  open,
  editingConnection,
  onOpenChange,
  onTestConnection,
  onConnect,
  onUpdate,
  onDelete,
  isTesting,
  testSucceeded,
  isSubmitting,
  isDeleting,
  serverError,
}: ConnectionDialogProps) {
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);

  const isEditMode = editingConnection !== null;

  const {
    register,
    handleSubmit,
    control,
    reset,
    setFocus,
    setValue,
    getValues,
    formState: { errors },
  } = useForm<ConnectionFormValues, unknown, ParsedConnectionForm>({
    resolver: zodResolver(connectionFormSchema),
    defaultValues: {
      engine: "mysql",
      name: "",
      host: "localhost",
      port: DEFAULT_MYSQL_PORT,
      user: "",
      password: "",
      database: "",
      useSsl: false,
    },
  });

  const watchedEngine = useWatch({ control, name: "engine" });
  const watchedHost = useWatch({ control, name: "host" }) ?? "";
  const watchedUseSsl = useWatch({ control, name: "useSsl" }) ?? false;
  const selectedEngine: DatabaseEngine =
    watchedEngine === "postgres" || watchedEngine === "mssql"
      ? watchedEngine
      : "mysql";
  const showUnencryptedWarning =
    !watchedUseSsl &&
    watchedHost.trim().length > 0 &&
    !isLoopbackHost(watchedHost);

  useEffect(() => {
    if (!open) {
      return;
    }

    if (editingConnection) {
      reset({
        engine: editingConnection.engine,
        name: editingConnection.name,
        host: editingConnection.host,
        port: editingConnection.port,
        user: editingConnection.user,
        password: "",
        database: editingConnection.database ?? "",
        useSsl: editingConnection.useSsl,
      });
      if (serverError) {
        window.requestAnimationFrame(() => setFocus("password"));
      }
    } else {
      reset({
        engine: "mysql",
        name: "",
        host: "localhost",
        port: DEFAULT_MYSQL_PORT,
        user: "",
        password: "",
        database: "",
        useSsl: false,
      });
    }
  }, [editingConnection, open, reset, serverError, setFocus]);

  const isBusy = isSubmitting || isTesting || isDeleting;

  const submitPrimary = handleSubmit(async (parsed) => {
    if (editingConnection) {
      await onUpdate(toUpdateConnectionInput(editingConnection.id, parsed));
    } else {
      await onConnect(toSaveConnectionInput(parsed));
    }
  });

  const submitTest = handleSubmit(async (parsed) => {
    await onTestConnection(
      toTestConnectionInput(editingConnection?.id ?? null, parsed)
    );
  });

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>
              {isEditMode ? "Edit connection" : "New connection"}
            </DialogTitle>
            <DialogDescription>
              {isEditMode
                ? "Update connection settings. Leave Password blank to keep the saved password in Windows Credential Manager."
                : "Connect to a MySQL, PostgreSQL, or SQL Server instance. Passwords are stored only in the Windows Credential Manager and never returned to the UI."}
            </DialogDescription>
          </DialogHeader>

          <form onSubmit={submitPrimary} noValidate className="space-y-4">
            {serverError && (
              <Alert variant="destructive">
                <AlertCircle className="size-4" aria-hidden="true" />
                <AlertDescription className="font-mono text-xs">
                  {serverError.code !== null
                    ? `Error ${serverError.code}: ${serverError.message}`
                    : serverError.message}
                </AlertDescription>
              </Alert>
            )}

            {testSucceeded && !serverError && (
              <output className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-700 dark:text-emerald-400">
                <CheckCircle2 className="size-4 shrink-0" aria-hidden="true" />
                <span>Connection successful</span>
              </output>
            )}

            <div className="space-y-1.5">
              <Label htmlFor="conn-engine">Database type</Label>
              <Controller
                control={control}
                name="engine"
                render={({ field }) => {
                  const currentEngine = (field.value ?? "mysql") as DatabaseEngine;
                  return (
                    <Select
                      value={currentEngine}
                      disabled={isEditMode || isBusy}
                      onValueChange={(nextValue) => {
                        if (
                          nextValue !== "mysql" &&
                          nextValue !== "postgres" &&
                          nextValue !== "mssql"
                        ) {
                          return;
                        }
                        const prevDefault = defaultPortForEngine(currentEngine);
                        const currentPort = Number(getValues("port"));
                        field.onChange(nextValue);
                        if (!isEditMode && currentPort === prevDefault) {
                          setValue("port", defaultPortForEngine(nextValue));
                        }
                      }}
                    >
                      <SelectTrigger
                        id="conn-engine"
                        aria-label="Database type"
                        className="w-full"
                      >
                        <span className="flex items-center gap-2">
                          <DatabaseIcon
                            engine={currentEngine}
                            className="size-4 shrink-0"
                          />
                          <span>{DATABASE_ENGINE_LABELS[currentEngine]}</span>
                        </span>
                      </SelectTrigger>
                      <SelectContent align="start">
                        {DATABASE_ENGINES.map((engine) => (
                          <SelectItem key={engine} value={engine}>
                            <DatabaseIcon
                              engine={engine}
                              className="size-4 shrink-0"
                            />
                            <span>{DATABASE_ENGINE_LABELS[engine]}</span>
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  );
                }}
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="conn-name">Name</Label>
              <Input
                id="conn-name"
                placeholder={
                  selectedEngine === "postgres"
                    ? "Local PostgreSQL"
                    : selectedEngine === "mssql"
                      ? "Local SQL Server"
                      : "Local MySQL"
                }
                autoComplete="off"
                aria-invalid={Boolean(errors.name)}
                aria-describedby={errors.name ? "conn-name-error" : undefined}
                {...register("name")}
              />
              {errors.name && (
                <p
                  id="conn-name-error"
                  className="text-xs text-destructive"
                  role="alert"
                >
                  {errors.name.message}
                </p>
              )}
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div className="col-span-2 space-y-1.5">
                <Label htmlFor="conn-host">Host</Label>
                <Input
                  id="conn-host"
                  placeholder="localhost"
                  autoComplete="off"
                  aria-invalid={Boolean(errors.host)}
                  aria-describedby={errors.host ? "conn-host-error" : undefined}
                  {...register("host")}
                />
                {errors.host && (
                  <p
                    id="conn-host-error"
                    className="text-xs text-destructive"
                    role="alert"
                  >
                    {errors.host.message}
                  </p>
                )}
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="conn-port">Port</Label>
                <Input
                  id="conn-port"
                  type="number"
                  inputMode="numeric"
                  min={1}
                  max={65535}
                  aria-invalid={Boolean(errors.port)}
                  aria-describedby={errors.port ? "conn-port-error" : undefined}
                  {...register("port")}
                />
                {errors.port && (
                  <p
                    id="conn-port-error"
                    className="text-xs text-destructive"
                    role="alert"
                  >
                    {errors.port.message}
                  </p>
                )}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="conn-user">User</Label>
                <Input
                  id="conn-user"
                  placeholder={
                    selectedEngine === "postgres"
                      ? "postgres"
                      : selectedEngine === "mssql"
                        ? "sa"
                        : "root"
                  }
                  autoComplete="off"
                  aria-invalid={Boolean(errors.user)}
                  aria-describedby={errors.user ? "conn-user-error" : undefined}
                  {...register("user")}
                />
                {errors.user && (
                  <p
                    id="conn-user-error"
                    className="text-xs text-destructive"
                    role="alert"
                  >
                    {errors.user.message}
                  </p>
                )}
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="conn-password">Password</Label>
                <Input
                  id="conn-password"
                  type="password"
                  autoComplete="new-password"
                  placeholder={
                    isEditMode ? "Leave blank to keep saved" : undefined
                  }
                  {...register("password")}
                />
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="conn-database">Database (optional)</Label>
              <Input
                id="conn-database"
                placeholder="rsql_test"
                autoComplete="off"
                {...register("database")}
              />
            </div>

            <div className="space-y-2 pt-1">
              <div className="flex items-center gap-2">
                <Controller
                  control={control}
                  name="useSsl"
                  render={({ field }) => (
                    <Checkbox
                      id="conn-ssl"
                      checked={field.value}
                      onCheckedChange={(checked) =>
                        field.onChange(Boolean(checked))
                      }
                    />
                  )}
                />
                <Label
                  htmlFor="conn-ssl"
                  className="cursor-pointer font-normal"
                >
                  Use SSL
                </Label>
              </div>
              {showUnencryptedWarning && (
                <p className="flex items-start gap-1.5 rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5 text-xs text-amber-700 dark:text-amber-400">
                  <AlertTriangle
                    className="mt-0.5 size-3.5 shrink-0"
                    aria-hidden="true"
                  />
                  <span>
                    {selectedEngine === "mssql"
                      ? "Server certificate is not verified while SSL is disabled. Enable SSL for remote servers."
                      : "Connection is unencrypted. Enable SSL for remote servers containing sensitive data."}
                  </span>
                </p>
              )}
            </div>

            <DialogFooter className="flex-row items-center justify-between gap-2 sm:justify-between">
              {isEditMode ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  disabled={isBusy}
                  onClick={() => setConfirmDeleteOpen(true)}
                  className="text-destructive hover:cursor-pointer hover:bg-destructive/10 hover:text-destructive"
                >
                  <Trash2 className="mr-1.5 size-3.5" aria-hidden="true" />
                  Delete
                </Button>
              ) : (
                <span />
              )}

              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  variant="outline"
                  disabled={isBusy}
                  onClick={() => void submitTest()}
                  className="hover:cursor-pointer"
                >
                  {isTesting && (
                    <Loader2
                      className="mr-2 size-4 animate-spin"
                      aria-hidden="true"
                    />
                  )}
                  {isTesting ? "Testing..." : "Test connection"}
                </Button>

                <Button
                  type="submit"
                  disabled={isBusy}
                  className="hover:cursor-pointer"
                >
                  {isSubmitting && (
                    <Loader2
                      className="mr-2 size-4 animate-spin"
                      aria-hidden="true"
                    />
                  )}
                  {isSubmitting
                    ? "Connecting..."
                    : isEditMode
                      ? "Save & Connect"
                      : "Connect"}
                </Button>
              </div>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>

      <AlertDialog
        open={open && confirmDeleteOpen}
        onOpenChange={setConfirmDeleteOpen}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete connection?</AlertDialogTitle>
            <AlertDialogDescription>
              This removes{" "}
              <span className="font-medium text-foreground">
                {editingConnection?.name}
              </span>{" "}
              and its saved password from Windows Credential Manager.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel
              disabled={isDeleting}
              className="hover:cursor-pointer"
            >
              Cancel
            </AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={isDeleting}
              className="hover:cursor-pointer"
              onClick={() => {
                if (editingConnection) {
                  void onDelete(editingConnection.id);
                }
              }}
            >
              {isDeleting ? "Deleting..." : "Delete"}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
