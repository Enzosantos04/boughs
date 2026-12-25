import type { Program } from "../../api/programs";
import logo from "../../assets/logo.svg";
import { Button } from "../../components/Button/Button";
import { Footer } from "../../components/Footer/Footer";
import { TitleBar } from "../../components/TitleBar/TitleBar";
import { useFolderDrop } from "../../hooks/useFolderDrop";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useAppVersion, usePrograms } from "../../hooks/usePrograms";
import { useProjects } from "../../hooks/useProjects";
import { useShortcut } from "../../hooks/useShortcut";
import { text } from "../../i18n/en";
import { shortcutLabels } from "../../platform";
import styles from "./FirstRunView.module.css";
import { TimelineExample } from "./TimelineExample";

export function FirstRunView() {
  const { error: projectsError } = useProjects();
  const { data: programs } = usePrograms();
  const { data: version } = useAppVersion();
  const { mutate: openProject, isPending, error: openError } = useOpenProject();
  const error = openError ?? projectsError;
  const isOver = useFolderDrop(openProject);
  useShortcut("o", () => openProject(undefined));

  return (
    <div className={styles.view}>
      <TitleBar />
      <main className={styles.main}>
        <div className={styles.start}>
          <section>
            <div className={styles.brand}>
              <img className={styles.logo} src={logo} alt="Boughs" />
              {/* Tells it apart from the installed app. */}
              {import.meta.env.DEV && <span className={styles.muted}>dev</span>}
            </div>
            <h1 className={styles.title}>{text.welcome}</h1>
            <p className={styles.intro}>{text.welcomeHint}</p>
            <ul className={styles.programs}>
              {programs && <ProgramCheck name="Claude Code" program={programs.claude} />}
              {programs && <ProgramCheck name="Git" program={programs.git} />}
            </ul>
          </section>
          <section className={styles.choose}>
            <div className={styles.drop} data-over={isOver || undefined}>
              <h2 className={styles.dropTitle}>{text.dragProject}</h2>
              <p className={styles.muted}>{text.mustBeRepository}</p>
              <Button
                className={styles.chooseFolder}
                variant="primary"
                disabled={isPending}
                onClick={() => openProject(undefined)}
              >
                {text.chooseFolder}
                <kbd>{shortcutLabels.openFolder}</kbd>
              </Button>
            </div>
            {error && (
              <p role="alert" className={styles.error}>
                {String(error)}
              </p>
            )}
          </section>
        </div>
        <TimelineExample />
      </main>
      <Footer>{version && <span>{text.appVersion(version)}</span>}</Footer>
    </div>
  );
}

function ProgramCheck({ name, program: { version, error } }: { name: string; program: Program }) {
  return (
    <li className={styles.program} data-missing={error ? true : undefined}>
      <svg className={styles.mark} width="11" height="11" viewBox="0 0 11 11" aria-hidden>
        <path d={error ? "M2 2l7 7M9 2l-7 7" : "M1 6l3 3 6-7"} />
      </svg>
      <span className={styles.programName}>{name}</span>
      <span className={styles.result}>{error ?? version ?? text.found}</span>
    </li>
  );
}
