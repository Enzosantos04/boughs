import type { ReactNode } from "react";
import { useSettings } from "../../hooks/useSettings";
import { UpdateNotice } from "../UpdateNotice/UpdateNotice";
import { UsageMeter } from "../UsageMeter/UsageMeter";
import styles from "./Footer.module.css";

export function Footer({ children }: { children?: ReactNode }) {
  const { showUsage } = useSettings();
  return (
    <footer className={styles.footer}>
      {children}
      <UpdateNotice />
      {showUsage && <UsageMeter />}
    </footer>
  );
}
