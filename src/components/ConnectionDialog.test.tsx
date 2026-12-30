import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { ConnectionDialog } from "./ConnectionDialog";

describe("ConnectionDialog", () => {
  it("validates required fields and surfaces inline errors", async () => {
    const user = userEvent.setup();
    const onConnect = vi.fn().mockResolvedValue(undefined);

    render(
      <ConnectionDialog
        open={true}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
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
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={onConnect}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={false}
        serverError={null}
      />
    );

    await user.type(screen.getByLabelText(/^name$/i), "Docker MySQL");
    const portInput = screen.getByLabelText(/^port$/i);
    await user.clear(portInput);
    await user.type(portInput, "3307");
    await user.type(screen.getByLabelText(/^user$/i), "rsql");
    await user.type(screen.getByLabelText(/^password$/i), "rsql_pass");
    await user.type(screen.getByLabelText(/database/i), "rsql_test");
    await user.click(screen.getByRole("checkbox", { name: /use ssl/i }));
    await user.click(screen.getByRole("button", { name: /^connect$/i }));

    await waitFor(() => {
      expect(onConnect).toHaveBeenCalledWith({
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

  it("tests connection without saving and displays success notice", async () => {
    const user = userEvent.setup();
    const onTestConnection = vi.fn().mockResolvedValue(undefined);
    const onConnect = vi.fn().mockResolvedValue(undefined);

    const { container } = render(
      <ConnectionDialog
        open={true}
        onOpenChange={vi.fn()}
        onTestConnection={onTestConnection}
        onConnect={onConnect}
        isTesting={false}
        testSucceeded={true}
        isSubmitting={false}
        serverError={null}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(
      /connection successful/i
    );

    await user.type(screen.getByLabelText(/^name$/i), "Docker MySQL");
    await user.type(screen.getByLabelText(/^user$/i), "rsql");
    await user.click(
      screen.getByRole("button", { name: /test connection/i })
    );

    await waitFor(() => {
      expect(onTestConnection).toHaveBeenCalledWith({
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

  it("disables both actions while connecting and renders server error alert", () => {
    render(
      <ConnectionDialog
        open={true}
        onOpenChange={vi.fn()}
        onTestConnection={vi.fn()}
        onConnect={vi.fn()}
        isTesting={false}
        testSucceeded={false}
        isSubmitting={true}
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
});
