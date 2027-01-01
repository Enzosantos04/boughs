import type { Program } from "../../api/programs";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { Button } from "../../components/Button/Button";
import { Footer } from "../../components/Footer/Footer";
import { InstallClaude } from "../../components/InstallClaude/InstallClaude";
import { TitleBar } from "../../components/TitleBar/TitleBar";
import { useFolderDrop } from "../../hooks/useFolderDrop";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useAppVersion, useClaudeAccount, usePrograms } from "../../hooks/usePrograms";
import { useNow } from "../../hooks/useNow";
import { useProjects, useSuggestedProjects } from "../../hooks/useProjects";
import { useShortcut } from "../../hooks/useShortcut";
import { daysAgo, errorMessage, folderName } from "../../format";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import styles from "./FirstRunView.module.css";
import { TimelineExample } from "./TimelineExample";

/** `error` is from undoing the removal of the last project. */
export function FirstRunView({ error: undoError }: { error: Error | null }) {
  const { error: projectsError } = useProjects();
  const { data: suggestions = [], isPending: isLoadingSuggestions } = useSuggestedProjects();
  const now = useNow();
  const { data: programs } = usePrograms();
  const { data: version } = useAppVersion();
  const { mutate: openProject, isPending, error: openError } = useOpenProject();
  const error = openError ?? undoError ?? projectsError;
  const isOver = useFolderDrop(openProject);
  useShortcut("o", () => openProject(undefined));

  return (
    <div className={styles.view}>
      <TitleBar />
      <main className={styles.main}>
        <div className={styles.start}>
          <section>
            <div className={styles.brand}>
              <Logo className={styles.logo} label="Boughs" />
              {/* Tells it apart from the installed app. */}
              {import.meta.env.DEV && <span className={styles.muted}>dev</span>}
            </div>
            <h1 className={styles.title}>{text.welcome}</h1>
            <p className={styles.intro}>{text.welcomeHint}</p>
            <ul className={styles.programs}>
              {programs && <ProgramCheck name="Claude Code" program={programs.claude} />}
              {programs && <ProgramCheck name="Git" program={programs.git} />}
            </ul>
            {programs && <InstallClaude error={programs.claude.error} />}
            {programs?.claude.path && <SignIn />}
          </section>
          {/* The list changes the drop area, so both appear together. */}
          <section className={styles.choose} data-loading={isLoadingSuggestions || undefined}>
            <div
              className={styles.drop}
              data-over={isOver || undefined}
              data-small={suggestions.length > 0 || undefined}
            >
              <div>
                <h2 className={styles.dropTitle}>{text.dragProject}</h2>
                <p className={styles.muted}>{text.anyFolder}</p>
              </div>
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
                {errorMessage(error)}
              </p>
            )}
            {suggestions.length > 0 && (
              <>
                <h2 className={styles.suggestionsTitle}>{text.usedClaude}</h2>
                <ul className={styles.suggestions}>
                  {suggestions.map(({ path, shortPath, usedAt }) => (
                    <li key={path}>
                      <button
                        type="button"
                        className={styles.suggestion}
                        title={path}
                        disabled={isPending}
                        onClick={() => openProject(path)}
                      >
                        <span className={styles.name}>{folderName(path)}</span>
                        <span className={styles.path}>{shortPath}</span>
                        <span className={styles.muted}>{daysAgo(usedAt, now)}</span>
                        <svg width="6" height="10" viewBox="0 0 6 10" aria-hidden>
                          <path d="M1 1l4 4-4 4" />
                        </svg>
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </section>
        </div>
        <TimelineExample />
      </main>
      <Footer>{version && <span>{text.appVersion(version)}</span>}</Footer>
    </div>
  );
}

/** Only for who still has no account in Claude Code. */
function SignIn() {
  const { signedIn, error, isWaiting, signIn } = useClaudeAccount();
  if (signedIn !== false) return null;
  return (
    <div className={styles.signIn}>
      <Button onClick={signIn}>{text.signInToClaude}</Button>
      <p className={error ? styles.failed : styles.muted}>
        {error ? errorMessage(error) : isWaiting && text.finishInBrowser}
      </p>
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
      <span className={styles.result}>{error ? errorMessage(error) : (version ?? text.found)}</span>
    </li>
  );
}
