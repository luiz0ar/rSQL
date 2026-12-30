import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { axe } from "vitest-axe";
import { TopBar } from "./TopBar";

const activeConn = {
  id: "conn-1",
  engine: "mysql" as const,
  name: "Local Docker",
  host: "localhost",
  port: 3307,
  user: "rsql",
  database: "rsql_test",
  useSsl: false,
};

describe("TopBar", () => {
  it("shows Run button when idle and connected", async () => {
    const user = userEvent.setup();
    const onRun = vi.fn();
    const onOpenCommandPalette = vi.fn();

    const { container } = render(
      <TopBar
        connections={[activeConn]}
        activeConnection={activeConn}
        isSwitchingConnection={false}
        isRunning={false}
        isCancelling={false}
        isTableTabActive={false}
        sidebarOpen={true}
        onToggleSidebar={vi.fn()}
        onSelectConnection={vi.fn()}
        onEditConnection={vi.fn()}
        onOpenNewConnection={vi.fn()}
        onOpenCommandPalette={onOpenCommandPalette}
        onRun={onRun}
        onCancel={vi.fn()}
      />
    );

    const paletteButton = screen.getByRole("button", {
      name: /open command palette/i,
    });
    expect(paletteButton).toHaveTextContent("Ctrl+K");
    await user.click(paletteButton);
    expect(onOpenCommandPalette).toHaveBeenCalledTimes(1);

    const runButton = screen.getByRole("button", { name: /^run$/i });
    expect(runButton).toBeEnabled();
    await user.click(runButton);
    expect(onRun).toHaveBeenCalledTimes(1);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("switches to clickable Cancel button while running and disables connection dropdown", async () => {
    const user = userEvent.setup();
    const onCancel = vi.fn();

    const { container } = render(
      <TopBar
        connections={[activeConn]}
        activeConnection={activeConn}
        isSwitchingConnection={false}
        isRunning={true}
        isCancelling={false}
        isTableTabActive={false}
        sidebarOpen={true}
        onToggleSidebar={vi.fn()}
        onSelectConnection={vi.fn()}
        onEditConnection={vi.fn()}
        onOpenNewConnection={vi.fn()}
        onOpenCommandPalette={vi.fn()}
        onRun={vi.fn()}
        onCancel={onCancel}
      />
    );

    expect(
      screen.getByRole("button", { name: /select connection/i })
    ).toBeDisabled();

    const cancelButton = screen.getByRole("button", { name: /^cancel$/i });
    expect(cancelButton).toBeEnabled();
    await user.click(cancelButton);
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(await axe(container)).toHaveNoViolations();
  });

  it("disables Cancel button while cancellation is in flight", () => {
    render(
      <TopBar
        connections={[activeConn]}
        activeConnection={activeConn}
        isSwitchingConnection={false}
        isRunning={true}
        isCancelling={true}
        isTableTabActive={false}
        sidebarOpen={true}
        onToggleSidebar={vi.fn()}
        onSelectConnection={vi.fn()}
        onEditConnection={vi.fn()}
        onOpenNewConnection={vi.fn()}
        onOpenCommandPalette={vi.fn()}
        onRun={vi.fn()}
        onCancel={vi.fn()}
      />
    );

    expect(
      screen.getByRole("button", { name: /cancelling/i })
    ).toBeDisabled();
  });
});
