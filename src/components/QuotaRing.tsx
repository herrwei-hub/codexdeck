import { quotaColor } from "../format";

interface Props {
  percent?: number;
  label: string;
  color?: string;
  sublabel?: string;
}

// Draw a continuous arc to avoid the faceted edges of dashed strokes in WebView2.
function progressArc(value: number) {
  const angle = (value / 100) * 2 * Math.PI;
  const x = 34 + 30.5 * Math.sin(angle);
  const y = 34 - 30.5 * Math.cos(angle);
  return `M 34 3.5 A 30.5 30.5 0 ${value > 50 ? 1 : 0} 1 ${x} ${y}`;
}

export function QuotaRing({ percent, label, sublabel, color }: Props) {
  const value = Math.max(0, Math.min(100, Math.round(percent ?? 0)));
  return (
    <div className="ring-item">
      <div className="ring-face">
        <svg width="68" height="68" viewBox="0 0 68 68" fill="none" strokeWidth="5" aria-hidden="true">
          {value < 100 && <circle className="ring-track" cx="34" cy="34" r="30.5" />}
          {value > 0 && (
            <g className="ring-progress" stroke="currentColor" style={{ color: color ?? quotaColor(value) }}>
              {value === 100
                ? <circle cx="34" cy="34" r="30.5" />
                : <path d={progressArc(value)} strokeLinecap="round" />}
            </g>
          )}
        </svg>
        <strong>{percent == null ? "—" : `${value}%`}</strong>
        <span>{label}</span>
      </div>
      <div className="ring-reset">{sublabel}</div>
    </div>
  );
}
