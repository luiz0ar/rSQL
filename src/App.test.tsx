import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const mockListConnections = vi.fn();
const mockConnect = vi.fn();
const mockExecuteQuery = vi.fn();
const mockCancelQuery = vi.fn();
const mockSaveConnection = vi.fn();
const mockTestConnection = vi.fn();

vi.mock("@/lib/tauri", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/lib/tauri")>();
  return {
    ...actual,
    listConnections: (...args: unknown[]) => mockListConnections(...args),
    connect: (...args: unknown[]) => mockConnect(...args),
    executeQuery: (...args: unknown[]) => mockExecuteQuery(...args),
    cancelQuery: (...args: unknown[]) => mockCancelQuery(...args),
    saveConnection: (...args: unknown[]) => mockSaveConnection(...args),
    testConnection: (...args: unknown[]) => mockTestConnection(...args),
  };
});

// CodeMirror relies on browser layout APIs unavailable in jsdom; use a simple textarea stand-in.
vi.mock("@/components/SqlEditor", () => ({
  SqlEditor: ({
    value,
    onChange,
  }: {
    value: string;
    onChange: (v: string) => void;
    onRun: (sql: string) => void;
  }) => (
    <textarea
      aria-label="SQL editor"
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  ),
}));

const savedConn = {
  id: "conn-1",
  name: "Docker MySQL",
  host: "localhost",
  port: 3307,
  user: "rsql",
  database: "rsql_test",
  useSsl: false,
};

describe("App cancellation & Esc priority", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mockListConnections.mockResolvedValue([savedConn]);
    mockConnect.mockResolvedValue(undefined);
  });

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

    // Open New connection dialog while query is running.
    await user.keyboard("{Control>}n{/Control}");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();

    // First Esc closes the dialog and must NOT cancel the query.
    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    expect(mockCancelQuery).not.toHaveBeenCalled();

    // Second Esc (with dialog closed) cancels the running query.
    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(mockCancelQuery).toHaveBeenCalledTimes(1);
    });
  });
});
