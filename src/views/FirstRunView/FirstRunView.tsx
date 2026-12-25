import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect } from "react";
import { Button } from "../../components/Button/Button";
import { TopBar } from "../../components/TopBar/TopBar";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useSessions } from "../../hooks/useSessions";
import { text } from "../../i18n/en";
import styles from "./FirstRunView.module.css";

export function FirstRunView() {
  const { error: sessionsError } = useSessions();
  const { mutate: openProject, isPending, error: openError } = useOpenProject();
  const error = openError ?? sessionsError;

  useEffect(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "drop" && payload.paths[0]) openProject(payload.paths[0]);
    });
    return () => void listening.then((stop) => stop());
  }, [openProject]);

  return (
    <div className={styles.view}>
      <TopBar />
      <main className={styles.main}>
        <section className={styles.intro}>
          <h1 className={styles.title}>{text.chooseProject}</h1>
          <p className={styles.hint}>{text.chooseProjectHint}</p>
          <div className={styles.choose}>
            <Button variant="primary" disabled={isPending} onClick={() => openProject(undefined)}>
              {text.chooseFolder}
            </Button>
            <span className={styles.hint}>{text.orDrag}</span>
          </div>
          {error && (
            <p role="alert" className={styles.error}>
              {String(error)}
            </p>
          )}
        </section>
        <section className={styles.guide}>
          <h2 className={styles.guideTitle}>{text.howToRead}</h2>
          <div className={styles.example}>
            <svg viewBox="0 0 1280 210" className={styles.drawing} aria-hidden>
              <path className={styles.trunk} d="M0 190H1280" />
              <path className={styles.idle} d="M140 190V46Q140 20 166 20H1114Q1140 20 1140 46V190" />
              <path className={styles.working} d="M170 20H500M700 20H980" />
              <circle cx="140" cy="190" r="7" />
              <circle cx="1140" cy="190" r="10" />
            </svg>
            <span style={{ left: "14%", top: 38 }}>{text.thickLine}</span>
            <span style={{ left: "40.2%", top: 38 }}>{text.thinLine}</span>
            <span style={{ left: "12.4%", bottom: 34 }}>{text.startsFrom}</span>
            <span style={{ right: "12.4%", bottom: 34 }}>{text.mergesBack}</span>
            <span className={styles.trunkName} style={{ left: 14, bottom: 28 }}>
              main
            </span>
          </div>
        </section>
      </main>
    </div>
  );
}
