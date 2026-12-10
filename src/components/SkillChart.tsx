import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { cellKind, cellLabel, gridStep, harnessMark, placements, type CellKind, type GridPos, type MarkTone } from "../lib/chart";
import { duplicateGroupFor, matchParts, skillState } from "../lib/library";
import { convertOption } from "../lib/toggle";
import type { DuplicateGroup, HarnessInfo, LinkMode, Skill } from "../lib/types";
import { btn, btnDanger } from "../ui";
import { Mark, Tile, toneFill } from "./Tile";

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
  /** The search text, so matches can be marked in names and descriptions. */
  query: string;
  onHarnessFilter: (id: string | undefined) => void;
  onToggle: (skill: Skill, harness: HarnessInfo, turnOn: boolean) => void;
  onConvert: (skill: Skill, harness: HarnessInfo, to: LinkMode) => void;
  onRemove: (skill: Skill) => void;
  onResolve: (keep: Skill, drop: Skill[]) => void;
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
      className="group flex min-w-0 flex-col items-center gap-1 px-0.5 pb-2.5 pt-3 text-[12px] leading-tight transition-colors duration-150 hover:bg-raised aria-pressed:bg-raised aria-pressed:outline aria-pressed:outline-1 aria-pressed:-outline-offset-1 aria-pressed:outline-ink"
    >
      <Tile id={harness.id} symbol={mark.symbol} tone={mark.tone} missing={!harness.detected || !!harness.error} />
      <span className="w-full text-balance break-words text-center text-dim group-aria-pressed:font-medium group-aria-pressed:text-ink">{harness.displayName.replace(/\s*\(.*\)$/, "")}</span>
      {headCount(harness)}
    </button>
  );
}

/** The fill of a cell face at rest. */
const faceFill = (kind: CellKind, tone: MarkTone) => {
  switch (kind) {
    case "link":
    case "copy":
    case "home":
      return toneFill[tone];
    case "off":
      return "text-rule-strong";
    case "legacy":
      return "text-dim";
    case "unavailable":
      return "";
  }
};

/** A cell face plus how it answers the pointer. */
const cellClass = (kind: CellKind, tone: MarkTone) => {
  switch (kind) {
    case "link":
    case "copy":
      return `${faceFill(kind, tone)} hover:opacity-85`;
    case "home":
      return `${faceFill(kind, tone)} aria-disabled:cursor-default`;
    case "off":
      return `${faceFill(kind, tone)} hover:border hover:border-ink hover:text-ink`;
    case "legacy":
      return `${faceFill(kind, tone)} hover:border hover:border-ink hover:text-ink`;
    case "unavailable":
      return "";
  }
};

const faceSize = {
  cell: { logo: "size-5", corner: "right-1 top-1 size-2", bar: "inset-x-2 bottom-1 h-0.5", strike: "w-7" },
  key: { logo: "size-3", corner: "right-0.5 top-0.5 size-1.5", bar: "inset-x-1 bottom-0.5 h-0.5", strike: "w-4" },
};

/** What sits inside a cell: the harness logo and the mark for its kind. `pop` replays a small settle when the kind changes. */
function Face({ kind, id, symbol, size, pop }: { kind: CellKind; id: string; symbol: string; size: keyof typeof faceSize; pop?: boolean }) {
  const s = faceSize[size];
  return (
    <>
      <span key={kind} className={`flex ${pop ? "motion-safe:animate-pop" : ""}`}>
        <Mark id={id} symbol={symbol} className={s.logo} />
      </span>
      {kind === "legacy" && <span aria-hidden className={`absolute left-1/2 top-1/2 h-px -translate-x-1/2 -translate-y-1/2 -rotate-45 bg-current ${s.strike}`} />}
      {kind === "copy" && <span aria-hidden className={`absolute bg-raised ${s.corner}`} />}
      {kind === "home" && <span aria-hidden className={`absolute bg-current ${s.bar}`} />}
    </>
  );
}

