import { useIsMutating, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { checkPrograms, getAppVersion, installClaude, isSignedIn, signIn } from "../api/programs";

/** Checks again when the user comes back, because they may have installed what was missing. */
export function usePrograms() {
  return useQuery({
    queryKey: ["programs"],
    queryFn: checkPrograms,
    refetchOnWindowFocus: "always",
  });
}

const installKey = ["install-claude"] as const;

/** Installs Claude Code, or updates it if it is too old. */
export function useInstallClaude() {
  const queryClient = useQueryClient();
  const { mutate, error } = useMutation({
    mutationKey: installKey,
    mutationFn: installClaude,
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: ["programs"] }),
        queryClient.invalidateQueries({ queryKey: ["signed-in"] }),
      ]),
  });
  return {
    install: (onSuccess?: () => void) => mutate(undefined, { onSuccess }),
    // It goes on when the user changes the screen, and the next one must know.
    isInstalling: useIsMutating({ mutationKey: installKey }) > 0,
    error,
  };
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
