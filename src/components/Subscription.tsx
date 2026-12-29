import type { CodexAccount } from "../types/codex";
import { subscriptionInfo } from "../format";

export function Subscription({ account, t }: { account: CodexAccount; t: (key: string) => string }) {
  const info = subscriptionInfo(account, t);
  if (!info) return null;
  return (
    <div className="subscription" title={info.date} style={{ color: `var(--${info.tone})` }}>
      {info.label}
    </div>
  );
}
