import { ImageError, MAX_PIXELS, readImage, readNumber } from "./decode";
import { join, MAX_PAYLOAD, type KittyCommand } from "./kitty";

/** The cells that an image was given. Zero if the program did not say. */
interface Grid {
  columns: number;
  rows: number;
}

interface StoredImage {
  /** Empty until it is decoded. */
  bitmap: ImageBitmap | null;
  /** By placement ID, the last one at the end. */
  grids: Map<number, Grid>;
  /** Taken off the screen by the program. */
  removed: Grid | null;
}

export type ImageStore = ReturnType<typeof createImageStore>;

/**
 * The images of a terminal. Only knows the ones shown with placeholders, which
 * are the ones Claude Code uses: they move with the text around them.
 */
export function createImageStore(send: (data: string) => void, onChange: () => void) {
  /** By ID, the oldest first. */
  const images = new Map<number, StoredImage>();
  let upload: { first: KittyCommand; parts: Uint8Array[]; size: number } | null = null;
  /** One at a time, to not hold many decoded images that will not be kept. */
  let decoding = Promise.resolve();
  let kept = false;
  let disposed = false;

  function run(command: KittyCommand) {
    if (disposed) return;
    const { keys } = command;
    if (upload && !keys.has("a")) return addPart(command);
    // Any other command ends an upload that was left halfway.
    upload = null;
    const action = keys.get("a") ?? "t";
    if (action === "d") return remove(keys);
    if (keys.has("I")) return reply(keys, "EINVAL:image numbers are not supported");
    if (action === "p") return reply(keys, place(keys));
    if (!["t", "T", "q"].includes(action)) return reply(keys, "EINVAL:unsupported action");
    if (keys.get("m") !== "1") return receive(command);
    upload = { first: command, parts: [command.payload], size: command.payload.length };
  }

  function addPart({ keys, payload, tooBig }: KittyCommand) {
    if (!upload) return;
    const { first, parts } = upload;
    upload.size += payload.length;
    first.tooBig ||= tooBig || upload.size > MAX_PAYLOAD;
    if (first.tooBig) parts.length = 0;
    else parts.push(payload);
    if (keys.has("q")) first.keys.set("q", keys.get("q")!);
    if (keys.get("m") === "1") return;
    upload = null;
    receive({ ...first, payload: join(parts) });
  }

  function receive(command: KittyCommand) {
    const { keys } = command;
    let decode;
    try {
      decode = readImage(command);
    } catch (error) {
      return reply(keys, messageOf(error));
    }
    // Right away: programs look at whether it comes before the answer to another question.
    if (keys.get("a") === "q") return reply(keys, "OK");

    const id = readNumber(keys, "i");
    if (!id) return;
    forget(id);
    const image: StoredImage = { bitmap: null, grids: new Map(), removed: null };
    images.set(id, image);
    const placed = keys.get("a") === "T" ? place(keys) : "OK";
    decoding = decoding.then(async () => {
      // Another one may have taken its place.
      if (images.get(id) !== image) return;
      const message = await decode().then((bitmap) => keep(id, image, bitmap), messageOf);
      if (message !== "OK" && images.get(id) === image) forget(id);
      reply(keys, message === "OK" ? placed : message);
    });
  }

  function keep(id: number, image: StoredImage, bitmap: ImageBitmap) {
    if (images.get(id) !== image) {
      bitmap.close();
    } else {
      image.bitmap = bitmap;
      makeRoom(image);
      onChange();
    }
    return "OK";
  }

  /** Drops the oldest, but first the ones that are not in use. */
  function makeRoom(added: StoredImage) {
    const size = ({ bitmap }: StoredImage) => (bitmap ? bitmap.width * bitmap.height : 0);
    let total = [...images.values()].reduce((sum, image) => sum + size(image), 0);
    const others = [...images].filter(([, image]) => image !== added && image.bitmap);
    const unused = others.filter(([, image]) => !image.grids.size);
    for (const [id, image] of new Set([...unused, ...others])) {
      if (total <= MAX_PIXELS) return;
      total -= size(image);
      forget(id);
    }
  }

  function place(keys: KittyCommand["keys"]) {
    if (keys.get("U") !== "1") return "EINVAL:only placements with U=1 are supported";
    const image = images.get(readNumber(keys, "i"));
    if (!image) return "ENOENT:no such image";
    const placement = readNumber(keys, "p");
    image.grids.delete(placement);
    image.grids.set(placement, { columns: readNumber(keys, "c"), rows: readNumber(keys, "r") });
    onChange();
    return "OK";
  }

  /** The other ways to delete do not apply to placeholders, which are text. */
  function remove(keys: KittyCommand["keys"]) {
    const what = keys.get("d")?.toLowerCase();
    if (what === "i") removeImage(readNumber(keys, "i"), readNumber(keys, "p"));
    if (what === "r") {
      const [first, last] = [readNumber(keys, "x"), readNumber(keys, "y")];
      for (const id of images.keys()) if (id >= first && id <= last) removeImage(id, 0);
    }
  }

  /** Its data stays while there is room, for `keepAll`. */
  function removeImage(id: number, placement: number) {
    const image = images.get(id);
    if (!image || kept) return;
    const last = lastGrid(image);
    if (placement) image.grids.delete(placement);
    else image.grids.clear();
    if (!image.grids.size) image.removed = last ?? image.removed;
    onChange();
  }

  function forget(id: number) {
    images.get(id)?.bitmap?.close();
    images.delete(id);
  }

  function reply(keys: KittyCommand["keys"], message: string) {
    const quiet = readNumber(keys, "q");
    if (disposed || quiet >= 2 || (quiet === 1 && message === "OK")) return;
    // Only numbers go back: the terminal must not type what a program tells it to.
    const names = ["i", "I", "p"].filter((name) => readNumber(keys, name));
    if (!names.includes("i") && !names.includes("I")) return;
    const about = names.map((name) => `${name}=${readNumber(keys, name)}`).join(",");
    send(`\x1b_G${about};${message}\x1b\\`);
  }

  return {
    run,
    /** What to draw for an image, once it is ready. */
    find(id: number) {
      const image = images.get(id);
      const grid = image && lastGrid(image);
      return image?.bitmap && grid ? { bitmap: image.bitmap, grid } : null;
    },
    /** For when the program has ended: brings back what it removed on its way out. */
    keepAll: () => {
      kept = true;
      for (const image of images.values()) {
        if (!image.grids.size && image.removed) image.grids.set(0, image.removed);
      }
      onChange();
    },
    dispose() {
      disposed = true;
      for (const id of images.keys()) forget(id);
    },
  };
}

function lastGrid(image: StoredImage) {
  return [...image.grids.values()].at(-1) ?? null;
}

function messageOf(error: unknown) {
  return error instanceof ImageError ? error.message : "EINVAL:the image could not be read";
}
