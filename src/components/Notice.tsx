import type { ReactNode } from "react";
import { btn } from "../ui";

interface Props {
  title: string;
  children?: ReactNode;
  onDismiss?: () => void;
  /** Extra classes, usually horizontal padding to line up with the page. */
  className?: string;
}

/** Something went wrong. A tinted strip with the problem colour, no box. */
export function Problem({ title, children, onDismiss, className = "" }: Props) {
  return (
    <div role="alert" className={`flex items-start justify-between gap-6 bg-problem-soft py-3 motion-safe:animate-enter ${className}`}>
      <div className="min-w-0">
        <p className="font-medium text-problem">{title}</p>
        {children && <div className="mt-0.5 break-words text-ink">{children}</div>}
      </div>
      {onDismiss && (
        <button type="button" onClick={onDismiss} className={`${btn} h-8`}>
          Dismiss
        </button>
      )}
    </div>
  );
}
