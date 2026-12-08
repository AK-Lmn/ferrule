import { useEffect, useRef, useState } from "react";
import { countAt } from "../lib/motion";

const DURATION = 600;

/** A figure that counts from its last value to the new one. Shows the value at once when motion is reduced. */
export function CountUp({ value }: { value: number }) {
  const [shown, setShown] = useState(0);
  const from = useRef(0);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      from.current = value;
      setShown(value);
      return;
    }
    const start = performance.now();
    const origin = from.current;
    let frame = requestAnimationFrame(function step(now) {
      const n = countAt(origin, value, (now - start) / DURATION);
      from.current = n;
      setShown(n);
      if (n !== value) frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [value]);

  return <>{shown}</>;
}
