import type { FolderItem } from "../../api/files";
import { folderAbove } from "../../format";
import { text } from "../../i18n";
import { Icon, type IconName } from "../IconButton/IconButton";
import styles from "./FolderItems.module.css";

interface FolderItemsProps {
  path: string;
  items: FolderItem[];
  truncated: boolean;
  onOpen: (path: string) => void;
}

export function FolderItems({ path, items, truncated, onOpen }: FolderItemsProps) {
  const above = folderAbove(path);
  return (
    <div className={styles.scroll}>
      <ul className={styles.items}>
        {above && <Item icon="up" name={text.parentFolder} onOpen={() => onOpen(above)} />}
        {items.map((item) => (
          <Item
            key={item.path}
            icon={item.kind}
            name={item.name}
            onOpen={() => onOpen(item.path)}
          />
        ))}
      </ul>
      {items.length === 0 && <p className={styles.note}>{text.emptyFolder}</p>}
      {truncated && <p className={styles.note}>{text.moreItems}</p>}
    </div>
  );
}

function Item({ icon, name, onOpen }: { icon: IconName; name: string; onOpen: () => void }) {
  return (
    <li>
      <button type="button" className={styles.item} data-icon={icon} title={name} onClick={onOpen}>
        <Icon name={icon} />
        <span className={styles.name}>{name}</span>
      </button>
    </li>
  );
}
