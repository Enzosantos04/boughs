import { useEffectEvent, useLayoutEffect, useState, type KeyboardEvent } from "react";
import type { Project, RecentProject } from "../../../api/projects";
import type { Session } from "../../../api/sessions";
import { IconButton } from "../../../components/IconButton/IconButton";
import { SettingIcon } from "../../../components/SettingIcon/SettingIcon";
import { Row } from "../../../components/SettingsLayout/SettingsLayout";
import { folderName } from "../../../format";
import { moved, shiftOf, useRowDrag } from "../../../hooks/useRowDrag";
import { text } from "../../../i18n";
import styles from "./ProjectsList.module.css";

interface ProjectsListProps {
  /** At least one. */
  projects: RecentProject[];
  /** From every project. `undefined` while they load. */
  sessions: Session[] | undefined;
  /** The last one that the user added. It may have been in the list before. */
  added: Project | null;
  onReorder: (projects: RecentProject[]) => void;
  onRemove: (project: RecentProject) => void;
}

/** In the order of the user, who changes it here with the same keys as in the home screen. */
export function ProjectsList({
  projects,
  sessions,
  added,
  onReorder,
  onRemove,
}: ProjectsListProps) {
  /** The last row that the user was in. */
  const [chosen, setChosen] = useState<{ path: string; index: number } | null>(null);
  const paths = projects.map(({ path }) => path);
  const { listRef, scrollRef, drag, startDrag } = useRowDrag(paths, moveTo);
  const shownPaths = drag ? moved(paths, drag.from, drag.to) : paths;

  function rowButton(index: number) {
    const buttons = listRef.current?.querySelectorAll<HTMLButtonElement>("[data-project]");
    return buttons?.[Math.max(0, Math.min(index, paths.length - 1))];
  }

  function moveTo(path: string, index: number) {
    if (index < 0 || index >= paths.length) return;
    setChosen({ path, index });
    onReorder(moved(projects, paths.indexOf(path), index));
  }

  function remove(index: number) {
    setChosen({ path: paths[index], index });
    onRemove(projects[index]);
  }

  function onKeyDown(event: KeyboardEvent, index: number) {
    if (event.metaKey || event.ctrlKey) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = index + (event.key === "ArrowDown" ? 1 : -1);
      if (event.altKey) moveTo(paths[index], next);
      else rowButton(next)?.focus();
    } else if (event.key === "Delete" && !event.altKey && !event.repeat) {
      event.preventDefault();
      remove(index);
    }
  }

  // The row with the focus may be gone or out of view.
  const showRow = useEffectEvent((path: string | undefined, index: number) => {
    const listed = path === undefined ? -1 : paths.indexOf(path);
    // When a project is removed, the next one takes its place.
    const row = rowButton(listed < 0 ? index : listed);
    if (document.activeElement === document.body) row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: "nearest" });
  });
  const showChosen = useEffectEvent(() => {
    if (chosen) showRow(chosen.path, chosen.index);
  });
  const order = paths.join("\n");
  useLayoutEffect(() => showChosen(), [order]);
  useLayoutEffect(() => {
    if (added) showRow(added.path, 0);
  }, [added]);

  return (
    <ul
      ref={(list) => {
        listRef.current = list;
        // The tab scrolls, not the list.
        scrollRef.current = list?.closest("main") ?? null;
      }}
      className={styles.list}
      data-dragging={drag ? true : undefined}
    >
      {projects.map((project, index) => {
        const { path } = project;
        const isDragged = path === drag?.id;
        const offset = !drag ? 0 : index === drag.from ? drag.offset : shiftOf(index, drag);
        return (
          <li
            key={path}
            className={styles.item}
            data-dragged={isDragged || undefined}
            data-divided={shownPaths.indexOf(path) > 0 || undefined}
            style={offset ? { translate: `0 ${offset}px` } : undefined}
            onKeyDown={(event) => onKeyDown(event, index)}
          >
            {/* Covers the row, which is dragged from anywhere. */}
            <button
              type="button"
              className={styles.handle}
              data-project
              title={isDragged ? undefined : path}
              aria-label={`${text.moveProject}: ${folderName(path)}`}
              aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown Delete"
              // WebKit would take the focus away from it.
              onMouseDown={(event) => event.preventDefault()}
              onPointerDown={(event) => {
                event.currentTarget.focus({ preventScroll: true });
                startDrag(path, event);
              }}
              onFocus={() => setChosen({ path, index })}
            />
            <Row
              icon={<SettingIcon name="projects" />}
              label={folderName(path)}
              hint={project.shortPath}
              isPath
            >
              <span className={styles.summary}>{sessions && summary(project, sessions)}</span>
              <span className={styles.remove}>
                <IconButton
                  icon="close"
                  label={`${text.removeProject}: ${folderName(path)}`}
                  onClick={() => remove(index)}
                />
              </span>
            </Row>
          </li>
        );
      })}
      {drag && (
        <li
          className={styles.slot}
          style={{ top: drag.slotTop, height: drag.height }}
          aria-hidden
        />
      )}
    </ul>
  );
}

function summary({ path, branch, isPlain }: RecentProject, sessions: Session[]) {
  if (branch === null && !isPlain) return text.projectUnavailable;
  const open = sessions.filter(({ repoPath, endedAt }) => repoPath === path && !endedAt).length;
  return open > 0 ? text.openCount(open) : text.nothingRunning;
}
