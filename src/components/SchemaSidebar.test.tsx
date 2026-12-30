import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { SchemaSidebar } from "./SchemaSidebar";

const sampleTables = [
  { name: "users", tableType: "BASE TABLE", estimatedRows: 3 },
  { name: "big_table", tableType: "BASE TABLE", estimatedRows: 1500 },
];

describe("SchemaSidebar", () => {
  it("lists tables, filters by search input, and opens selected table", async () => {
    const user = userEvent.setup();
    const onOpenTable = vi.fn();

    const { container } = render(
      <SchemaSidebar
        isConnected={true}
        isBusy={false}
        databases={["rsql_test", "information_schema", "mysql"]}
        selectedDatabase="rsql_test"
        tables={sampleTables}
        openTableKeys={new Set(["rsql_test.users"])}
        activeTableKey="rsql_test.users"
        isLoading={false}
        error={null}
        onSelectDatabase={vi.fn()}
        onRefresh={vi.fn()}
        onOpenTable={onOpenTable}
      />
    );

    expect(screen.getByText("users")).toBeInTheDocument();
    expect(screen.getByText("big_table")).toBeInTheDocument();
    expect(screen.getByText("~1.5k")).toBeInTheDocument();

    await user.type(screen.getByLabelText(/filter tables/i), "big");
    expect(screen.queryByText("users")).not.toBeInTheDocument();
    expect(screen.getByText("big_table")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /big_table/i }));
    expect(onOpenTable).toHaveBeenCalledWith("rsql_test", "big_table");
    expect(await axe(container)).toHaveNoViolations();
  });
});
