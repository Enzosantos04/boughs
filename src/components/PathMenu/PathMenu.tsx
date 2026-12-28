import { useLayoutEffect, useRef } from "react";
import type { FoundPath } from "../../api/files";
import { text } from "../../i18n";
import { fileManager, openClickLabels } from "../../platform";
import type { LinkBox } from "../Terminal/linkMenu";
import { CopyPath } from "./CopyPath";
import styles from "./PathMenu.module.css";

export type PathAction = "open" | "openInApp" | "showInFolder";

/** From the menu to the link, and to the edges of the window. */
const GAP = 4;
const MARGIN = 8;

interface PathMenuProps {
  found: FoundPath;
  /** Of the link, in the window. */
  box: LinkBox;
  onAction: (action: PathAction) => void;
  /** Not `onMouseEnter`, which React calls before the terminal knows that the mouse left it. */
  onMouseOver: () => void;
  onMouseLeave: () => void;
}

/** What to do with the path under the mouse. The focus stays in the terminal. */
export function PathMenu({ found, box, onAction, ...mouse }: PathMenuProps) {
  const ref = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const menu = ref.current;
    if (!menu) return;
    menu.showPopover();
    const { offsetWidth: width, offsetHeight: height } = menu;
    const above = box.top - GAP - height;
    const below = Math.min(box.bottom + GAP, window.innerHeight - MARGIN - height);
    menu.style.top = `${above >= MARGIN ? above : Math.max(MARGIN, below)}px`;
    menu.style.left = `${Math.max(MARGIN, Math.min(box.left, window.innerWidth - MARGIN - width))}px`;
  }, [box]);

  const clickLabel = (keys: string) => <kbd className={styles.keys}>{`${keys}${text.click}`}</kbd>;

  return (
    <div
      ref={ref}
      popover="manual"
      role="group"
      aria-label={text.pathActions(found.path)}
      className={styles.menu}
      onMouseDown={(event) => event.preventDefault()}
      {...mouse}
    >
      <div className={styles.header}>
        <p className={styles.path}>{found.path}</p>
        <CopyPath path={found.path} />
      </div>
      <hr className={styles.divider} />
      <button type="button" className={styles.item} onClick={() => onAction("open")}>
        {found.kind === "folder" ? text.openFolder : text.openFile}
        {clickLabel(openClickLabels.here)}
      </button>
      {found.canOpen && (
        <button type="button" className={styles.item} onClick={() => onAction("openInApp")}>
          {text.openInDefaultApp}
          {clickLabel(openClickLabels.app)}
        </button>
      )}
      <button type="button" className={styles.item} onClick={() => onAction("showInFolder")}>
        {text.showInFolder[fileManager]}
        {!found.canOpen && clickLabel(openClickLabels.app)}
      </button>
    </div>
  );
}
