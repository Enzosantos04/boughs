import { useEffect, useRef, useState } from "react";
import type { OpenedPath } from "../../api/files";
import { errorMessage, formatSize } from "../../format";
import { useImage } from "../../hooks/useFile";
import { text } from "../../i18n";
import styles from "./ImageView.module.css";
import { Unsupported } from "./Unsupported";

/** More than any screen shows. A canvas takes 4 bytes for each pixel. */
const MAX_SIDE = 4096;

interface ImageViewProps {
  sessionId: string;
  opened: OpenedPath;
  onOpenOutside: (inFolder: boolean) => void;
}

/** Drawn in a canvas: the CSP of the app does not allow `blob:` and `data:` images. */
export function ImageView({ sessionId, opened, onOpenOutside }: ImageViewProps) {
  const { data: bytes, error } = useImage(sessionId, opened.path);
  const ref = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState<{ width: number; height: number } | null>(null);
  const [isUnreadable, setUnreadable] = useState(false);

  useEffect(() => {
    if (!bytes) return;
    let isCurrent = true;
    createImageBitmap(new Blob([bytes])).then(
      (bitmap) => {
        if (isCurrent && ref.current) {
          draw(bitmap, ref.current);
          setSize({ width: bitmap.width, height: bitmap.height });
          setUnreadable(false);
        }
        bitmap.close();
      },
      () => {
        if (isCurrent) setUnreadable(true);
      },
    );
    return () => {
      isCurrent = false;
    };
  }, [bytes]);

  if (error) {
    return (
      <p role="alert" className={styles.error}>
        {errorMessage(error)}
      </p>
    );
  }
  return (
    <>
      {isUnreadable && (
        <Unsupported reason={text.imageUnreadable} opened={opened} onOpenOutside={onOpenOutside} />
      )}
      {/* It stays, for when the file is read again and has an image. */}
      <div className={styles.frame} hidden={isUnreadable}>
        <canvas
          ref={ref}
          role="img"
          aria-label={opened.path}
          className={styles.image}
          hidden={!size}
        />
      </div>
      {size && !isUnreadable && (
        <p className={styles.size}>
          {text.imageSize(size.width, size.height)}
          {opened.size !== null && <span>{formatSize(opened.size)}</span>}
        </p>
      )}
    </>
  );
}

function draw(bitmap: ImageBitmap, canvas: HTMLCanvasElement) {
  const scale = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
  canvas.width = Math.max(1, Math.round(bitmap.width * scale));
  canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  const context = canvas.getContext("2d");
  if (!context) return;
  context.imageSmoothingQuality = "high";
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
}
