import { useImperativeHandle, useRef, type Ref } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SqlEditorHandle } from "@/components/SqlEditor";
import App from "./App";

const mockListConnections = vi.fn();
const mockConnect = vi.fn();
const mockExecuteQuery = vi.fn();
const mockCancelQuery = vi.fn();
const mockSaveConnection = vi.fn();
const mockUpdateConnection = vi.fn();
const mockDeleteConnection = vi.fn();
const mockClearAllData = vi.fn();
const mockTestConnection = vi.fn();
const mockListDatabases = vi.fn();
const mockListTables = vi.fn();
const mockDescribeTable = vi.fn();
const mockPreviewTable = vi.fn();

vi.mock("@/lib/tauri", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/tauri")>();
  return {
    ...actual,
    listConnections: (...args: unknown[]) => mockListConnections(...args),
    connect: (...args: unknown[]) => mockConnect(...args),
    executeQuery: (...args: unknown[]) => mockExecuteQuery(...args),
    cancelQuery: (...args: unknown[]) => mockCancelQuery(...args),
    saveConnection: (...args: unknown[]) => mockSaveConnection(...args),
    updateConnection: (...args: unknown[]) => mockUpdateConnection(...args),
    deleteConnection: (...args: unknown[]) => mockDeleteConnection(...args),
    clearAllData: (...args: unknown[]) => mockClearAllData(...args),
    testConnection: (...args: unknown[]) => mockTestConnection(...args),
    listDatabases: (...args: unknown[]) => mockListDatabases(...args),
    listTables: (...args: unknown[]) => mockListTables(...args),
    describeTable: (...args: unknown[]) => mockDescribeTable(...args),
    previewTable: (...args: unknown[]) => mockPreviewTable(...args),
  };
});

// CodeMirror relies on browser layout APIs unavailable in jsdom; use a ref-capable textarea stand-in.
vi.mock("@/components/SqlEditor", () => ({
  SqlEditor: ({
    ref,
    value,
    onChange,
  }: {
    ref?: Ref<SqlEditorHandle>;
    value: string;
    resolvedTheme: "light" | "dark";
    onChange: (v: string) => void;
    onRun: (sql: string) => void;
  }) => {
    const innerRef = useRef<HTMLTextAreaElement | null>(null);
    useImperativeHandle(ref, () => ({
      focus: () => innerRef.current?.focus(),
    }));
    return (
      <textarea
        ref={innerRef}
        aria-label="SQL editor"
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
    );
  },
}));

const savedConn = {
  id: "conn-1",
  engine: "mysql" as const,
  name: "Docker MySQL",
  host: "localhost",
  port: 3307,
  user: "rsql",
  database: "rsql_test",
  useSsl: false,
};

async function connectSaved(user: ReturnType<typeof userEvent.setup>) {
  const trigger = await screen.findByRole("button", {
    name: /select connection/i,
  });
  trigger.focus();
  await user.keyboard("{Enter}");
  await user.click(await screen.findByText("Docker MySQL"));
  await waitFor(() => {
    expect(screen.getByRole("button", { name: /^run$/i })).toBeEnabled();
  });
}

