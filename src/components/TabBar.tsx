import { Code2, Plus, Table2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { WorkspaceTab } from "@/types/db";

type TabBarProps = {
  tabs: WorkspaceTab[];
  activeTabId: string | null;
  onSelectTab: (id: string) => void;
  onCloseTab: (id: string) => void;
  onNewQueryTab: () => void;
};

export function TabBar({
  tabs,
  activeTabId,
  onSelectTab,
  onCloseTab,
  onNewQueryTab,
}: TabBarProps) {
  return (
    <nav
      aria-label="Open tabs"
      className="flex h-9 shrink-0 items-center border-b border-border bg-muted/30 px-1.5"
    >
      <ul
        aria-label="Workspace tabs"
        className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto"
      >
        {tabs.map((tab) => {
          const isActive = tab.id === activeTabId;
          const label = tab.kind === "query" ? tab.title : tab.table;
          const tooltip =
            tab.kind === "query" ? tab.title : `${tab.database}.${tab.table}`;

          return (
            <li
              key={tab.id}
              className={`group flex h-7 max-w-48 shrink-0 items-center rounded-md border text-xs transition-colors ${
                isActive
                  ? "border-border bg-background text-foreground shadow-2xs"
                  : "border-transparent bg-transparent text-muted-foreground hover:bg-muted/70 hover:text-foreground"
              }`}
              onAuxClick={(event) => {
                if (event.button === 1) {
                  event.preventDefault();
                  onCloseTab(tab.id);
                }
              }}
            >
              <button
                type="button"
                aria-current={isActive ? "page" : undefined}
                title={tooltip}
                onClick={() => onSelectTab(tab.id)}
                className="flex h-full min-w-0 flex-1 items-center gap-1.5 pl-2.5 pr-1 hover:cursor-pointer focus-visible:outline-none"
              >
                {tab.kind === "query" ? (
                  <Code2
                    className="size-3.5 shrink-0 text-muted-foreground"
                    aria-hidden="true"
                  />
                ) : (
                  <Table2
                    className="size-3.5 shrink-0 text-muted-foreground"
                    aria-hidden="true"
                  />
                )}
                <span className="truncate font-medium">{label}</span>
              </button>
              <button
                type="button"
                aria-label={`Close ${label}`}
                onClick={(event) => {
                  event.stopPropagation();
                  onCloseTab(tab.id);
                }}
                className="mr-1 flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground opacity-70 hover:cursor-pointer hover:bg-muted hover:text-foreground hover:opacity-100"
              >
                <X className="size-3" aria-hidden="true" />
              </button>
            </li>
          );
        })}
      </ul>

      <Button
        type="button"
        variant="ghost"
        size="icon-sm"
        onClick={onNewQueryTab}
        aria-label="New query tab (Ctrl+T)"
        title="New query tab (Ctrl+T)"
        className="ml-1 size-7 shrink-0 text-muted-foreground hover:text-foreground"
      >
        <Plus className="size-3.5" aria-hidden="true" />
      </Button>
    </nav>
  );
}
