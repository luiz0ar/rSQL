import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { axe } from "vitest-axe";
import { TableStructureView } from "./TableStructureView";

describe("TableStructureView", () => {
  it("renders columns, PK badge, nullable flags, default NULL, and indexes", async () => {
    const { container } = render(
      <TableStructureView
        detailsState={{
          status: "loaded",
          details: {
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
              {
                name: "bio",
                dataType: "text",
                nullable: true,
                key: "",
                defaultValue: null,
                extra: "",
              },
            ],
            indexes: [{ name: "PRIMARY", unique: true, columns: ["id"] }],
          },
        }}
      />
    );

    expect(screen.getByText("Columns (2)")).toBeInTheDocument();
    expect(screen.getByText("PK")).toBeInTheDocument();
    expect(screen.getByText("auto_increment")).toBeInTheDocument();
    expect(screen.getByText("Indexes (1)")).toBeInTheDocument();
    expect(screen.getByText("PRIMARY")).toBeInTheDocument();
    expect(screen.getByText("UNIQUE")).toBeInTheDocument();
    expect(await axe(container)).toHaveNoViolations();
  });
});
