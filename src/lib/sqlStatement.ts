/**
 * Extracts the single SQL statement under `cursorOffset` from a multi-statement document.
 *
 * Semicolons inside single-quoted strings, double-quoted strings, backtick identifiers,
 * line comments (`--`, `#`), and block comments (`/* ... *\/`) do not split statements.
 * If the cursor sits on trailing whitespace right after `;`, the immediately preceding
 * statement is returned.
 */
export function extractStatementAtCursor(
  doc: string,
  cursorOffset: number
): string {
  const clamped = Math.max(0, Math.min(cursorOffset, doc.length));
  const statements: Array<{ start: number; end: number }> = [];

  let i = 0;
  let stmtStart = 0;

  while (i < doc.length) {
    const ch = doc[i];

    // Single-line hash comment: # ...
    if (ch === "#") {
      i = skipUntilNewline(doc, i + 1);
      continue;
    }

    // Single-line dash comment: -- ... (MySQL requires whitespace or EOF after --)
    if (
      ch === "-" &&
      doc[i + 1] === "-" &&
      (i + 2 >= doc.length || /\s/.test(doc[i + 2] ?? ""))
    ) {
      i = skipUntilNewline(doc, i + 2);
      continue;
    }

    // Block comment: /* ... */
    if (ch === "/" && doc[i + 1] === "*") {
      const closeIdx = doc.indexOf("*/", i + 2);
      i = closeIdx === -1 ? doc.length : closeIdx + 2;
      continue;
    }

    // Quoted string or identifier
    if (ch === "'" || ch === '"' || ch === "`") {
      i = skipQuoted(doc, i, ch);
      continue;
    }

    if (ch === ";") {
      statements.push({ start: stmtStart, end: i + 1 });
      stmtStart = i + 1;
      i += 1;
      continue;
    }

    i += 1;
  }

  if (stmtStart < doc.length) {
    statements.push({ start: stmtStart, end: doc.length });
  }

  if (statements.length === 0) {
    return doc.trim();
  }

  // Find the segment containing the cursor.
  for (let idx = 0; idx < statements.length; idx += 1) {
    const seg = statements[idx];
    if (!seg) continue;
    if (clamped >= seg.start && clamped <= seg.end) {
      const text = doc.slice(seg.start, seg.end).trim();
      if (text.length > 0) {
        return text;
      }
      // Cursor is on whitespace after a semicolon; fall back to the preceding non-empty statement.
      for (let prev = idx - 1; prev >= 0; prev -= 1) {
        const prevSeg = statements[prev];
        if (!prevSeg) continue;
        const prevText = doc.slice(prevSeg.start, prevSeg.end).trim();
        if (prevText.length > 0) {
          return prevText;
        }
      }
      // Or the next non-empty statement if cursor is on leading whitespace.
      for (let next = idx + 1; next < statements.length; next += 1) {
        const nextSeg = statements[next];
        if (!nextSeg) continue;
        const nextText = doc.slice(nextSeg.start, nextSeg.end).trim();
        if (nextText.length > 0) {
          return nextText;
        }
      }
      return "";
    }
  }

  return doc.trim();
}

function skipUntilNewline(doc: string, start: number): number {
  const nl = doc.indexOf("\n", start);
  return nl === -1 ? doc.length : nl + 1;
}

function skipQuoted(doc: string, start: number, quote: string): number {
  let i = start + 1;
  while (i < doc.length) {
    const ch = doc[i];
    if (ch === "\\" && quote !== "`") {
      i += 2;
      continue;
    }
    if (ch === quote) {
      if (doc[i + 1] === quote) {
        i += 2;
        continue;
      }
      return i + 1;
    }
    i += 1;
  }
  return doc.length;
}
