import { memo, useLayoutEffect, useMemo, useRef } from "react";
import type { OpenPath } from "../../context/ActiveSessionContext";
import { text as texts } from "../../i18n";
import styles from "./FileText.module.css";

interface FileTextProps {
  text: string;
  truncated: boolean;
  open: OpenPath;
}

/** All the lines in one element, because there may be tens of thousands. */
export const FileText = memo(function FileText({ text, truncated, open }: FileTextProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const markRef = useRef<HTMLDivElement>(null);
  const { content, count, numbers } = useMemo(() => withNumbers(text), [text]);
  const line = open.line === null ? null : Math.min(Math.max(open.line, 1), count);

  // Again when the same link is opened again, but not when the file is read again.
  useLayoutEffect(() => {
    const scroll = scrollRef.current;
    const mark = markRef.current;
    if (scroll && mark) scroll.scrollTop = mark.offsetTop - scroll.clientHeight / 3;
  }, [open]);

  return (
    // Focusable, so that the arrow keys can scroll it.
    <div ref={scrollRef} className={styles.scroll} tabIndex={0}>
      <div className={styles.lines}>
        {line !== null && (
          <div ref={markRef} className={styles.mark} style={{ top: `${line - 1}lh` }} />
        )}
        <pre className={styles.numbers} aria-hidden>
          {numbers}
        </pre>
        <pre className={styles.text}>{content}</pre>
      </div>
      {truncated && <p className={styles.truncated}>{texts.truncated}</p>}
    </div>
  );
});

function withNumbers(text: string) {
  const content = text.replace(/\r\n?/g, "\n");
  const count = content.replace(/\n$/, "").split("\n").length;
  return {
    content,
    count,
    numbers: Array.from({ length: count }, (_, index) => index + 1).join("\n"),
  };
}
