import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandShortcut,
} from "@/components/ui/command";

type ShortcutsDialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

const SHORTCUTS = [
  {
    keys: "Ctrl+Enter",
    description: "Run selection or statement under cursor",
  },
  {
    keys: "Esc",
    description: "Cancel running query (open dialogs take priority)",
  },
  {
    keys: "Ctrl+T",
    description: "Open a new free query tab",
  },
  {
    keys: "Ctrl+W",
    description: "Close active tab",
  },
  {
    keys: "Ctrl+B",
    description: "Toggle database explorer sidebar",
  },
  {
    keys: "Ctrl+K",
    description: "Open command palette",
  },
  {
    keys: "Ctrl+N",
    description: "New connection",
  },
  {
    keys: "Ctrl+L",
    description: "Focus SQL editor",
  },
  {
    keys: "Ctrl+Shift+L",
    description: "Toggle light/dark theme",
  },
  {
    keys: "F1",
    description: "Show keyboard shortcuts",
  },
] as const;

export function ShortcutsDialog({ open, onOpenChange }: ShortcutsDialogProps) {
  return (
    <CommandDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Keyboard Shortcuts"
      description="All available keyboard shortcuts in rSQL."
      showCloseButton={true}
    >
      <Command>
        <CommandInput placeholder="Filter shortcuts..." />
        <CommandList>
          <CommandEmpty>No matching shortcuts.</CommandEmpty>
          <CommandGroup heading="Keyboard shortcuts">
            {SHORTCUTS.map((item) => (
              <CommandItem
                key={item.keys}
                value={`${item.keys} ${item.description}`}
                onSelect={() => onOpenChange(false)}
              >
                <span>{item.description}</span>
                <CommandShortcut>{item.keys}</CommandShortcut>
              </CommandItem>
            ))}
          </CommandGroup>
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
