import { createLowlight, common } from "lowlight";
import powershell from "highlight.js/lib/languages/powershell";
import dockerfile from "highlight.js/lib/languages/dockerfile";
import { Fragment, memo, type ReactNode } from "react";

const lowlight = createLowlight({ ...common, powershell, dockerfile });
const ALIASES: Record<string, string> = { html: "xml", toml: "ini", shell: "bash" };

interface Node { type: string; value?: string; properties?: { className?: string[] }; children?: Node[] }

const render = (nodes: Node[]): ReactNode =>
  nodes.map((n, i) =>
    n.type === "text" ? <Fragment key={i}>{n.value}</Fragment> : (
      <span key={i} className={n.properties?.className?.join(" ")}>{render(n.children ?? [])}</span>
    ));

/** Highlighted code as React elements. Clip content is never turned into HTML. */
export const Highlighted = memo(function Highlighted({ code, language }: { code: string; language: string | null }) {
  const name = language ? (ALIASES[language] ?? language) : null;
  // Highlighting very long clips would block the UI for no visible benefit.
  if (!name || !lowlight.registered(name) || code.length > 60_000) return <>{code}</>;
  return <>{render(lowlight.highlight(name, code).children as Node[])}</>;
});

/** Turns the engine's \u0001…\u0002 markers into <mark> elements. */
export function Marked({ text }: { text: string }) {
  return (
    <>
      {text.split("\u0001").map((part, i) => {
        if (i === 0) return <Fragment key={i}>{part}</Fragment>;
        const [hit, rest = ""] = part.split("\u0002");
        return (
          <Fragment key={i}>
            <mark className="rounded-[3px] bg-coral-fill/45 px-px text-ink">{hit}</mark>
            {rest}
          </Fragment>
        );
      })}
    </>
  );
}
