import { useState } from "react";
import { readAppearance, setAppearance, type Appearance } from "../lib/theme";
import { heading, section } from "../ui";

const OPTIONS: Array<{ value: Appearance; label: string }> = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** Light, dark, or whatever Windows uses for apps. Applies at once; there is nothing to save. */
export function AppearancePicker() {
  const [value, setValue] = useState<Appearance>(() => readAppearance(window.localStorage));
  const at = Math.max(0, OPTIONS.findIndex((o) => o.value === value));

  const choose = (next: Appearance) => {
    setAppearance(next);
    setValue(next);
  };

  return (
    <section className={section}>
      <fieldset>
        <legend className={heading}>Appearance</legend>
        <p className="mt-1 text-dim">System follows the Windows setting for apps and changes when it does.</p>
        <div className="relative mt-3 grid w-full max-w-[360px] grid-cols-3 border border-rule bg-raised">
          <span
            aria-hidden
            style={{ transform: `translateX(${at * 100}%)` }}
            className="absolute inset-y-0 left-0 w-1/3 bg-ink transition-transform duration-200 ease-[var(--ease-settle)]"
          />
          {OPTIONS.map((o) => (
            <label
              key={o.value}
              className="relative flex h-9 cursor-pointer items-center justify-center px-3 transition-colors duration-200 has-checked:text-raised has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ink [&:not(:has(:checked))]:hover:bg-ground"
            >
              <input
                type="radio"
                name="appearance"
                value={o.value}
                checked={value === o.value}
                onChange={() => choose(o.value)}
                className="sr-only"
              />
              {o.label}
            </label>
          ))}
        </div>
      </fieldset>
    </section>
  );
}
