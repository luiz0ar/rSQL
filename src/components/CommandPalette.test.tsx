import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { CommandPalette } from "./CommandPalette";

const savedConnections = [
  {
    id: "conn-1",
    engine: "mysql" as const,
    name: "Docker MySQL",
    host: "localhost",
    port: 3307,
    user: "rsql",
    database: "rsql_test",
    useSsl: false,
  },
  {
    id: "conn-2",
    engine: "postgres" as const,
    name: "Docker Postgres",
    host: "localhost",
    port: 5433,
    user: "rsql",
    database: "rsql_test",
    useSsl: false,
  },
  {
    id: "conn-3",
    engine: "mssql" as const,
    name: "Docker MSSQL",
    host: "localhost",
    port: 1434,
    user: "sa",
    database: "rsql_test",
    useSsl: false,
  },
];

describe("CommandPalette", () => {
  it("lists actions and saved connections and invokes selected command", async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    const onSelectConnection = vi.fn();
    const onToggleTheme = vi.fn();

    const { container } = render(
      <CommandPalette
        open={true}
        onOpenChange={onOpenChange}
        connections={savedConnections}
        activeConnectionId={null}
        isRunning={false}
        themePreference="light"
        resolvedTheme="light"
        onRunQuery={vi.fn()}
        onCancelQuery={vi.fn()}
        onFocusEditor={vi.fn()}
        onNewQueryTab={vi.fn()}
        onCloseActiveTab={vi.fn()}
        onToggleSidebar={vi.fn()}
        onRefreshSchema={vi.fn()}
        onOpenNewConnection={vi.fn()}
        onSelectConnection={onSelectConnection}
        onToggleTheme={onToggleTheme}
        onResetSystemTheme={vi.fn()}
        onOpenShortcuts={vi.fn()}
      />
    );

    expect(screen.getByText("Run query")).toBeInTheDocument();
    expect(screen.getByText("Docker MySQL")).toBeInTheDocument();
    expect(screen.getByText("Switch to dark theme")).toBeInTheDocument();
    expect(screen.getByText("Use system theme")).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();

    await user.click(screen.getByText("Docker MySQL"));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    expect(onSelectConnection).toHaveBeenCalledWith("conn-1");
  });

  it("shows Cancel running query when a query is running", () => {
    render(
      <CommandPalette
        open={true}
        onOpenChange={vi.fn()}
        connections={savedConnections}
        activeConnectionId="conn-1"
        isRunning={true}
        themePreference="system"
        resolvedTheme="dark"
        onRunQuery={vi.fn()}
        onCancelQuery={vi.fn()}
        onFocusEditor={vi.fn()}
        onNewQueryTab={vi.fn()}
        onCloseActiveTab={vi.fn()}
        onToggleSidebar={vi.fn()}
        onRefreshSchema={vi.fn()}
        onOpenNewConnection={vi.fn()}
        onSelectConnection={vi.fn()}
        onToggleTheme={vi.fn()}
        onResetSystemTheme={vi.fn()}
        onOpenShortcuts={vi.fn()}
      />
    );

    expect(screen.getByText("Cancel running query")).toBeInTheDocument();
    expect(screen.queryByText("Run query")).not.toBeInTheDocument();
    expect(screen.getByText("Switch to light theme")).toBeInTheDocument();
    expect(screen.queryByText("Use system theme")).not.toBeInTheDocument();
  });
});
