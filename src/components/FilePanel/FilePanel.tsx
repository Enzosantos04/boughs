import { useEffect, useRef } from "react";
import type { OpenedPath } from "../../api/files";
import type { OpenPath } from "../../context/ActiveSessionContext";
import { errorMessage, folderName } from "../../format";
import { useFile, useReloadFile } from "../../hooks/useFile";
import { text } from "../../i18n";
import { fileManager } from "../../platform";
import { IconButton } from "../IconButton/IconButton";
import { CopyPath } from "../PathMenu/CopyPath";
import styles from "./FilePanel.module.css";
import { FileText } from "./FileText";
import { FolderItems } from "./FolderItems";
import { ImageView } from "./ImageView";
import { Unsupported } from "./Unsupported";

interface FilePanelProps {
  sessionId: string;
  open: OpenPath;
  onOpen: (path: string) => void;
  /** In the default app, or in the folder where it is. */
  onOpenOutside: (path: string, inFolder: boolean) => void;
  onClose: () => void;
}

/** A file or folder from the terminal, next to it. */
export function FilePanel({ sessionId, open, onOpen, onOpenOutside, onClose }: FilePanelProps) {
  const { data: opened, error } = useFile(sessionId, open.path);
  const reload = useReloadFile(sessionId, open.path);
  const ref = useRef<HTMLElement>(null);
  const path = opened?.path ?? open.path;

  // The user goes on typing in the terminal, unless this covers it or had the focus already.
  useEffect(() => {
    const panel = ref.current;
    if (!panel) return;
    const isCovering = panel.offsetLeft === 0;
    if (isCovering || document.activeElement === document.body) panel.focus();
  }, [open]);

  return (
    <section
      ref={ref}
      className={styles.panel}
      aria-label={folderName(path)}
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose();
      }}
    >
      <header className={styles.header}>
        <div className={styles.names}>
          <h3 className={styles.name}>{folderName(path)}</h3>
          <p className={styles.path} title={path}>
            {/* It is cut at the start, and this keeps the slashes in place. */}
            <bdi>{path}</bdi>
          </p>
        </div>
        <IconButton icon="reload" label={text.reload} onClick={reload} />
        <CopyPath key={path} path={path} />
        {opened?.canOpen && (
          <IconButton
            icon="openInApp"
            label={text.openInDefaultApp}
            onClick={() => onOpenOutside(path, false)}
          />
        )}
        <IconButton
          icon="folder"
          label={text.showInFolder[fileManager]}
          onClick={() => onOpenOutside(path, true)}
        />
        <IconButton icon="close" label={text.close} onClick={onClose} />
      </header>
      {error ? (
        <p role="alert" className={`${styles.note} ${styles.error}`}>
          {errorMessage(error)}
        </p>
      ) : (
        opened && (
          <Content
            key={path}
            sessionId={sessionId}
            opened={opened}
            open={open}
            onOpen={onOpen}
            onOpenOutside={(inFolder) => onOpenOutside(path, inFolder)}
          />
        )
      )}
    </section>
  );
}

function Content({
  sessionId,
  opened,
  open,
  onOpen,
  onOpenOutside,
}: {
  sessionId: string;
  opened: OpenedPath;
  open: OpenPath;
  onOpen: (path: string) => void;
  onOpenOutside: (inFolder: boolean) => void;
}) {
  const { content, path } = opened;
  switch (content.type) {
    case "text":
      return <FileText text={content.text} truncated={content.truncated} open={open} />;
    case "image":
      return <ImageView sessionId={sessionId} opened={opened} onOpenOutside={onOpenOutside} />;
    case "folder":
      return (
        <FolderItems
          path={path}
          items={content.items}
          truncated={content.truncated}
          onOpen={onOpen}
        />
      );
    case "unsupported":
      return (
        <Unsupported
          reason={content.reason === "binary" ? text.binaryContent : text.tooLargeContent}
          opened={opened}
          onOpenOutside={onOpenOutside}
        />
      );
  }
}
