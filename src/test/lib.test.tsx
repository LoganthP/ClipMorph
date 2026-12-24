import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { splitUrl } from "../components/Preview";
import { contrast, cssVariables, fromHsl, harmony, readableOn, toHsl } from "../lib/color";
import { bytes, dayLabel, plural, timeAgo } from "../lib/format";
import { Highlighted, Marked } from "../lib/highlight";
import { describeRule } from "../pages/Collections";
import { toAccelerator } from "../pages/Settings";

describe("formatting", () => {
  it("describes sizes, counts and times", () => {
    expect([bytes(12), bytes(2048), bytes(5 * 1024 * 1024)]).toEqual(["12 B", "2.0 KB", "5.0 MB"]);
    expect(plural(1, "clip")).toBe("1 clip");
    const now = new Date(2026, 5, 10, 15, 0).getTime();
    expect(timeAgo(now - 5_000, now)).toBe("just now");
    expect(timeAgo(now - 600_000, now)).toBe("10 min ago");
    expect(dayLabel(now - 24 * 3600_000, now)).toBe("Yesterday");
    expect(dayLabel(new Date(2025, 0, 2).getTime(), now)).toMatch(/2025/);
  });
});

describe("colour maths", () => {
  it("agrees with known values", () => {
    expect(contrast("#000000", "#FFFFFF")).toBeCloseTo(21);
    expect(contrast("#777777", "#FFFFFF")).toBeCloseTo(4.48, 2);
    const [h, s, l] = toHsl("#69B8AE");
    expect(fromHsl(h, s, l)).toBe("#69B8AE");
    expect(readableOn("#24372F")).toBe("#FFFFFF");
    expect(harmony("#E98F72", "triad")).toHaveLength(3);
    expect(cssVariables(["#FFFFFF"])).toContain("--palette-1: #FFFFFF;");
  });
});

describe("untrusted content is only ever text", () => {
  const evil = "<img src=x onerror=alert(1)>";
  it("in highlighted code and search results", () => {
    const code = render(<Highlighted code={`const a = "${evil}";`} language="javascript" />);
    expect(code.container.querySelector("img")).toBeNull();
    expect(code.container.textContent).toContain(evil);
    const marked = render(<Marked text={`x \u0001${evil}\u0002 y`} />);
    expect(marked.container.querySelector("img")).toBeNull();
    expect(marked.container.querySelector("mark")).toHaveTextContent(evil);
  });
  it("shows links as host and path without following them", () => {
    expect(splitUrl("https://www.example.com/a?b=1#c")).toEqual({ host: "example.com", rest: "/a?b=1#c" });
    expect(splitUrl("mailto:a@b.co").host).toBe("a@b.co");
    expect(splitUrl("https://example.com/%E0%A4%A").host).toBeTruthy();
  });
});

it("describes smart collection rules", () => {
  expect(describeRule({ field: "type", op: "isNot", value: "url" })).toBe("Type is not link");
  expect(describeRule({ field: "age", op: "newerThanDays", value: "7" })).toBe("Copied in the last 7 days");
});

it("records only shortcuts with a real modifier", () => {
  const k = { ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };
  expect(toAccelerator({ ...k, ctrlKey: true, shiftKey: true, code: "KeyV" })).toBe("Control+Shift+V");
  expect(toAccelerator({ ...k, shiftKey: true, code: "KeyV" })).toBeNull();
  expect(toAccelerator({ ...k, ctrlKey: true, code: "ControlLeft" })).toBeNull();
});
