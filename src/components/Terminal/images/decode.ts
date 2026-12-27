import type { KittyCommand } from "./kitty";

/** About 128 MB, for each terminal. */
export const MAX_PIXELS = 32 * 1024 * 1024;
const MAX_IMAGE_PIXELS = MAX_PIXELS / 2;
const MAX_PNG_BYTES = 64 * 1024 * 1024;

/** Its message goes to the program that sent the image. */
export class ImageError extends Error {}

type Decode = () => Promise<ImageBitmap>;

/** Checks all it can without decoding, and throws an `ImageError`. */
export function readImage({ keys, payload, tooBig }: KittyCommand): Decode {
  if (tooBig) throw new ImageError("EFBIG:image data is too large");
  // The others are names of files, and what is on a terminal cannot be trusted.
  if ((keys.get("t") ?? "d") !== "d") throw new ImageError("EINVAL:only t=d is supported");
  const compressed = keys.has("o");
  if (compressed && keys.get("o") !== "z") throw new ImageError("EINVAL:unknown compression");
  const data = decodeBase64(payload);
  if (!data.length) throw new ImageError("ENODATA:no image data");

  switch (keys.get("f") ?? "32") {
    case "100":
      if (!compressed) checkPng(data);
      return () => decodePng(data, compressed);
    case "32":
      return readPixels(keys, data, compressed, 4);
    case "24":
      return readPixels(keys, data, compressed, 3);
    default:
      throw new ImageError("EINVAL:unknown format");
  }
}

async function decodePng(data: Uint8Array<ArrayBuffer>, compressed: boolean) {
  const png = compressed ? await inflate(data, MAX_PNG_BYTES) : data;
  checkPng(png);
  // Not an <img>: the CSP of the app does not allow addresses made from data.
  return createImageBitmap(new Blob([png], { type: "image/png" }));
}

function readPixels(
  keys: KittyCommand["keys"],
  data: Uint8Array<ArrayBuffer>,
  compressed: boolean,
  channels: number,
): Decode {
  const [width, height] = [readNumber(keys, "s"), readNumber(keys, "v")];
  checkSize(width, height);
  const size = width * height * channels;
  const checkLength = (length: number) => {
    if (length < size) throw new ImageError("ENODATA:insufficient image data");
  };
  if (!compressed) checkLength(data.length);
  return async () => {
    const pixels = compressed ? await inflate(data, size) : data;
    checkLength(pixels.length);
    return createImageBitmap(new ImageData(addAlpha(pixels, channels, width * height), width));
  };
}

function addAlpha(pixels: Uint8Array<ArrayBuffer>, channels: number, count: number) {
  if (channels === 4) return new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, count * 4);
  const result = new Uint8ClampedArray(count * 4).fill(255);
  for (let pixel = 0; pixel < count; pixel++) {
    result[pixel * 4] = pixels[pixel * 3];
    result[pixel * 4 + 1] = pixels[pixel * 3 + 1];
    result[pixel * 4 + 2] = pixels[pixel * 3 + 2];
  }
  return result;
}

const PNG_START = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

/** The size is always in the same place, so it is known before decoding. */
function checkPng(data: Uint8Array) {
  if (data.length < 24 || PNG_START.some((byte, at) => data[at] !== byte)) {
    throw new ImageError("EBADPNG:not a PNG image");
  }
  const view = new DataView(data.buffer, data.byteOffset);
  checkSize(view.getUint32(16), view.getUint32(20));
}

function checkSize(width: number, height: number) {
  if (!width || !height) throw new ImageError("EINVAL:the image has no size");
  if (width * height > MAX_IMAGE_PIXELS) throw new ImageError("EFBIG:the image is too large");
}

function decodeBase64(payload: Uint8Array) {
  let binary;
  try {
    binary = atob(new TextDecoder().decode(payload));
  } catch {
    throw new ImageError("EINVAL:invalid base64");
  }
  const bytes = new Uint8Array(binary.length);
  for (let at = 0; at < binary.length; at++) bytes[at] = binary.charCodeAt(at);
  return bytes;
}

/** A few bytes can expand to a lot, so it stops at the limit. */
async function inflate(data: Uint8Array<ArrayBuffer>, limit: number) {
  const reader = new Blob([data])
    .stream()
    .pipeThrough(new DecompressionStream("deflate"))
    .getReader();
  const parts: Uint8Array<ArrayBuffer>[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    parts.push(value);
    size += value.length;
    if (size > limit) {
      void reader.cancel();
      throw new ImageError("EFBIG:image data is too large");
    }
  }
  return new Uint8Array(await new Blob(parts).arrayBuffer());
}

/** Zero if it is missing or is not a number the protocol allows. */
export function readNumber(keys: KittyCommand["keys"], key: string) {
  const value = keys.get(key) ?? "";
  const number = /^\d{1,10}$/.test(value) ? Number(value) : 0;
  return number <= 0xffffffff ? number : 0;
}
