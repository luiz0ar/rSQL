import { describe, expect, it } from "vitest";
import {
  connectionFormSchema,
  DEFAULT_MYSQL_PORT,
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
      name: "Local Docker",
      host: "localhost",
      port: 3307,
      user: "rsql",
      password: "secret",
      database: null,
      useSsl: false,
    });
  });

  it("preserves non-empty database name", () => {
    const parsed = connectionFormSchema.parse({
      name: "Local",
      host: "localhost",
      port: DEFAULT_MYSQL_PORT,
      user: "rsql",
      password: "",
      database: "rsql_test",
      useSsl: true,
    });

    expect(toSaveConnectionInput(parsed).database).toBe("rsql_test");
    expect(toSaveConnectionInput(parsed).useSsl).toBe(true);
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
