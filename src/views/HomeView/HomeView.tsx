import { useRef, useState } from "react";
import type { RecentProject } from "../../api/projects";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { Button } from "../../components/Button/Button";
import { Footer } from "../../components/Footer/Footer";
import { Legend } from "../../components/Legend/Legend";
import { createScale } from "../../components/Timeline/layout";
import { TitleBar } from "../../components/TitleBar/TitleBar";
import { errorMessage, formatTime } from "../../format";
import { useFolderDrop } from "../../hooks/useFolderDrop";
import { useNow } from "../../hooks/useNow";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useSessions } from "../../hooks/useSessions";
import { useSettings } from "../../hooks/useSettings";
import { useShortcut } from "../../hooks/useShortcut";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import styles from "./HomeView.module.css";
import { ProjectRow } from "./ProjectRow";

/** Where the lines start, after the names of the projects. */
const CHART_LEFT = 200;

/** Every project, with the ones that need the user first. */
export function HomeView({ projects }: { projects: RecentProject[] }) {
  const now = useNow();
  const { data: sessions = [], error: sessionsError } = useSessions();
  const { mutate: openProject, isPending, error: openError } = useOpenProject();
  const { timelineRange: range } = useSettings();
  const [chosenPath, setChosenPath] = useState<string | null>(null);
  const [rowsRef, size] = useSize<HTMLDivElement>();
  const listRef = useRef<HTMLUListElement>(null);
  useFolderDrop(openProject);
  useShortcut("o", () => openProject(undefined));

  const rows = projects
    .map((project) => ({
      project,
      // Rust lists the newest first.
      sessions: sessions.filter(({ repoPath }) => repoPath === project.path).reverse(),
    }))
    // Stable: the rest stays with the most recently opened first.
    .sort((a, b) => Number(needsUser(b.sessions)) - Number(needsUser(a.sessions)));
  const selectedPath =
    projects.find(({ path }) => path === chosenPath)?.path ?? rows[0].project.path;
  const nowX = size && Math.round(size.width - Math.min(275, Math.max(210, size.width * 0.267)));
  const scale = nowX && createScale({ range, now, left: CHART_LEFT, nowX });
  const error = openError ?? sessionsError;

  function moveFocus(step: number) {
    const buttons = [...(listRef.current?.querySelectorAll("button") ?? [])];
    const index = rows.findIndex(({ project }) => project.path === selectedPath);
    buttons[Math.max(0, Math.min(index + step, buttons.length - 1))]?.focus();
  }

  return (
    <div className={styles.view}>
      <TitleBar />
      <main className={styles.main}>
        <header className={styles.header}>
          <Logo className={styles.logo} />
          <h1 className={styles.title}>Boughs</h1>
          {/* Tells it apart from the installed app. */}
          {import.meta.env.DEV && <span className={styles.muted}>dev</span>}
          <span className={styles.drag}>{text.dragOr}</span>
          <Button
            className={styles.openFolder}
            disabled={isPending}
            onClick={() => openProject(undefined)}
          >
            {text.openFolder}
            <kbd>{shortcutLabels.openFolder}</kbd>
          </Button>
        </header>
        {error && (
          <p role="alert" className={styles.error}>
            {errorMessage(error)}
          </p>
        )}
        <div ref={rowsRef}>
          <div className={styles.axis}>
            <h2 className={styles.projects}>{text.projects}</h2>
            {scale &&
              scale.ticks.map(({ x, time }) => (
                <span key={time} style={{ left: x + 6 }}>
                  {formatTime(time)}
                </span>
              ))}
            {scale && (
              <span className={styles.now} style={{ left: scale.nowX + 8 }}>
                {text.now(formatTime(now))}
              </span>
            )}
          </div>
          {scale && size && (
            <ul
              ref={listRef}
              className={styles.list}
              onKeyDown={(event) => {
                if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
                if (event.metaKey || event.ctrlKey || event.altKey) return;
                event.preventDefault();
                moveFocus(event.key === "ArrowDown" ? 1 : -1);
              }}
            >
              {rows.map(({ project, sessions: projectSessions }, index) => (
                <ProjectRow
                  key={project.path}
                  project={project}
                  sessions={projectSessions}
                  scale={scale}
                  width={size.width}
                  now={now}
                  selected={project.path === selectedPath}
                  // Enter opens it right away.
                  autoFocus={index === 0}
                  disabled={isPending}
                  onSelect={() => setChosenPath(project.path)}
                  onOpen={() => openProject(project.path)}
                />
              ))}
            </ul>
          )}
        </div>
      </main>
      <Footer>
        <Legend />
      </Footer>
    </div>
  );
}

function needsUser(sessions: { status: string }[]) {
  return sessions.some(({ status }) => status === "NeedsYou" || status === "Failed");
}
