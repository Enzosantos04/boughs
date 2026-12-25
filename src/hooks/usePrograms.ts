import { useMutation, useQuery } from "@tanstack/react-query";
import { checkPrograms, getAppVersion, isSignedIn, signIn } from "../api/programs";

/** Checks again when the user comes back, because they may have installed what was missing. */
export function usePrograms() {
  return useQuery({
    queryKey: ["programs"],
    queryFn: checkPrograms,
    refetchOnWindowFocus: "always",
  });
}

/** While the user signs in, nothing tells when they finish. */
const SIGN_IN_INTERVAL_MS = 3000;

/** Whether Claude Code has an account to use, and how to get one. */
export function useClaudeAccount() {
  const start = useMutation({ mutationFn: signIn });
  const { data: signedIn, error } = useQuery({
    queryKey: ["signed-in"],
    queryFn: isSignedIn,
    staleTime: 0,
    refetchOnWindowFocus: "always",
    refetchInterval: ({ state }) =>
      start.isSuccess && state.data === false ? SIGN_IN_INTERVAL_MS : false,
  });
  return {
    signedIn,
    error: start.error ?? error,
    isWaiting: start.isSuccess && signedIn === false,
    signIn: () => start.mutate(),
  };
}

export function useAppVersion() {
  return useQuery({ queryKey: ["version"], queryFn: getAppVersion });
}
