import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import type { WorkspaceTab } from "@/types/db";
import { TabBar } from "./TabBar";

const sampleTabs: WorkspaceTab[] = [
  {
    id: "query-1",
    kind: "query",
    title: "Query 1",
    sql: "SELECT 1;",
    queryState: { status: "idle" },
  },
  {
    id: "table:rsql_test.users",
    kind: "table",
    database: "rsql_test",
    table: "users",
    view: "data",
    dataState: { status: "idle" },
    detailsState: { status: "loading" },
  },
];

describe("TabBar", () => {
  it("switches tabs, closes a tab, and opens a new query tab", async () => {
    const user = userEvent.setup();
    const onSelectTab = vi.fn();
    const onCloseTab = vi.fn();
    const onNewQueryTab = vi.fn();

    const { container } = render(
      <TabBar
        tabs={sampleTabs}
        activeTabId="query-1"
        onSelectTab={onSelectTab}
        onCloseTab={onCloseTab}
        onNewQueryTab={onNewQueryTab}
      />
    );

    await user.click(screen.getByRole("button", { name: "users" }));
    expect(onSelectTab).toHaveBeenCalledWith("table:rsql_test.users");

    await user.click(screen.getByRole("button", { name: "Close users" }));
    expect(onCloseTab).toHaveBeenCalledWith("table:rsql_test.users");

    await user.click(screen.getByRole("button", { name: /new query tab/i }));
    expect(onNewQueryTab).toHaveBeenCalledTimes(1);
    expect(await axe(container)).toHaveNoViolations();
  });
});
