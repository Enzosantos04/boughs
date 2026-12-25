import { useEffect, useRef } from "react";
import { getTerminal } from "../components/Terminal/terminals";

/** Espera o arraste da janela parar: cada redimensionamento faz o Claude redesenhar a tela. */
const RESIZE_DELAY_MS = 100;

/** Mostra o terminal da sessão no elemento do `ref` e acompanha o tamanho dele. */
export function useTerminal(sessionId: string) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const container = ref.current;
    const terminal = getTerminal(sessionId);
    if (!container || !terminal) return;

    const { xterm, fit, host } = terminal;
    container.append(host);
    if (!xterm.element) xterm.open(host);
    fit.fit();
    xterm.focus();

    let timer: number | undefined;
    const observer = new ResizeObserver(() => {
      clearTimeout(timer);
      timer = window.setTimeout(() => fit.fit(), RESIZE_DELAY_MS);
    });
    observer.observe(container);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
      host.remove();
    };
  }, [sessionId]);

  return ref;
}
