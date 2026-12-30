import { describe, expect, it } from "vitest";
import { extractStatementAtCursor } from "./sqlStatement";

describe("extractStatementAtCursor", () => {
  it("returns the single statement when no semicolon separates queries", () => {
    expect(extractStatementAtCursor("  SELECT * FROM users  ", 5)).toBe(
      "SELECT * FROM users"
    );
  });

  it("extracts only the statement under the cursor among multiple statements", () => {
    const doc = "SELECT 1;\nSELECT * FROM users;\nSELECT COUNT(*) FROM big_table;";

    expect(extractStatementAtCursor(doc, 3)).toBe("SELECT 1;");
    expect(extractStatementAtCursor(doc, doc.indexOf("users"))).toBe(
      "SELECT * FROM users;"
    );
    expect(extractStatementAtCursor(doc, doc.indexOf("big_table"))).toBe(
      "SELECT COUNT(*) FROM big_table;"
    );
  });

  it("returns the preceding statement when cursor is on trailing whitespace after semicolon", () => {
    const doc = "SELECT * FROM users;   \n  ";
    expect(extractStatementAtCursor(doc, doc.length)).toBe(
      "SELECT * FROM users;"
    );
  });

  it("ignores semicolons inside quotes and comments", () => {
    const doc =
      "SELECT 'a;b', \"c;d\", `e;f` /* ; not a split */ -- ; still same\nFROM users;\nSELECT 2;";
    expect(extractStatementAtCursor(doc, 10)).toBe(
      "SELECT 'a;b', \"c;d\", `e;f` /* ; not a split */ -- ; still same\nFROM users;"
    );
    expect(extractStatementAtCursor(doc, doc.length - 1)).toBe("SELECT 2;");
  });

  it("returns empty string for blank documents", () => {
    expect(extractStatementAtCursor("   \n  ", 2)).toBe("");
  });
});
