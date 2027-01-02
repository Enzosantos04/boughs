import type { Amount, TokenPart } from "../../../api/tokens";
import { formatCost, formatTokens } from "../../../format";
import { text } from "../../../i18n";
import styles from "./TokenMix.module.css";

const PARTS: TokenPart[] = ["input", "cacheWrite", "cacheRead", "output"];

/** Where the tokens and the cost come from. */
export function TokenMix({ mix }: { mix: Record<TokenPart, Amount> }) {
  return (
    <div className={styles.mix}>
      <h3 className={styles.title}>{text.tokenMix}</h3>
      <div className={styles.bar} aria-hidden>
        {PARTS.filter((part) => mix[part].tokens > 0).map((part) => (
          <span key={part} data-part={part} style={{ flexGrow: mix[part].tokens }} />
        ))}
      </div>
      <dl className={styles.parts}>
        {PARTS.map((part) => (
          <div key={part} className={styles.part}>
            <dt className={styles.name}>
              <i data-part={part} aria-hidden />
              {text.tokenParts[part]}
            </dt>
            <dd className={styles.tokens}>{formatTokens(mix[part].tokens)}</dd>
            <dd className={styles.cost}>{formatCost(mix[part].cost)}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
