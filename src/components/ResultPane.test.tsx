import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { ResultPane } from "./ResultPane";

describe("ResultPane", () => {
  it("shows disconnected empty state with new connection action", async () => {
    const user = userEvent.setup();
    const onNew = vi.fn();

    const { container } = render(
      <ResultPane
        isConnected={false}
        queryState={{ status: "idle" }}
        onOpenNewConnection={onNew}
      />
    );

    expect(screen.getByText(/no active connection/i)).toBeInTheDocument();
    expect(
      screen.getByText(/connect to a database to get started/i)
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /new connection/i }));
    expect(onNew).toHaveBeenCalledTimes(1);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("shows executing status with Esc hint while running", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{ status: "running", startedAt: Date.now(), cancelling: false }}
        onOpenNewConnection={vi.fn()}
      />
    );

    const status = screen.getByRole("status");
    expect(status).toHaveTextContent(/executing query/i);
    expect(status).toHaveTextContent(/esc/i);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("shows cancelling status while cancellation is in progress", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{ status: "running", startedAt: Date.now(), cancelling: true }}
        onOpenNewConnection={vi.fn()}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(/cancelling query/i);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("shows calm neutral status when query is cancelled", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{ status: "cancelled", elapsedMs: 420 }}
        onOpenNewConnection={vi.fn()}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(
      "Query cancelled · 420 ms"
    );
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders rows, dimmed NULL distinct from empty text, and truncation banner", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{
          status: "rows",
          result: {
            columns: ["id", "name", "bio"],
            rows: [
              ["1", "Ana", "0xDEADBEEF"],
              ["2", "Bruno", null],
              ["3", "", ""],
            ],
            affectedRows: 0,
            elapsedMs: 12,
            truncated: true,
          },
        }}
        onOpenNewConnection={vi.fn()}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(
      "Showing the first 1000 rows"
    );
    expect(screen.getByRole("columnheader", { name: "id" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "Ana" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "0xDEADBEEF" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "NULL" })).toBeInTheDocument();
    expect(screen.getAllByText("NULL")).toHaveLength(1);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders affected rows summary for non-SELECT statements", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{ status: "affected", affectedRows: 2, elapsedMs: 5 }}
        onOpenNewConnection={vi.fn()}
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent(
      "2 rows affected · 5 ms"
    );
    expect(await axe(container)).toHaveNoViolations();
  });

  it("renders MySQL error code and message in an alert", async () => {
    const { container } = render(
      <ResultPane
        isConnected={true}
        queryState={{
          status: "error",
          error: { code: 1064, message: "You have an error in your SQL syntax" },
        }}
        onOpenNewConnection={vi.fn()}
      />
    );

    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("MySQL Error 1064");
    expect(alert).toHaveTextContent("You have an error in your SQL syntax");
    expect(await axe(container)).toHaveNoViolations();
  });
});
