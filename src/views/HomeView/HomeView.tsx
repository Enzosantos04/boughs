import { useEffectEvent, useLayoutEffect, useState, type KeyboardEvent } from "react";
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
import { useReorderProjects } from "../../hooks/useReorderProjects";
import { shiftOf, useRowDrag } from "../../hooks/useRowDrag";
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

interface HomeViewProps {
  /** At least one. */
  projects: RecentProject[];
  /** From removing a project or undoing it. */
  error: Error | null;
  onRemove: (project: RecentProject) => void;
}

/** Every project, in the order that the user chose. */
export function HomeView({ projects, error: removeError, onRemove }: HomeViewProps) {
  const now = useNow();
  const { data: sessions = [], error: sessionsError } = useSessions();
  const { mutate: openProject, isPending, error: openError } = useOpenProject();
  const { timelineRange: range } = useSettings();
  const { mutate: reorder, error: orderError } = useReorderProjects();
  const [chosen, setChosen] = useState({ path: "", index: 0 });
  const [rowsRef, size] = useSize<HTMLDivElement>();
  const paths = projects.map(({ path }) => path);
  const { listRef, scrollRef, drag, startDrag } = useRowDrag(paths, moveTo);
  useFolderDrop(openProject);
  useShortcut("o", () => openProject(undefined));

  // When a project is removed, the next one takes its place.
  const selectedIndex = paths.includes(chosen.path)
    ? paths.indexOf(chosen.path)
    : Math.min(chosen.index, paths.length - 1);
  const selectedPath = paths[selectedIndex];
  const shownPaths = drag ? moved(paths, drag.from, drag.to) : paths;
  const nowX = size && Math.round(size.width - Math.min(275, Math.max(210, size.width * 0.267)));
  const scale = nowX && createScale({ range, now, left: CHART_LEFT, nowX });
  const error = openError ?? removeError ?? orderError ?? sessionsError;

  function moveFocus(step: number) {
    rowButton(selectedIndex + step)?.focus();
  }

  function rowButton(index: number) {
    const buttons = listRef.current?.querySelectorAll<HTMLButtonElement>("[data-project]");
    return buttons?.[Math.max(0, Math.min(index, paths.length - 1))];
  }

  function moveTo(path: string, index: number) {
    if (index < 0 || index >= paths.length) return;
    setChosen({ path, index });
    reorder(moved(projects, paths.indexOf(path), index));
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      if (event.altKey) moveTo(selectedPath, selectedIndex + step);
      else moveFocus(step);
    } else if (event.key === "Delete" && !event.altKey && !event.repeat) {
      event.preventDefault();
      onRemove(projects[selectedIndex]);
    }
  }

  // The row with the focus may be gone or out of view.
  const showSelected = useEffectEvent(() => {
    const row = rowButton(selectedIndex);
    if (document.activeElement === document.body) row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: "nearest" });
  });
  const order = paths.join("\n");
  useLayoutEffect(() => showSelected(), [order]);

  return (
    <div className={styles.view}>
      <TitleBar />
      <main ref={scrollRef} className={styles.main}>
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
              data-dragging={drag ? true : undefined}
              onKeyDown={onKeyDown}
            >
              {projects.map((project, index) => (
                <ProjectRow
                  key={project.path}
                  project={project}
                  // Rust lists the newest first.
                  sessions={sessions.filter(({ repoPath }) => repoPath === project.path).reverse()}
                  scale={scale}
                  width={size.width}
                  now={now}
                  selected={index === selectedIndex}
                  dragged={project.path === drag?.id}
                  offset={!drag ? 0 : index === drag.from ? drag.offset : shiftOf(index, drag)}
                  // A line between projects, except next to the selected one.
                  divided={[project.path, before(shownPaths, project.path)].every(
                    (path) => path !== undefined && path !== selectedPath,
                  )}
                  // Enter opens it right away.
                  autoFocus={index === 0}
                  disabled={isPending}
                  onSelect={() => setChosen({ path: project.path, index })}
                  onOpen={() => openProject(project.path)}
                  onRemove={() => onRemove(project)}
                  onGrab={(event) => startDrag(project.path, event)}
                />
              ))}
              {drag && (
                <li
                  className={styles.slot}
                  style={{ top: drag.slotTop, height: drag.height }}
                  aria-hidden
                />
              )}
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

function moved<T>(items: T[], from: number, to: number) {
  const rest = items.filter((_, index) => index !== from);
  return [...rest.slice(0, to), items[from], ...rest.slice(to)];
}

function before(paths: string[], path: string): string | undefined {
  return paths[paths.indexOf(path) - 1];
}
