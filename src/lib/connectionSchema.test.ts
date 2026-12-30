import { describe, expect, it } from "vitest";
import {
  connectionFormSchema,
  toSaveConnectionInput,
} from "./connectionSchema";

describe("connectionFormSchema", () => {
  it("parses valid form input and normalizes blank database to null", () => {
    const parsed = connectionFormSchema.parse({
      name: "  Local Docker ",
      host: " localhost ",
      port: "3307",
      user: " rsql ",
      password: "secret",
      database: "   ",
      useSsl: false,
    });

    expect(toSaveConnectionInput(parsed)).toEqual({
      engine: "mysql",
      name: "Local Docker",
      host: "localhost",
      port: 3307,
      user: "rsql",
      password: "secret",
      database: null,
      useSsl: false,
    });
  });

  it("supports postgres engine and preserves non-empty database name", () => {
    const parsed = connectionFormSchema.parse({
      engine: "postgres",
      name: "Local PG",
      host: "localhost",
      port: 5433,
      user: "rsql",
      password: "",
      database: "rsql_test",
      useSsl: true,
    });

    expect(toSaveConnectionInput(parsed).engine).toBe("postgres");
    expect(toSaveConnectionInput(parsed).database).toBe("rsql_test");
    expect(toSaveConnectionInput(parsed).useSsl).toBe(true);
  });

  it("supports mariadb engine", () => {
    const parsed = connectionFormSchema.parse({
      engine: "mariadb",
      name: "Local MariaDB",
      host: "localhost",
      port: 3306,
      user: "root",
      password: "secret",
      database: "app",
      useSsl: false,
    });

    expect(toSaveConnectionInput(parsed).engine).toBe("mariadb");
    expect(toSaveConnectionInput(parsed).port).toBe(3306);
  });

  it("supports mssql engine", () => {
    const parsed = connectionFormSchema.parse({
      engine: "mssql",
      name: "Local SQL Server",
      host: "localhost",
      port: 1434,
      user: "sa",
      password: "secret",
      database: "rsql_test",
      useSsl: false,
    });

    expect(toSaveConnectionInput(parsed).engine).toBe("mssql");
    expect(toSaveConnectionInput(parsed).port).toBe(1434);
  });

  it("rejects out-of-range ports and empty required fields", () => {
    const invalid = connectionFormSchema.safeParse({
      name: "",
      host: "  ",
      port: 0,
      user: "",
      password: "",
      database: "",
      useSsl: false,
    });

    expect(invalid.success).toBe(false);
    if (!invalid.success) {
      const fields = invalid.error.issues.map((issue) => issue.path[0]);
      expect(fields).toContain("name");
      expect(fields).toContain("host");
      expect(fields).toContain("port");
      expect(fields).toContain("user");
    }
  });
});
