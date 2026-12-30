import { zodResolver } from "@hookform/resolvers/zod";
import { AlertCircle, Loader2 } from "lucide-react";
import { Controller, useForm } from "react-hook-form";
import { Alert, AlertDescription } from "@/components/ui/alert";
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
  connectionFormSchema,
  DEFAULT_MYSQL_PORT,
  toSaveConnectionInput,
  type ConnectionFormValues,
  type ParsedConnectionForm,
} from "@/lib/connectionSchema";
import type { AppError, SaveConnectionInput } from "@/types/db";

type ConnectionDialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onConnect: (input: SaveConnectionInput) => Promise<void>;
  isSubmitting: boolean;
  serverError: AppError | null;
};

export function ConnectionDialog({
  open,
  onOpenChange,
  onConnect,
  isSubmitting,
  serverError,
}: ConnectionDialogProps) {
  const {
    register,
    handleSubmit,
    control,
    formState: { errors },
  } = useForm<ConnectionFormValues, unknown, ParsedConnectionForm>({
    resolver: zodResolver(connectionFormSchema),
    defaultValues: {
      name: "",
      host: "localhost",
      port: DEFAULT_MYSQL_PORT,
      user: "",
      password: "",
      database: "",
      useSsl: false,
    },
  });

  const submit = handleSubmit(async (parsed) => {
    await onConnect(toSaveConnectionInput(parsed));
  });

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>New connection</DialogTitle>
          <DialogDescription>
            Connect to a MySQL server. Passwords are kept out of logs and never
            returned to the UI.
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={submit} noValidate className="space-y-4">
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

          <div className="space-y-1.5">
            <Label htmlFor="conn-name">Name</Label>
            <Input
              id="conn-name"
              placeholder="Local MySQL"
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
                placeholder="root"
                autoComplete="username"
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
                autoComplete="current-password"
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

          <div className="flex items-center gap-2 pt-1">
            <Controller
              control={control}
              name="useSsl"
              render={({ field }) => (
                <Checkbox
                  id="conn-ssl"
                  checked={field.value}
                  onCheckedChange={(checked) => field.onChange(Boolean(checked))}
                />
              )}
            />
            <Label htmlFor="conn-ssl" className="cursor-pointer font-normal">
              Use SSL
            </Label>
          </div>

          <DialogFooter>
            <Button type="submit" disabled={isSubmitting}>
              {isSubmitting && (
                <Loader2 className="mr-2 size-4 animate-spin" aria-hidden="true" />
              )}
              {isSubmitting ? "Connecting..." : "Connect"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