describe("App shortcuts, palette, theme & Esc priority", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.localStorage.clear();
    document.documentElement.classList.remove("dark");
    mockListConnections.mockResolvedValue([savedConn]);
    mockConnect.mockResolvedValue(undefined);
    mockListDatabases.mockResolvedValue(["rsql_test", "information_schema"]);
    mockListTables.mockResolvedValue([
      { name: "users", tableType: "BASE TABLE", estimatedRows: 3 },
      { name: "big_table", tableType: "BASE TABLE", estimatedRows: 1500 },
    ]);
    mockPreviewTable.mockResolvedValue({
      columns: ["id", "name"],
      rows: [["1", "Ana"]],
      affectedRows: 0,
      elapsedMs: 4,
      truncated: false,
    });
    mockDescribeTable.mockResolvedValue({
      database: "rsql_test",
      table: "users",
      columns: [
        {
          name: "id",
          dataType: "int",
          nullable: false,
          key: "PRI",
          defaultValue: null,
          extra: "auto_increment",
        },
      ],
      indexes: [{ name: "PRIMARY", unique: true, columns: ["id"] }],
    });
  });

  it("cancels a running SELECT SLEEP(30) with Esc and preserves editor SQL", async () => {
    const user = userEvent.setup();
    let rejectQuery: ((err: unknown) => void) | null = null;
    mockExecuteQuery.mockImplementation(
      () =>
        new Promise((_resolve, reject) => {
          rejectQuery = reject;
        })
    );
    mockCancelQuery.mockImplementation(async () => {
      rejectQuery?.({ code: null, message: "query cancelled" });
    });

    render(<App />);
    await connectSaved(user);

    const editor = screen.getByLabelText("SQL editor");
    fireEvent.change(editor, { target: { value: "SELECT SLEEP(30);" } });
    await user.click(screen.getByRole("button", { name: /^run$/i }));
    expect(mockExecuteQuery).toHaveBeenCalledWith("SELECT SLEEP(30);");

    expect(
      await screen.findByRole("button", { name: /^cancel$/i })
    ).toBeInTheDocument();

    await user.keyboard("{Escape}");

    await waitFor(() => {
      expect(mockCancelQuery).toHaveBeenCalledTimes(1);
    });
    expect(await screen.findByText(/query cancelled ·/i)).toBeInTheDocument();
    expect(editor).toHaveValue("SELECT SLEEP(30);");
  });

  it("gives open ConnectionDialog priority on Esc over cancelling a running query", async () => {
    const user = userEvent.setup();
    mockExecuteQuery.mockImplementation(() => new Promise(() => {}));
    mockCancelQuery.mockResolvedValue(undefined);

    render(<App />);
    await connectSaved(user);

    await user.click(screen.getByRole("button", { name: /^run$/i }));
    expect(
      await screen.findByRole("button", { name: /^cancel$/i })
    ).toBeInTheDocument();

    await user.keyboard("{Control>}n{/Control}");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    expect(mockCancelQuery).not.toHaveBeenCalled();

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(mockCancelQuery).toHaveBeenCalledTimes(1);
    });
  });

  it("opens Command Palette with Ctrl+K, Shortcuts with F1, focuses editor with Ctrl+L, and toggles theme with Ctrl+Shift+L", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Ctrl+K opens Command Palette
    await user.keyboard("{Control>}k{/Control}");
    expect(
      await screen.findByPlaceholderText(/type a command or connection/i)
    ).toBeInTheDocument();

    // Esc closes Command Palette
    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(
        screen.queryByPlaceholderText(/type a command or connection/i)
      ).not.toBeInTheDocument();
    });

    // F1 opens Shortcuts Dialog listing all 7 shortcuts
    await user.keyboard("{F1}");
    expect(
      await screen.findByPlaceholderText(/filter shortcuts/i)
    ).toBeInTheDocument();
    expect(screen.getByText("Ctrl+Enter")).toBeInTheDocument();
    expect(screen.getByText("Ctrl+Shift+L")).toBeInTheDocument();

    // Ctrl+L closes overlay and focuses the SQL editor
    await user.keyboard("{Control>}l{/Control}");
    await waitFor(() => {
      expect(screen.getByLabelText("SQL editor")).toHaveFocus();
    });

    // Ctrl+Shift+L toggles dark theme and persists to localStorage
    expect(document.documentElement).not.toHaveClass("dark");
    await user.keyboard("{Control>}{Shift>}L{/Shift}{/Control}");
    await waitFor(() => {
      expect(document.documentElement).toHaveClass("dark");
    });
    expect(window.localStorage.getItem("rsql.theme")).toBe("dark");
  });

  it("opens Edit connection dialog automatically on MySQL 1045 auth failure and updates password", async () => {
    const user = userEvent.setup();
    mockConnect
      .mockRejectedValueOnce({
        code: 1045,
        message: "Access denied for user 'rsql'@'localhost'",
      })
      .mockResolvedValueOnce(undefined);
    mockUpdateConnection.mockResolvedValue(undefined);

    render(<App />);

    const trigger = await screen.findByRole("button", {
      name: /select connection/i,
    });
    trigger.focus();
    await user.keyboard("{Enter}");
    await user.click(await screen.findByText("Docker MySQL"));

    expect(
      await screen.findByRole("heading", { name: /edit connection/i })
    ).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Error 1045: Access denied for user 'rsql'@'localhost'"
    );

    const passwordInput = screen.getByLabelText(/^password$/i);
    await user.type(passwordInput, "new_rotated_pass");
    await user.click(screen.getByRole("button", { name: /save & connect/i }));

    await waitFor(() => {
      expect(mockUpdateConnection).toHaveBeenCalledWith({
        id: "conn-1",
        engine: "mysql",
        name: "Docker MySQL",
        host: "localhost",
        port: 3307,
        user: "rsql",
        password: "new_rotated_pass",
        database: "rsql_test",
        useSsl: false,
      });
    });
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /^run$/i })).toBeEnabled();
    });
  });

  it("opens multiple tables simultaneously from sidebar, opens free query tab with Ctrl+T, closes with Ctrl+W, and toggles sidebar with Ctrl+B", async () => {
    const user = userEvent.setup();
    render(<App />);
    await connectSaved(user);

    // Sidebar loads tables for rsql_test
    const usersBtn = await screen.findByRole("button", { name: /users/i });
    const bigTableBtn = await screen.findByRole("button", {
      name: /big_table/i,
    });

    // Open two tables simultaneously
    await user.click(usersBtn);
    const tabsNav = screen.getByRole("navigation", { name: /open tabs/i });
    const usersTab = await screen.findByRole("button", { name: "users" });
    expect(tabsNav).toContainElement(usersTab);
    expect(usersTab).toHaveAttribute("aria-current", "page");

    await user.click(bigTableBtn);
    const bigTableTab = await screen.findByRole("button", {
      name: "big_table",
    });
    expect(tabsNav).toContainElement(bigTableTab);
    expect(bigTableTab).toHaveAttribute("aria-current", "page");
    // Both table tabs remain open simultaneously
    expect(screen.getByRole("button", { name: "users" })).toBeInTheDocument();

    // Ctrl+T opens a free Query tab
    await user.keyboard("{Control>}t{/Control}");
    expect(await screen.findByRole("button", { name: "Query 2" })).toHaveAttribute(
      "aria-current",
      "page"
    );

    // Ctrl+W closes the active Query 2 tab
    await user.keyboard("{Control>}w{/Control}");
    await waitFor(() => {
      expect(
        screen.queryByRole("button", { name: "Query 2" })
      ).not.toBeInTheDocument();
    });

    // Ctrl+B hides the sidebar
    await user.keyboard("{Control>}b{/Control}");
    await waitFor(() => {
      expect(
        screen.queryByLabelText("Database explorer")
      ).not.toBeInTheDocument();
    });
  });

  it("shows Welcome to rSQL when the last tab is closed and reuses Query 1 on Ctrl+T", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole("button", { name: "Query 1" })).toBeInTheDocument();

    // Close the only open tab
    await user.keyboard("{Control>}w{/Control}");
    expect(await screen.findByText("MODERN SQL IDE")).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Query 1" })
    ).not.toBeInTheDocument();

    // Opening a new query tab reuses the lowest available index (Query 1)
    await user.keyboard("{Control>}t{/Control}");
    expect(
      await screen.findByRole("button", { name: "Query 1" })
    ).toHaveAttribute("aria-current", "page");

    // Opening another creates Query 2
    await user.keyboard("{Control>}t{/Control}");
    expect(
      await screen.findByRole("button", { name: "Query 2" })
    ).toHaveAttribute("aria-current", "page");
  });

  it("clears all local data via Command Palette confirmation and resets workspace", async () => {
    const user = userEvent.setup();
    mockClearAllData.mockResolvedValue(undefined);
    window.localStorage.setItem("rsql.theme", "dark");

    render(<App />);
    await connectSaved(user);

    // Connected without SSL shows Unencrypted status indicator
    expect(screen.getByText("Unencrypted")).toBeInTheDocument();

    // Open Command Palette and trigger Clear all local data...
    await user.keyboard("{Control>}k{/Control}");
    await user.click(await screen.findByText(/clear all local data/i));

    const confirmDialog = await screen.findByRole("alertdialog");
    expect(confirmDialog).toHaveTextContent(/clear all local data\?/i);

    await user.click(screen.getByRole("button", { name: /clear all data/i }));

    await waitFor(() => {
      expect(mockClearAllData).toHaveBeenCalledTimes(1);
    });
    expect(await screen.findByText("MODERN SQL IDE")).toBeInTheDocument();
    expect(window.localStorage.getItem("rsql.theme")).toBeNull();
  });
});