function Cell(props: {
  skill: Skill;
  harness: HarnessInfo;
  allSkills: readonly Skill[];
  busyKey: string | undefined;
  /** The skill changed this session, so a switched cell plays its settle. */
  changed: boolean;
  onToggle: Props["onToggle"];
  nav: NavProps;
}) {
  const { skill, harness, allSkills, busyKey, changed, onToggle, nav } = props;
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
        className={`relative flex size-10 scroll-mt-[120px] items-center justify-center text-[14px] transition-[background-color,border-color,color,opacity,scale] duration-150 ease-out active:scale-95 aria-disabled:cursor-not-allowed aria-disabled:active:scale-100 ${cellClass(kind, mark.tone)} ${
          busy ? "motion-safe:animate-pulse" : ""
        } ${busyKey !== undefined && !busy && kind !== "home" ? "opacity-60" : ""}`}
      >
        <Face kind={kind} id={harness.id} symbol={mark.symbol} size="cell" pop={changed} />
      </button>
    </span>
  );
}

/** Text with each search match tinted. */
function Hits({ text, query }: { text: string; query: string }) {
  return (
    <>
      {matchParts(text, query).map((p, i) =>
        p.hit ? (
          <mark key={i} className="bg-ink/10 text-inherit">
            {p.text}
          </mark>
        ) : (
          p.text
        ),
      )}
    </>
  );
}

export function Chevron() {
  return (
    <svg
      aria-hidden
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      className="size-4 shrink-0 text-dim opacity-0 transition-[opacity,rotate] duration-200 ease-out group-hover:opacity-100 group-focus-visible:opacity-100 group-aria-expanded:rotate-90 group-aria-expanded:opacity-100"
    >
      <path d="m6 3.5 4.5 4.5L6 12.5" />
    </svg>
  );
}

function Flags({ skill, duplicate, changed }: { skill: Skill; duplicate: DuplicateGroup | undefined; changed: boolean }) {
  return (
    <>
      {changed && (
        <span title="Changed since your last rescan" className="flex shrink-0 items-center gap-1.5 self-center text-[12px] font-medium text-ink motion-safe:animate-fade">
          <span aria-hidden className="size-1.5 bg-ink" />
          Changed
        </span>
      )}
      {duplicate && (
        <span
          title={`Same ${duplicate.matchedBy.join(" and ")} as ${duplicate.skillIds.length - 1} other`}
          className="shrink-0 text-[12px] font-medium text-dim"
        >
          Duplicate
        </span>
      )}
      {skillState(skill) === "invisible" && (
        <span title="Only found in folders its harness no longer reads" className="shrink-0 text-[12px] font-medium text-dim">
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
  onRemove: Props["onRemove"];
  onResolve: Props["onResolve"];
}) {
  const { id, skill, harnesses, allSkills, duplicate, busyKey, onConvert, onRemove, onResolve } = props;
  const places = placements(skill, harnesses, allSkills);
  const others = duplicate ? allSkills.filter((s) => s.id !== skill.id && duplicate.skillIds.includes(s.id)) : [];
  const offered = new Set<string>();
  return (
    <div id={id} className="bg-raised px-8 pb-6 motion-safe:animate-enter">
      <div className="max-w-[880px] space-y-5 pt-1">
        <div>
          <h3 className="font-medium">Where it is</h3>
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
            <h3 className="font-medium">Same {duplicate.matchedBy.join(" and ")} as</h3>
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
            <KeepButton skill={skill} others={others} busyKey={busyKey} onResolve={onResolve} />
          </div>
        )}
        <RemoveButton skill={skill} busyKey={busyKey} onRemove={onRemove} />
      </div>
    </div>
  );
}

/** Keeps this copy of a duplicate and removes the others. Two clicks, like Remove. */
function KeepButton({ skill, others, busyKey, onResolve }: { skill: Skill; others: Skill[]; busyKey: string | undefined; onResolve: Props["onResolve"] }) {
  const [armed, setArmed] = useState(false);
  useEffect(() => setArmed(false), [skill.id]);
  const working = busyKey === `${skill.id}|resolve`;
  const n = others.length;
  return (
    <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
      <button type="button" disabled={busyKey !== undefined} onClick={() => (armed ? onResolve(skill, others) : setArmed(true))} className={armed ? btnDanger : btn}>
        {working ? "Resolving" : armed ? `Remove ${n === 1 ? "the other copy" : `${n} other copies`}` : "Keep this one"}
      </button>
      {armed && !working && (
        <>
          <span className="text-dim">
            {n === 1 ? "The other copy is" : "The others are"} backed up and removed, and this one is linked into every harness that had them.
          </span>
          <button type="button" onClick={() => setArmed(false)} className="text-dim underline underline-offset-2 hover:text-ink">
            Cancel
          </button>
        </>
      )}
    </div>
  );
}

