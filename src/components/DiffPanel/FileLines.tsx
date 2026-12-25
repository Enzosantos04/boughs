import { memo } from "react";
import type { DiffLine, FileDiff } from "../../api/diff";
import { text } from "../../i18n/en";
import styles from "./FileLines.module.css";

/** Memoized: there may be thousands of lines. */
export const FileLines = memo(function FileLines({ diff }: { diff: FileDiff }) {
  return (
    // Focusable, so that the arrow keys can scroll it.
    <div className={styles.scroll} tabIndex={0}>
      <div className={styles.lines}>
        {diff.hunks.map(({ heading, lines }, index) => (
          <div key={index}>
            <p className={styles.heading}>{heading || text.lineNumber(firstNumber(lines))}</p>
            {lines.map((line, row) => (
              <Line key={row} line={line} />
            ))}
          </div>
        ))}
        {diff.truncated && <p className={styles.heading}>{text.truncated}</p>}
      </div>
    </div>
  );
});

function Line({ line }: { line: DiffLine }) {
  const kind = line.old === null ? "added" : line.new === null ? "removed" : undefined;
  return (
    <div className={styles.line} data-kind={kind}>
      <span className={styles.number}>{line.old}</span>
      <span className={styles.number}>{line.new}</span>
      <span className={styles.sign}>{kind && (kind === "added" ? "+" : "−")}</span>
      <span className={styles.text}>{line.text}</span>
    </div>
  );
}

function firstNumber([line]: DiffLine[]) {
  return line?.new ?? line?.old ?? 1;
}
