import { useEffect, useState } from "react";

/** Keeps the last value for a while after it is gone, to animate its exit. */
export function useLinger<T>(value: T | null, ms: number) {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) setLast(value);

  const isLeaving = value === null && last !== null;
  useEffect(() => {
    if (!isLeaving) return;
    const timer = setTimeout(() => setLast(null), ms);
    return () => clearTimeout(timer);
  }, [isLeaving, ms]);

  return value ?? last;
}