/** Removing takes two clicks: the first arms the button and says what will happen. */
function RemoveButton({ skill, busyKey, onRemove }: { skill: Skill; busyKey: string | undefined; onRemove: Props["onRemove"] }) {
  const [armed, setArmed] = useState(false);
  useEffect(() => setArmed(false), [skill.id]);
  const working = busyKey === `${skill.id}|remove`;
  const where = skill.deployments.length;
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-rule pt-4">
      <button
        type="button"
        disabled={busyKey !== undefined}
        onClick={() => (armed ? onRemove(skill) : setArmed(true))}
        className={armed ? btnDanger : btn}
      >
        {working ? "Removing" : armed ? "Remove for good" : "Remove skill"}
      </button>
      {armed && !working && (
        <>
          <span className="text-dim">
            Deletes the folder and {where === 1 ? "its link" : `all ${where} places it is linked or copied`}. A backup is kept, so you can undo.
          </span>
          <button type="button" onClick={() => setArmed(false)} className="text-dim underline underline-offset-2 hover:text-ink">
            Cancel
          </button>
        </>
      )}
    </div>
  );
}

export function SkillChart(props: Props) {
  const { harnesses, skills, allSkills, duplicates, changed, busyKey, harnessFilter, query, onHarnessFilter, onToggle, onConvert, onRemove, onResolve } = props;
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
        <div className="flex min-w-0 flex-col justify-between gap-4 self-stretch pb-2.5 pr-6 pt-4">
          <ChartKey />
          <span className="font-medium">Skill</span>
        </div>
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
      <ul
        key={`${skills.length}:${skills[0]?.id ?? ""}`}
        ref={listRef}
        onKeyDown={onKeyDown}
        aria-describedby="chart-keys"
        className="motion-safe:animate-fade"
      >
        {skills.map((s, r) => {
          const isOpen = open === s.id;
          const duplicate = duplicateGroupFor(s.id, duplicates);
          const detailId = `detail-${s.id.replace(/[^a-z0-9]/gi, "-")}`;
          return (
            <li key={s.id} className="border-b border-rule">
              <div style={gridStyle} className={`chart-grid items-center px-8 transition-colors duration-150 ${isOpen ? "bg-raised" : "hover:bg-raised/60"}`}>
                <button
                  type="button"
                  aria-expanded={isOpen}
                  aria-controls={isOpen ? detailId : undefined}
                  onClick={() => setOpen(isOpen ? undefined : s.id)}
                  {...nav(r, 0)}
                  className="group flex min-w-0 scroll-mt-[120px] items-center gap-3 py-3 pr-6 text-left"
                >
                  <span className="min-w-0 flex-1">
                    <span className="flex min-w-0 items-baseline gap-3">
                      <span className="truncate font-medium">
                        <Hits text={s.name} query={query} />
                      </span>
                      <Flags skill={s} duplicate={duplicate} changed={changed.has(s.id)} />
                    </span>
                    <span className="mt-0.5 block truncate text-dim">
                      {s.description ? <Hits text={s.description} query={query} /> : "No description"}
                    </span>
                  </span>
                  <Chevron />
                </button>
                {harnesses.map((h, i) => (
                  <Cell key={h.id} skill={s} harness={h} allSkills={allSkills} busyKey={busyKey} changed={changed.has(s.id)} onToggle={onToggle} nav={nav(r, i + 1)} />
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
                  onRemove={onRemove}
                  onResolve={onResolve}
                />
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

const KEY: Array<{ kind: CellKind; label: string }> = [
  { kind: "link", label: "Linked" },
  { kind: "copy", label: "Copy" },
  { kind: "home", label: "Own folder" },
  { kind: "off", label: "Off" },
  { kind: "legacy", label: "Old folder" },
];

/** What each kind of cell means, drawn as small cells so it reads like the chart. */
export function ChartKey() {
  return (
    <ul aria-label="Key" className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[12px] text-dim">
      {KEY.map((k) => (
        <li key={k.kind} className="flex items-center gap-1.5">
          <span aria-hidden className={`relative flex size-6 shrink-0 items-center justify-center ${faceFill(k.kind, "sh")}`}>
            <Face kind={k.kind} id="agents" symbol="Sh" size="key" />
          </span>
          {k.label}
        </li>
      ))}
    </ul>
  );
}