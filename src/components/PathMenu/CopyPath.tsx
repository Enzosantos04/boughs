import { useEffect, useState } from "react";
import { text } from "../../i18n";
import { IconButton } from "../IconButton/IconButton";

const COPIED_MS = 1_500;

export function CopyPath({ path }: { path: string }) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <IconButton
      icon={copied ? "done" : "copy"}
      label={copied ? text.copied : text.copyPath}
      onClick={() => {
        navigator.clipboard.writeText(path).then(
          () => setCopied(true),
          (error: unknown) => console.error("could not copy the path:", error),
        );
      }}
    />
  );
}
