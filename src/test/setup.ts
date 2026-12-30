import "@testing-library/jest-dom/vitest";
import * as matchers from "vitest-axe/matchers";
import { expect } from "vitest";

expect.extend(matchers);

// jsdom does not implement canvas; axe-core checks getContext for icon ligatures.
Object.defineProperty(HTMLCanvasElement.prototype, "getContext", {
  value: () => null,
});

// jsdom lacks PointerEvent, which @base-ui/react Checkbox dispatches on click.
if (typeof window.PointerEvent === "undefined") {
  window.PointerEvent = MouseEvent as unknown as typeof PointerEvent;
}
