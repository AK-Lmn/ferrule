import { skillState } from "../lib/library";
import { convertOption, toggleState, type ConvertOption, type ToggleState } from "../lib/toggle";
import type { DuplicateGroup, HarnessInfo, LinkMode, Skill } from "../lib/types";

interface Props {
  skill: Skill;
  allSkills: readonly Skill[];
  harnesses: HarnessInfo[];
  duplicate: DuplicateGroup | undefined;
  /** `skillId|harnessId` of the toggle currently working, if any. */
  busyKey: string | undefined;
  onToggle: (skill: Skill, harness: HarnessInfo, turnOn: boolean) => void;
  onConvert: (skill: Skill, harness: HarnessInfo, to: LinkMode) => void;
}

const convertTitle = (option: ConvertOption, harness: HarnessInfo): string =>
  option.to === "copy"
    ? `Replace the link in ${harness.displayName} with a real copy. Edits to the shared skill will no longer reach it until you refresh the copy.`
    : `Replace the copy in ${harness.displayName} with a ${option.to}, so it always matches the shared skill.`;

const chipTitle = (state: ToggleState, harness: HarnessInfo): string => {
  switch (state) {
    case "on":
      return `On in ${harness.displayName}. Click to turn off.`;
    case "off":
      return `Off in ${harness.displayName}. Click to turn on (${harness.linkMode}).`;
    case "home":
      return `This is the only copy and it lives in ${harness.displayName}. Move it to the shared folder to switch it off.`;
    case "unavailable":
      return `${harness.displayName} has no global skills folder.`;
  }
};

const chipClass = (state: ToggleState) =>
  [
    "border px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.08em] focus-visible:outline-1 focus-visible:outline-text disabled:cursor-not-allowed",
    state === "on" ? "border-text bg-text text-ink" : "",
    state === "off" ? "border-line text-dim hover:border-text hover:text-text" : "",
    state === "home" ? "border-line text-text" : "",
  ].join(" ");

export function SkillRow({ skill, allSkills, harnesses, duplicate, busyKey, onToggle, onConvert }: Props) {
  const invisible = skillState(skill) === "invisible";
  const legacy = skill.deployments.filter((d) => d.legacy);
  const name = (id: string) => harnesses.find((h) => h.id === id)?.displayName ?? id;

  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 border-b border-line px-4 py-3 last:border-b-0">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{skill.name}</span>
          {duplicate && (
            <span
              title={`Matches ${duplicate.skillIds.length - 1} other copy by ${duplicate.matchedBy.join(" + ")}`}
              className="border border-signal px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] text-signal"
            >
              Duplicate
            </span>
          )}
          {invisible && (
            <span
              title="Only found in a folder its harness no longer reads"
              className="border border-line px-1.5 font-mono text-[10px] uppercase tracking-[0.1em] text-dim"
            >
              Invisible
            </span>
          )}
        </div>
        <p className="mt-0.5 line-clamp-2 text-dim">{skill.description || "No description"}</p>
      </div>
      <ul className="flex flex-wrap content-start justify-end gap-1">
        {harnesses.map((h) => {
          const state = toggleState(skill, h, allSkills);
          if (state === "unavailable") return null;
          const busy = busyKey === `${skill.id}|${h.id}`;
          const option = convertOption(skill, h, allSkills);
          return (
            <li key={h.id} className="flex">
              <button
                type="button"
                aria-pressed={state === "on" || state === "home"}
                disabled={state === "home" || busyKey !== undefined}
                title={chipTitle(state, h)}
                onClick={() => onToggle(skill, h, state === "off")}
                className={`${chipClass(state)} ${busy ? "animate-pulse" : ""}`}
              >
                {h.displayName}
              </button>
              {option && (
                <button
                  type="button"
                  disabled={busyKey !== undefined}
                  title={convertTitle(option, h)}
                  aria-label={`${option.label} in ${h.displayName}`}
                  onClick={() => onConvert(skill, h, option.to)}
                  className="-ml-px border border-line px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.08em] text-dim hover:border-text hover:text-text focus-visible:outline-1 focus-visible:outline-text disabled:cursor-not-allowed disabled:opacity-40"
                >
                  {option.label}
                </button>
              )}
            </li>
          );
        })}
        {legacy.map((d) => (
          <li
            key={`legacy:${d.harnessId}:${d.path}`}
            title={`${d.path} — folder ${name(d.harnessId)} no longer reads`}
            className="border border-line px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.08em] text-dim line-through"
          >
            {name(d.harnessId)}
          </li>
        ))}
      </ul>
    </li>
  );
}
