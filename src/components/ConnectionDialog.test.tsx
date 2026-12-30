import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { ConnectionDialog } from "./ConnectionDialog";

const existingConnection = {
  id: "conn-1",
  engine: "mysql" as const,
  name: "Docker MySQL",
  host: "localhost",
  port: 3307,
  user: "rsql",
  database: "rsql_test",
  useSsl: false,
};

describe("ConnectionDialog", () => {
  it("validates required fields and surfaces inline errors", async () => {
    const user = userEvent.setup();
    const onConnect = vi.fn().mockResolvedValue(undefined);

    render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    await user.click(screen.getByRole("button", { name: /^connect$/i }));

    expect(await screen.findByText("Name is required")).toBeInTheDocument();
    expect(screen.getByText("User is required")).toBeInTheDocument();
    expect(onConnect).not.toHaveBeenCalled();
  });

  it("submits normalized values for the 7 SPEC fields", async () => {
    const user = userEvent.setup();
    const onConnect = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    await user.type(screen.getByLabelText(/^name$/i), "Docker MySQL");
    const portInput = screen.getByLabelText(/^port$/i);
    await user.clear(portInput);
    await user.type(portInput, "3307");
    await user.type(screen.getByLabelText(/^user$/i), "rsql");
    await user.type(screen.getByLabelText(/^password$/i), "rsql_pass");
    await user.type(
      screen.getByLabelText(/database \(optional\)/i),
      "rsql_test"
    );
    await user.click(screen.getByRole("checkbox", { name: /use ssl/i }));
    await user.click(screen.getByRole("button", { name: /^connect$/i }));

    await waitFor(() => {
      expect(onConnect).toHaveBeenCalledWith({
        engine: "mysql",
        name: "Docker MySQL",
        host: "localhost",
        port: 3307,
        user: "rsql",
        password: "rsql_pass",
        database: "rsql_test",
        useSsl: true,
      });
    });

    expect(await axe(container)).toHaveNoViolations();
  });

  it("allows selecting PostgreSQL engine and auto-updates default port to 5432", async () => {
    const user = userEvent.setup();
    const onConnect = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    const engineTrigger = screen.getByRole("combobox", {
      name: /database type/i,
    });
    expect(engineTrigger).toHaveTextContent("MySQL");
    expect(screen.getByLabelText(/^port$/i)).toHaveValue(3306);

    await user.click(engineTrigger);
    await user.click(await screen.findByRole("option", { name: "PostgreSQL" }));

    expect(engineTrigger).toHaveTextContent("PostgreSQL");
    expect(screen.getByLabelText(/^port$/i)).toHaveValue(5432);

    await user.type(screen.getByLabelText(/^name$/i), "Docker Postgres");
    await user.type(screen.getByLabelText(/^user$/i), "rsql");
    await user.type(screen.getByLabelText(/^password$/i), "rsql_pass");
    await user.click(screen.getByRole("button", { name: /^connect$/i }));

    await waitFor(() => {
      expect(onConnect).toHaveBeenCalledWith({
        engine: "postgres",
        name: "Docker Postgres",
        host: "localhost",
        port: 5432,
        user: "rsql",
        password: "rsql_pass",
        database: null,
        useSsl: false,
      });
    });
    expect(await axe(container)).toHaveNoViolations();
  });

  it("allows selecting SQL Server engine and auto-updates default port to 1433", async () => {
    const user = userEvent.setup();
    const onConnect = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    const engineTrigger = screen.getByRole("combobox", {
      name: /database type/i,
    });
    await user.click(engineTrigger);
    await user.click(await screen.findByRole("option", { name: "SQL Server" }));

    expect(engineTrigger).toHaveTextContent("SQL Server");
    expect(screen.getByLabelText(/^port$/i)).toHaveValue(1433);

    await user.type(screen.getByLabelText(/^name$/i), "Docker MSSQL");
    await user.type(screen.getByLabelText(/^user$/i), "sa");
    await user.type(screen.getByLabelText(/^password$/i), "Rsql_Pass123!");
    await user.click(screen.getByRole("button", { name: /^connect$/i }));

    await waitFor(() => {
      expect(onConnect).toHaveBeenCalledWith({
        engine: "mssql",
        name: "Docker MSSQL",
        host: "localhost",
        port: 1433,
        user: "sa",
        password: "Rsql_Pass123!",
        database: null,
        useSsl: false,
      });
    });
    expect(await axe(container)).toHaveNoViolations();
  });

  it("tests connection without saving and displays success notice", async () => {
    const user = userEvent.setup();
    const onTestConnection = vi.fn().mockResolvedValue(undefined);
    const onConnect = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={onTestConnection}
        onConnect={onConnect}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={true}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(
      /connection successful/i
    );

    await user.type(screen.getByLabelText(/^name$/i), "Docker MySQL");
    await user.type(screen.getByLabelText(/^user$/i), "rsql");
    await user.click(screen.getByRole("button", { name: /test connection/i }));

    await waitFor(() => {
      expect(onTestConnection).toHaveBeenCalledWith({
        id: null,
        engine: "mysql",
        name: "Docker MySQL",
        host: "localhost",
        port: 3306,
        user: "rsql",
        password: "",
        database: null,
        useSsl: false,
      });
    });
    expect(onConnect).not.toHaveBeenCalled();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("pre-fills metadata in edit mode, keeps password blank by default, and sends null password when unchanged", async () => {
    const user = userEvent.setup();
    const onUpdate = vi.fn().mockResolvedValue(undefined);
    const onDelete = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={existingConnection}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={vi.fn()}
        onUpdate={onUpdate}
        onDelete={onDelete}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    expect(screen.getByLabelText(/^name$/i)).toHaveValue("Docker MySQL");
    expect(screen.getByLabelText(/^password$/i)).toHaveValue("");

    await user.click(screen.getByRole("button", { name: /save & connect/i }));

    await waitFor(() => {
      expect(onUpdate).toHaveBeenCalledWith({
        id: "conn-1",
        engine: "mysql",
        name: "Docker MySQL",
        host: "localhost",
        port: 3307,
        user: "rsql",
        password: null,
        database: "rsql_test",
        useSsl: false,
      });
    });

    // Trigger Delete confirmation dialog and confirm deletion.
    await user.click(screen.getByRole("button", { name: /^delete$/i }));
    const confirmDialog = await screen.findByRole("alertdialog");
    expect(confirmDialog).toHaveTextContent(/delete connection/i);

    const deleteButtons = screen.getAllByRole("button", { name: /^delete$/i });
    const confirmButton = deleteButtons[deleteButtons.length - 1];
    if (confirmButton) {
      await user.click(confirmButton);
    }

    await waitFor(() => {
      expect(onDelete).toHaveBeenCalledWith("conn-1");
    });
    expect(await axe(container)).toHaveNoViolations();
  });

  it("disables actions while connecting and renders server error alert", () => {
    render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={vi.fn()}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={true}
        isDeleting={false}
        serverError={{ code: 1045, message: "Access denied for user" }}
      />
    );

    expect(screen.getByRole("button", { name: /connecting/i })).toBeDisabled();
    expect(
      screen.getByRole("button", { name: /test connection/i })
    ).toBeDisabled();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Error 1045: Access denied for user"
    );
  });

  it("warns when SSL is disabled for a remote host and hides warning when SSL is enabled", async () => {
    const user = userEvent.setup();
    const { container } = render(
      <ConnectionDialog
        open={true}
        editingConnection={null}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={vi.fn()}
        onUpdate={vi.fn()}
        onDelete={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        isDeleting={false}
        serverError={null}
      />
    );

    // Localhost default should not show remote unencrypted warning
    expect(
      screen.queryByText(/connection is unencrypted/i)
    ).not.toBeInTheDocument();

    const hostInput = await screen.findByLabelText(/^host$/i);
    fireEvent.change(hostInput, { target: { value: "db.example.com" } });

    expect(
      await screen.findByText(/connection is unencrypted/i)
    ).toBeInTheDocument();

    // Enabling SSL hides the warning
    await user.click(screen.getByRole("checkbox", { name: /use ssl/i }));
    await waitFor(() => {
      expect(
        screen.queryByText(/connection is unencrypted/i)
      ).not.toBeInTheDocument();
    });
    expect(await axe(container)).toHaveNoViolations();
  });
});
