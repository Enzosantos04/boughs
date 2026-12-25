import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { findUpdate, installUpdate } from "../api/updates";

/** Changing screens or coming back to the app checks again, but not more often than this. */
const STALE_MS = 60_000;
/** For when the user stays in the same screen. */
const INTERVAL_MS = 10 * 60_000;

/** The version of the update. Without a connection, there is nothing to say. */
export function useUpdate() {
  const { data } = useQuery({
    queryKey: ["update"],
    queryFn: findUpdate,
    staleTime: STALE_MS,
    refetchInterval: INTERVAL_MS,
    refetchOnWindowFocus: true,
  });
  return data ?? null;
}

export function useInstallUpdate() {
  const [percent, setPercent] = useState(0);
  const { mutate, isPending, isSuccess, error } = useMutation({
    mutationFn: () => {
      setPercent(0);
      return installUpdate(setPercent);
    },
  });
  // After it succeeds, the app is about to close.
  return { install: () => mutate(), isInstalling: isPending || isSuccess, percent, error };
}
