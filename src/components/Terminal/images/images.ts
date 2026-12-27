import type { Terminal as Xterm } from "@xterm/xterm";
import { createKittyFilter } from "./kitty";
import { createOverlay } from "./overlay";
import { joinMarks } from "./placeholders";
import { createImageStore } from "./store";

/**
 * Shows the images that Claude Code sends with the Kitty graphics protocol, which
 * xterm does not know. They go away together with the terminal.
 */
export function addImages(xterm: Xterm, send: (data: string) => void) {
  const filter = createKittyFilter();
  const store = createImageStore(send, () => xterm.refresh(0, xterm.rows - 1));
  const overlay = createOverlay(xterm, store);
  joinMarks(xterm);
  xterm.loadAddon({
    activate: () => {},
    dispose: () => {
      overlay.dispose();
      store.dispose();
    },
  });

  return {
    /** Use it instead of the one from xterm. */
    write: (bytes: Uint8Array) => {
      for (const part of filter(bytes)) {
        if (part instanceof Uint8Array) {
          xterm.write(part);
          continue;
        }
        overlay.start();
        // xterm reads the text later. The command has to wait for what came before it.
        xterm.write("", () => store.run(part));
      }
    },
    keepAll: store.keepAll,
  };
}
