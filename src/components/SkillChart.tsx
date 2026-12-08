import { useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { cellKind, cellLabel, gridStep, harnessMark, placements, type CellKind, type GridPos, type MarkTone } from "../lib/chart";
import { duplicateGroupFor, skillState } from "../lib/library";
import { convertOption } from "../lib/toggle";
import type { DuplicateGroup, HarnessInfo, LinkMode, Skill } from "../lib/types";
import { btn } from "../ui";
import { Tile, toneFill } from "./Tile";

interface Props {
  harnesses: HarnessInfo[];
  /** Skills to show, already filtered and sorted. */
  skills: Skill[];
  allSkills: readonly Skill[];
  duplicates: readonly DuplicateGroup[];
  /** Skills changed since the last rescan the user asked for. */
  changed: ReadonlySet<string>;
  /** `skillId|harnessId` of the change currently running, if any. */
  busyKey: string | undefined;
  harnessFilter: string | undefined;
  onHarnessFilter: (id: string | undefined) => void;
  onToggle: (skill: Skill, harness: HarnessInfo, turnOn: boolean) => void;
  onConvert: (skill: Skill, harness: HarnessInfo, to: LinkMode) => void;
}

interface NavProps {
  "data-r": number;
  "data-c": number;
  tabIndex: number;
  onFocus: () => void;
}

const headCount = (h: HarnessInfo) => {
  if (h.error) return <span className="text-problem">Can&apos;t read</span>;
  if (!h.skillsDir) return <span className="text-dim">No folder</span>;
  if (!h.detected) return <span className="text-dim">Not found</span>;
  return <span className="tabular-nums">{h.skillCount}</span>;
};

function ColumnHead({ harness, pressed, onPress }: { harness: HarnessInfo; pressed: boolean; onPress: () => void }) {
  const mark = harnessMark(harness.id, harness.displayName);
  const title = harness.error ?? harness.note ?? harness.skillsDir ?? "No global skills folder";
  return (
    <button
      type="button"
      onClick={onPress}
      aria-pressed={pressed}
      title={`${pressed ? "Show every harness" : `Show only skills in ${harness.displayName}`}\n${title}`}
      className="group flex min-w-0 flex-col items-center gap-1 px-0.5 pb-2.5 pt-3 text-[11px] leading-tight hover:bg-raised aria-pressed:bg-raised aria-pressed:outline aria-pressed:outline-1 aria-pressed:-outline-offset-1 aria-pressed:outline-ink"
    >
      <Tile symbol={mark.symbol} tone={mark.tone} missing={!harness.detected || !!harness.error} />
      <span className="w-full text-balance break-words text-center text-dim group-aria-pressed:font-semibold group-aria-pressed:text-ink">{harness.displayName.replace(/\s*\(.*\)$/, "")}</span>
      {headCount(harness)}
    </button>
  );
}

const cellClass = (kind: CellKind, tone: MarkTone) => {
  switch (kind) {
    case "link":
    case "copy":
      return `${toneFill[tone]} hover:opacity-85`;
    case "home":
      return `${toneFill[tone]} aria-disabled:cursor-default`;
    case "off":
      return "border border-rule text-dim hover:border-ink hover:text-ink";
    case "legacy":
      return "text-dim line-through hover:border hover:border-ink hover:text-ink";
    case "unavailable":
      return "";
  }
};

function Cell(props: {
  skill: Skill;
  harness: HarnessInfo;
  allSkills: readonly Skill[];
  busyKey: string | undefined;
  onToggle: Props["onToggle"];
  nav: NavProps;
}) {
  const { skill, harness, allSkills, busyKey, onToggle, nav } = props;
  const kind = cellKind(skill, harness, allSkills);
  const mark = harnessMark(harness.id, harness.displayName);
  if (kind === "unavailable") return <span aria-hidden className="py-3" />;
  const label = cellLabel(kind, harness.displayName, harness.linkMode);
  const on = kind === "link" || kind === "copy" || kind === "home";
  const busy = busyKey === `${skill.id}|${harness.id}`;
  return (
    <span className="flex justify-center py-3">
      <button
        type="button"
        aria-label={`${skill.name}: ${label}`}
        title={label}
        aria-pressed={on}
        aria-disabled={kind === "home" || busyKey !== undefined}
        onClick={() => {
          if (kind !== "home" && busyKey === undefined) onToggle(skill, harness, !on);
        }}
        {...nav}
        className={`relative flex size-10 scroll-mt-[120px] items-center justify-center font-display text-[14px] font-semibold aria-disabled:cursor-not-allowed ${cellClass(kind, mark.tone)} ${
          busy ? "motion-safe:animate-pulse" : ""
        } ${busyKey !== undefined && !busy && kind !== "home" ? "opacity-60" : ""}`}
      >
        {mark.symbol}
        {kind === "copy" && <span aria-hidden className="absolute right-[3px] top-[3px] size-[7px] bg-raised" />}
        {kind === "home" && <span aria-hidden className="absolute inset-x-[9px] bottom-[5px] h-[2px] bg-current" />}
      </button>
    </span>
  );
}

function Flags({ skill, duplicate, changed }: { skill: Skill; duplicate: DuplicateGroup | undefined; changed: boolean }) {
  return (
    <>
      {changed && (
        <span title="Changed since your last rescan" className="shrink-0 text-[12px] font-semibold text-ink">
          Changed
        </span>
      )}
      {duplicate && (
        <span
          title={`Same ${duplicate.matchedBy.join(" and ")} as ${duplicate.skillIds.length - 1} other`}
          className="shrink-0 text-[12px] font-semibold text-problem"
        >
          Duplicate
        </span>
      )}
      {skillState(skill) === "invisible" && (
        <span title="Only found in folders its harness no longer reads" className="shrink-0 text-[12px] font-semibold text-dim">
          Invisible
        </span>
      )}
    </>
  );
}

function Detail(props: {
  id: string;
  skill: Skill;
  harnesses: HarnessInfo[];
  allSkills: readonly Skill[];
  duplicate: DuplicateGroup | undefined;
  busyKey: string | undefined;
  onConvert: Props["onConvert"];
}) {
  const { id, skill, harnesses, allSkills, duplicate, busyKey, onConvert } = props;
  const places = placements(skill, harnesses, allSkills);
  const others = duplicate ? allSkills.filter((s) => s.id !== skill.id && duplicate.skillIds.includes(s.id)) : [];
  const offered = new Set<string>();
  return (
    <div id={id} className="bg-raised px-8 pb-6">
      <div className="max-w-[880px] space-y-5 pt-1">
        <div>
          <h3 className="font-semibold">Where it is</h3>
          <ul className="mt-2 border-t border-rule">
            {places.map((p) => {
              const harness = harnesses.find((h) => h.id === p.harnessId);
              const option = harness && !offered.has(p.harnessId) ? convertOption(skill, harness, allSkills) : undefined;
              if (option) offered.add(p.harnessId);
              return (
                <li key={`${p.harnessId}|${p.path}`} className="grid grid-cols-[140px_150px_minmax(0,1fr)_auto] items-center gap-x-4 border-b border-rule py-2">
                  <span className="font-medium">{p.harnessName}</span>
                  <span className={p.how.startsWith("Old") ? "text-problem" : "text-dim"}>{p.how}</span>
                  <span className="truncate font-mono text-[12px]" title={p.path}>
                    {p.path}
                  </span>
                  {option && harness ? (
                    <button
                      type="button"
                      disabled={busyKey !== undefined}
                      onClick={() => onConvert(skill, harness, option.to)}
                      title={
                        option.to === "copy"
                          ? `Replace the link in ${harness.displayName} with a real copy. Edits to the shared skill stop reaching it.`
                          : `Replace the copy in ${harness.displayName} with a ${option.to}, so it always matches the shared skill.`
                      }
                      className={`${btn} h-8`}
                    >
                      {option.label}
                    </button>
                  ) : (
                    <span />
                  )}
                </li>
              );
            })}
          </ul>
        </div>
        {skill.description && <p className="max-w-[72ch] whitespace-pre-line text-dim">{skill.description}</p>}
        <p className="text-dim">
          Folder <span className="ml-2 break-all font-mono text-[12px] text-ink">{skill.id}</span>
        </p>
        {others.length > 0 && duplicate && (
          <div>
            <h3 className="font-semibold">Same {duplicate.matchedBy.join(" and ")} as</h3>
            <ul className="mt-2 border-t border-rule">
              {others.map((o) => (
                <li key={o.id} className="grid grid-cols-[200px_minmax(0,1fr)] gap-x-4 border-b border-rule py-2">
                  <span className="truncate font-medium">{o.name}</span>
                  <span className="truncate font-mono text-[12px]" title={o.id}>
                    {o.id}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
  );
}

export function SkillChart(props: Props) {
  const { harnesses, skills, allSkills, duplicates, changed, busyKey, harnessFilter, onHarnessFilter, onToggle, onConvert } = props;
  const [open, setOpen] = useState<string | undefined>();
  const gridStyle = { "--cols": harnesses.length } as CSSProperties;

  // One tab stop for the whole chart; arrow keys move between names and cells.
  const listRef = useRef<HTMLUListElement>(null);
  const [active, setActive] = useState<GridPos>({ r: 0, c: 0 });
  const current = active.r < skills.length ? active : { r: 0, c: 0 };
  const nav = (r: number, c: number): NavProps => ({
    "data-r": r,
    "data-c": c,
    tabIndex: r === current.r && c === current.c ? 0 : -1,
    onFocus: () => setActive({ r, c }),
  });
  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    const t = e.target as HTMLElement;
    if (t.dataset.r === undefined || t.dataset.c === undefined) return;
    const size = { rows: skills.length, cols: harnesses.length + 1 };
    let pos = gridStep({ r: Number(t.dataset.r), c: Number(t.dataset.c) }, e.key, size, e.ctrlKey);
    if (!pos) return;
    e.preventDefault();
    // Columns without a cell are skipped by stepping on in the same direction.
    const onward = e.key === "Home" ? "ArrowRight" : e.key === "End" ? "ArrowLeft" : e.key;
    while (pos) {
      const el = listRef.current?.querySelector<HTMLElement>(`[data-r="${pos.r}"][data-c="${pos.c}"]`);
      if (el) {
        setActive(pos);
        el.focus();
        el.scrollIntoView({ block: "nearest" });
        return;
      }
      pos = gridStep(pos, onward, size);
    }
  };

  return (
    <div>
      <div
        role="group"
        aria-label="Harnesses. Pick one to show only its skills."
        style={gridStyle}
        className="chart-grid sticky top-0 z-10 items-end border-y border-b-2 border-rule border-b-ink bg-ground px-8"
      >
        <span className="pb-2.5 font-semibold">Skill</span>
        {harnesses.map((h) => (
          <ColumnHead
            key={h.id}
            harness={h}
            pressed={harnessFilter === h.id}
            onPress={() => onHarnessFilter(harnessFilter === h.id ? undefined : h.id)}
          />
        ))}
      </div>
      <p id="chart-keys" className="sr-only">
        Arrow keys move between skills and harnesses. Enter opens a skill or switches a harness.
      </p>
      <ul ref={listRef} onKeyDown={onKeyDown} aria-describedby="chart-keys">
        {skills.map((s, r) => {
          const isOpen = open === s.id;
          const duplicate = duplicateGroupFor(s.id, duplicates);
          const detailId = `detail-${s.id.replace(/[^a-z0-9]/gi, "-")}`;
          return (
            <li key={s.id} className="border-b border-rule">
              <div style={gridStyle} className={`chart-grid items-start px-8 ${isOpen ? "bg-raised" : "hover:bg-raised/60"}`}>
                <button
                  type="button"
                  aria-expanded={isOpen}
                  aria-controls={isOpen ? detailId : undefined}
                  onClick={() => setOpen(isOpen ? undefined : s.id)}
                  {...nav(r, 0)}
                  className="min-w-0 scroll-mt-[120px] py-2.5 pr-6 text-left"
                >
                  <span className="flex min-w-0 items-baseline gap-3">
                    <span className="truncate text-[15px] font-semibold">{s.name}</span>
                    <Flags skill={s} duplicate={duplicate} changed={changed.has(s.id)} />
                  </span>
                  <span className="block truncate text-dim">{s.description || "No description"}</span>
                </button>
                {harnesses.map((h, i) => (
                  <Cell key={h.id} skill={s} harness={h} allSkills={allSkills} busyKey={busyKey} onToggle={onToggle} nav={nav(r, i + 1)} />
                ))}
              </div>
              {isOpen && (
                <Detail
                  id={detailId}
                  skill={s}
                  harnesses={harnesses}
                  allSkills={allSkills}
                  duplicate={duplicate}
                  busyKey={busyKey}
                  onConvert={onConvert}
                />
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** The key under the summary line: what each kind of cell means. */
export function ChartKey() {
  const item = "flex items-center gap-2";
  const swatch = "relative flex size-5 items-center justify-center";
  return (
    <ul aria-label="Key" className="flex flex-wrap items-center gap-x-5 gap-y-1 text-[12px] text-dim">
      <li className={item}>
        <span aria-hidden className={`${swatch} bg-el-sh`} />
        Linked
      </li>
      <li className={item}>
        <span aria-hidden className={`${swatch} bg-el-sh`}>
          <span className="absolute right-[2px] top-[2px] size-[5px] bg-raised" />
        </span>
        Copy
      </li>
      <li className={item}>
        <span aria-hidden className={`${swatch} bg-el-sh text-raised`}>
          <span className="absolute inset-x-[4px] bottom-[3px] h-[2px] bg-current" />
        </span>
        Own folder
      </li>
      <li className={item}>
        <span aria-hidden className={`${swatch} border border-rule`} />
        Off
      </li>
      <li className={item}>
        <span aria-hidden className={`${swatch} font-display text-[11px] font-semibold line-through`}>
          Ag
        </span>
        Old folder
      </li>
    </ul>
  );
}
