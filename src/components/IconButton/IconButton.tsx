import { Button } from "../Button/Button";
import styles from "./IconButton.module.css";

const ICONS = {
  copy: "M5 5V2.5h6.5V9H9M2.5 5H9v6.5H2.5z",
  done: "M2.5 7.5l3 3 6-7",
  reload: "M11.5 7a4.5 4.5 0 1 1-1.4-3.2M11.5 1.8v2.7H8.8",
  openInApp: "M6 3H2.5v8.5H11V8M8 2.5h3.5V6M11.5 2.5L6.5 7.5",
  folder: "M1.5 11.5v-9h4l1.5 2h5.5v7z",
  file: "M3 1.5h5L11 4.5v8H3zM8 1.5v3h3",
  up: "M7 11.5v-9M3.5 6L7 2.5 10.5 6",
  close: "M3 3l8 8M11 3l-8 8",
};

export type IconName = keyof typeof ICONS;

export function Icon({ name }: { name: IconName }) {
  return (
    <svg className={styles.icon} width="14" height="14" viewBox="0 0 14 14" aria-hidden>
      <path
        d={ICONS[name]}
        fill="none"
        stroke="currentColor"
        strokeLinecap="round"
        strokeLinejoin="round"
        strokeWidth="1.2"
      />
    </svg>
  );
}

interface IconButtonProps {
  icon: IconName;
  label: string;
  onClick: () => void;
}

export function IconButton({ icon, label, onClick }: IconButtonProps) {
  return (
    <Button
      variant="quiet"
      className={styles.button}
      aria-label={label}
      title={label}
      onClick={onClick}
    >
      <Icon name={icon} />
    </Button>
  );
}
