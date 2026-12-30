import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useTheme } from "./useTheme";

function mockMatchMedia(prefersDark: boolean) {
  Object.defineProperty(window, "matchMedia", {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: prefersDark,
      media: query,
      onchange: null,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
}

describe("useTheme", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.classList.remove("dark");
    mockMatchMedia(false);
  });

  it("follows system dark preference on first launch", () => {
    mockMatchMedia(true);
    const { result } = renderHook(() => useTheme());

    expect(result.current.preference).toBe("system");
    expect(result.current.resolvedTheme).toBe("dark");
    expect(document.documentElement).toHaveClass("dark");
  });

  it("toggles theme, persists user choice, and restores it on next mount", () => {
    mockMatchMedia(false);
    const { result, unmount } = renderHook(() => useTheme());

    expect(result.current.resolvedTheme).toBe("light");

    act(() => {
      result.current.toggleTheme();
    });

    expect(result.current.preference).toBe("dark");
    expect(result.current.resolvedTheme).toBe("dark");
    expect(window.localStorage.getItem("rsql.theme")).toBe("dark");
    expect(document.documentElement).toHaveClass("dark");

    unmount();

    const remounted = renderHook(() => useTheme());
    expect(remounted.result.current.preference).toBe("dark");
    expect(remounted.result.current.resolvedTheme).toBe("dark");
  });

  it("resets back to system theme when requested", () => {
    window.localStorage.setItem("rsql.theme", "dark");
    mockMatchMedia(false);

    const { result } = renderHook(() => useTheme());
    expect(result.current.resolvedTheme).toBe("dark");

    act(() => {
      result.current.resetToSystemTheme();
    });

    expect(result.current.preference).toBe("system");
    expect(result.current.resolvedTheme).toBe("light");
    expect(window.localStorage.getItem("rsql.theme")).toBeNull();
    expect(document.documentElement).not.toHaveClass("dark");
  });
});
