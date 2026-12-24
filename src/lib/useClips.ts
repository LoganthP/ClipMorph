import { useCallback, useEffect, useRef, useState } from "react";
import { message, useApp } from "../store";
import { api, PAGE_SIZE } from "./ipc";
import type { ClipSummary, Page, Query } from "./types";

interface Loaded { key: string; pages: Map<number, ClipSummary[]>; total: number; capped: boolean; mode: Page["mode"] }

/** Loads search results page by page as the list scrolls, so history size doesn't matter. */
export function useClips(query: Query) {
  const revision = useApp((s) => s.revision);
  const key = JSON.stringify(query);
  const [data, setData] = useState<Loaded | null>(null);
  const [error, setError] = useState<string | null>(null);
  const inFlight = useRef(new Set<string>());
  const visible = useRef<[number, number]>([0, 0]);

  const fetchPage = useCallback(async (page: number, fresh: boolean) => {
    const id = `${key}|${revision}|${page}`;
    if (inFlight.current.has(id)) return;
    inFlight.current.add(id);
    try {
      const r = await api.search(JSON.parse(key) as Query, page * PAGE_SIZE);
      setError(null);
      setData((old) => {
        const pages = fresh || old?.key !== key ? new Map<number, ClipSummary[]>() : new Map(old.pages);
        pages.set(page, r.items);
        return { key, pages, total: r.total, capped: r.capped, mode: r.mode };
      });
    } catch (e) {
      setError(message(e));
    } finally {
      inFlight.current.delete(id);
    }
  }, [key, revision]);

  useEffect(() => {
    // Refetch what is on screen; typing is debounced a little.
    const first = Math.floor(visible.current[0] / PAGE_SIZE);
    const timer = setTimeout(() => {
      void fetchPage(first, true).then(() => {
        const last = Math.floor(visible.current[1] / PAGE_SIZE);
        if (last > first) void fetchPage(last, false);
      });
    }, 70);
    return () => clearTimeout(timer);
  }, [fetchPage]);

  const need = useCallback((from: number, to: number) => {
    visible.current = [from, to];
    if (!data || data.key !== key) return;
    for (let p = Math.floor(from / PAGE_SIZE); p <= Math.floor(to / PAGE_SIZE); p++)
      if (p * PAGE_SIZE < data.total && !data.pages.has(p)) void fetchPage(p, false);
  }, [data, key, fetchPage]);

  const at = (i: number): ClipSummary | undefined => data?.pages.get(Math.floor(i / PAGE_SIZE))?.[i % PAGE_SIZE];
  const loaded = (): ClipSummary[] => (data ? [...data.pages.entries()].sort((a, b) => a[0] - b[0]).flatMap((p) => p[1]) : []);
  return { total: data?.total ?? 0, capped: data?.capped ?? false, mode: data?.mode ?? "all", loading: !data, stale: !!data && data.key !== key, error, at, loaded, need };
}
