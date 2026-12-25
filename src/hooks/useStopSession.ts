import { useMutation } from "@tanstack/react-query";
import { stopSession } from "../api/sessions";

/** A lista se atualiza quando o Rust avisa que o processo terminou. */
export function useStopSession() {
  return useMutation({ mutationFn: stopSession });
}
