import type { ReactNode } from "react";
import { UsageMeter } from "../UsageMeter/UsageMeter";
import styles from "./Footer.module.css";

export function Footer({ children }: { children?: ReactNode }) {
  return (
    <footer className={styles.footer}>
      {children}
      <UsageMeter />
    </footer>
  );
}
