import { useQuery } from "@tanstack/react-query";
import { checkPrograms, getAppVersion } from "../api/programs";

/** Checks again when the user comes back, because they may have installed what was missing. */
export function usePrograms() {
  return useQuery({
    queryKey: ["programs"],
    queryFn: checkPrograms,
    refetchOnWindowFocus: "always",
  });
}

export function useAppVersion() {
  return useQuery({ queryKey: ["version"], queryFn: getAppVersion });
}
