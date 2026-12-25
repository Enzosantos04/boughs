import { useMutation } from "@tanstack/react-query";
import { stopSession } from "../api/sessions";

/** The list refreshes when Rust reports that the process has exited. */
export function useStopSession() {
  return useMutation({ mutationFn: stopSession });
}
