import { useEffect, useState } from "react";

const INTERVAL_MS = 5_000;

/** Current time in milliseconds, updated every few seconds. */
export function useNow() {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), INTERVAL_MS);
    return () => clearInterval(timer);
  }, []);
  return now;
}
