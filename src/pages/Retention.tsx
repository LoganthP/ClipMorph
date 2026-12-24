import { Line, Select } from "../components/ui";
import { useApp } from "../store";

const list = (pairs: [number, string][]) => pairs.map(([v, label]) => ({ value: String(v), label }));
const DAYS = list([[7, "7 days"], [30, "30 days"], [90, "90 days"], [365, "1 year"], [0, "No limit"]]);
const CLIPS = list([[500, "500"], [2000, "2,000"], [10000, "10,000"], [50000, "50,000"], [0, "No limit"]]);
const SIZE = list([[256, "256 MB"], [1024, "1 GB"], [5120, "5 GB"], [0, "No limit"]]);

/** Shared by Privacy and Settings, because people look for it in both. */
export function RetentionLines() {
  const s = useApp((x) => x.settings)!;
  const patch = useApp((x) => x.patchSettings);
  return (
    <>
      <Line title="Delete clips older than" hint="Pinned, favourite and collected clips are always kept."><Select label="Delete clips older than" className="w-36" value={String(s.retentionDays)} options={DAYS} onChange={(v) => void patch({ retentionDays: Number(v) })} /></Line>
      <Line title="Keep at most" hint="The oldest go first."><Select label="Most clips to keep" className="w-36" value={String(s.retentionClips)} options={CLIPS} onChange={(v) => void patch({ retentionClips: Number(v) })} /></Line>
      <Line title="Use at most"><Select label="Most storage to use" className="w-36" value={String(s.retentionMb)} options={SIZE} onChange={(v) => void patch({ retentionMb: Number(v) })} /></Line>
    </>
  );
}
