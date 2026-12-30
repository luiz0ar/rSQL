import { useEffect, useImperativeHandle, useRef, type Ref } from "react";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { MSSQL, MariaSQL, MySQL, PostgreSQL, sql } from "@codemirror/lang-sql";
import { Compartment, EditorState, Prec } from "@codemirror/state";
import {
  EditorView,
  highlightActiveLine,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import type { ResolvedTheme } from "@/hooks/useTheme";
import { extractStatementAtCursor } from "@/lib/sqlStatement";
import type { DatabaseEngine } from "@/types/db";

export type SqlEditorHandle = {
  focus: () => void;
};

type SqlEditorProps = {
  ref?: Ref<SqlEditorHandle>;
  value: string;
  engine?: DatabaseEngine;
  resolvedTheme: ResolvedTheme;
  onChange: (value: string) => void;
  onRun: (sqlToRun: string) => void;
};

const editorTheme = EditorView.theme({
  "&": {
    height: "100%",
    fontSize: "13px",
    backgroundColor: "var(--background)",
    color: "var(--foreground)",
  },
  ".cm-scroller": {
    overflow: "auto",
    fontFamily:
      'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", monospace',
    lineHeight: "1.55",
  },
  ".cm-gutters": {
    backgroundColor: "var(--muted)",
    color: "var(--muted-foreground)",
    borderRight: "1px solid var(--border)",
  },
  ".cm-activeLine": {
    backgroundColor: "color-mix(in oklch, var(--accent) 45%, transparent)",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "color-mix(in oklch, var(--accent) 55%, transparent)",
  },
  ".cm-cursor": {
    borderLeftColor: "var(--foreground)",
  },
  "&.cm-focused": {
    outline: "none",
  },
});

const lightHighlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.keyword, color: "#0550ae", fontWeight: "600" },
    { tag: tags.operatorKeyword, color: "#0550ae", fontWeight: "600" },
    { tag: tags.string, color: "#0a3069" },
    { tag: tags.number, color: "#953800" },
    { tag: tags.comment, color: "#57606a", fontStyle: "italic" },
    { tag: tags.typeName, color: "#6639ba" },
    { tag: tags.bool, color: "#0550ae" },
    { tag: tags.null, color: "#57606a", fontStyle: "italic" },
  ])
);

const darkHighlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.keyword, color: "#79c0ff", fontWeight: "600" },
    { tag: tags.operatorKeyword, color: "#79c0ff", fontWeight: "600" },
    { tag: tags.string, color: "#a5d6ff" },
    { tag: tags.number, color: "#ffa657" },
    { tag: tags.comment, color: "#8b949e", fontStyle: "italic" },
    { tag: tags.typeName, color: "#d2a8ff" },
    { tag: tags.bool, color: "#79c0ff" },
    { tag: tags.null, color: "#8b949e", fontStyle: "italic" },
  ])
);

function dialectForEngine(engine: DatabaseEngine) {
  switch (engine) {
    case "postgres":
      return PostgreSQL;
    case "mssql":
      return MSSQL;
    case "mariadb":
      return MariaSQL;
    case "mysql":
      return MySQL;
  }
}

function getStatementToRun(view: EditorView): string {
  const { from, to, head } = view.state.selection.main;
  if (from !== to) {
    return view.state.sliceDoc(from, to);
  }
  return extractStatementAtCursor(view.state.doc.toString(), head);
}

export function SqlEditor({
  ref,
  value,
  engine = "mysql",
  resolvedTheme,
  onChange,
  onRun,
}: SqlEditorProps) {
  const containerRef = useRef<HTMLElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const highlightCompartmentRef = useRef(new Compartment());
  const dialectCompartmentRef = useRef(new Compartment());
  const initialValueRef = useRef(value);
  const initialEngineRef = useRef(engine);
  const initialThemeRef = useRef(resolvedTheme);
  const onChangeRef = useRef(onChange);
  const onRunRef = useRef(onRun);

  useEffect(() => {
    onChangeRef.current = onChange;
    onRunRef.current = onRun;
  }, [onChange, onRun]);

  useImperativeHandle(ref, () => ({
    focus: () => {
      viewRef.current?.focus();
    },
  }));

  useEffect(() => {
    const parent = containerRef.current;
    if (!parent) return;

    const runKeymap = Prec.highest(
      keymap.of([
        {
          key: "Mod-Enter",
          run: (view) => {
            onRunRef.current(getStatementToRun(view));
            return true;
          },
        },
      ])
    );

    const state = EditorState.create({
      doc: initialValueRef.current,
      extensions: [
        lineNumbers(),
        highlightActiveLine(),
        history(),
        dialectCompartmentRef.current.of(
          sql({
            dialect: dialectForEngine(initialEngineRef.current),
          })
        ),
        runKeymap,
        keymap.of([...defaultKeymap, ...historyKeymap]),
        editorTheme,
        highlightCompartmentRef.current.of(
          initialThemeRef.current === "dark" ? darkHighlight : lightHighlight
        ),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            onChangeRef.current(update.state.doc.toString());
          }
        }),
      ],
    });

    const view = new EditorView({ state, parent });
    viewRef.current = view;

    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, []);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: highlightCompartmentRef.current.reconfigure(
        resolvedTheme === "dark" ? darkHighlight : lightHighlight
      ),
    });
  }, [resolvedTheme]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({
      effects: dialectCompartmentRef.current.reconfigure(
        sql({ dialect: dialectForEngine(engine) })
      ),
    });
  }, [engine]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current !== value) {
      view.dispatch({
        changes: { from: 0, to: current.length, insert: value },
      });
    }
  }, [value]);

  return (
    <section
      ref={containerRef}
      aria-label="SQL editor"
      className="h-full w-full overflow-hidden bg-background"
    />
  );
}
