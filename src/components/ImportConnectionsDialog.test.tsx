import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { ImportConnectionsDialog } from "@/components/ImportConnectionsDialog";
import type { ImportPreviewResponse } from "@/types/db";

const SAMPLE_PREVIEW: ImportPreviewResponse = {
  detectedSource: "dbeaver",
  candidates: [
    {
      tempId: "cand-1",
      engine: "postgres",
      name: "Analytics PG",
      host: "pg.internal",
      port: 5432,
      user: "analyst",
      database: "warehouse",
      useSsl: true,
      hasPassword: false,
      isDuplicate: false,
    },
    {
      tempId: "cand-2",
      engine: "mysql",
      name: "Existing MySQL",
      host: "localhost",
      port: 3307,
      user: "rsql",
      database: "rsql_test",
      useSsl: false,
      hasPassword: true,
      isDuplicate: true,
    },
  ],
};

describe("ImportConnectionsDialog", () => {
  it("parses pasted input, unchecks duplicates by default, commits selected IDs, and has no axe violations", async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    const onPreview = vi.fn().mockResolvedValue(SAMPLE_PREVIEW);
    const onCommit = vi
      .fn()
      .mockResolvedValue({ importedCount: 1, needingPasswordCount: 1 });
    const onClearPending = vi.fn();

    const { baseElement } = render(
      <ImportConnectionsDialog
        open
        onOpenChange={onOpenChange}
        onPreview={onPreview}
        onCommit={onCommit}
        onClearPending={onClearPending}
      />
    );

    expect(await axe(baseElement)).toHaveNoViolations();

    await user.click(screen.getByRole("tab", { name: /paste text/i }));
    const textarea = screen.getByLabelText(/configuration or connection urls/i);
    await user.type(textarea, "postgres://analyst@pg.internal:5432/warehouse");

    await user.click(
      screen.getByRole("button", { name: /preview connections/i })
    );

    await waitFor(() => {
      expect(onPreview).toHaveBeenCalledWith(
        "postgres://analyst@pg.internal:5432/warehouse",
        "auto"
      );
    });

    expect(await screen.findByText("Analytics PG")).toBeInTheDocument();
    expect(screen.getByText("Existing MySQL")).toBeInTheDocument();
    expect(screen.getByText("Already exists")).toBeInTheDocument();
    expect(screen.getByText("Password on connect")).toBeInTheDocument();

    const analyticsCheckbox = screen.getByRole("checkbox", {
      name: /select analytics pg/i,
    });
    const duplicateCheckbox = screen.getByRole("checkbox", {
      name: /select existing mysql/i,
    });
    expect(analyticsCheckbox).toBeChecked();
    expect(duplicateCheckbox).not.toBeChecked();

    expect(await axe(baseElement)).toHaveNoViolations();

    await user.click(
      screen.getByRole("button", { name: /import 1 connection/i })
    );

    await waitFor(() => {
      expect(onCommit).toHaveBeenCalledWith(["cand-1"]);
      expect(onOpenChange).toHaveBeenCalledWith(false);
    });
  });

  it("displays fail-fast alert when backend rejects an unsupported database engine", async () => {
    const user = userEvent.setup();
    const onPreview = vi.fn().mockRejectedValue({
      code: null,
      message:
        'Unsupported database engine "sqlite". rSQL currently supports MySQL, PostgreSQL, and SQL Server.',
    });

    render(
      <ImportConnectionsDialog
        open
        onOpenChange={vi.fn()}
        onPreview={onPreview}
        onCommit={vi.fn()}
        onClearPending={vi.fn()}
      />
    );

    await user.click(screen.getByRole("tab", { name: /paste text/i }));
    await user.type(
      screen.getByLabelText(/configuration or connection urls/i),
      "sqlite:///tmp/local.db"
    );
    await user.click(
      screen.getByRole("button", { name: /preview connections/i })
    );

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      /unsupported database engine "sqlite"/i
    );
  });
});
