import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// Page changes are animated and CI machines are busy.
configure({ asyncUtilTimeout: 6000 });

// jsdom has no layout or media queries; these are the minimum the components rely on.
window.matchMedia ??= ((query: string) => ({
  matches: false, media: query, onchange: null, addEventListener: () => {}, removeEventListener: () => {}, addListener: () => {}, removeListener: () => {}, dispatchEvent: () => false,
})) as typeof window.matchMedia;
globalThis.ResizeObserver ??= class { observe() {} unobserve() {} disconnect() {} } as unknown as typeof ResizeObserver;
Element.prototype.scrollIntoView ??= () => {};
Element.prototype.scrollTo ??= (() => {}) as typeof Element.prototype.scrollTo;
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => {};
URL.createObjectURL ??= () => "blob:test";
URL.revokeObjectURL ??= () => {};
// Give the virtual list a viewport to fill.
for (const [prop, value] of [["clientHeight", 600], ["clientWidth", 900], ["offsetHeight", 90], ["offsetWidth", 900]] as const)
  Object.defineProperty(HTMLElement.prototype, prop, { configurable: true, get: () => value });

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
