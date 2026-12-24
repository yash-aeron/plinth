import { useRef, type PointerEvent, type WheelEvent } from 'react';
import { Volume2, VolumeX } from 'lucide-react';

interface PrecisionFaderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  defaultValue?: number;
  unit?: string;
  ticks?: string[];
  muted?: boolean;
  onToggleMute?: () => void;
  onChange: (next: number) => void;
  formatValue?: (val: number) => string;
}

export function PrecisionFader({
  label,
  value,
  min,
  max,
  step = 0.5,
  defaultValue,
  unit = '',
  ticks,
  muted = false,
  onToggleMute,
  onChange,
  formatValue,
}: PrecisionFaderProps) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const draggingRef = useRef(false);

  const ratio = max > min ? Math.min(1, Math.max(0, (value - min) / (max - min))) : 0;

  const updateFromClientX = (clientX: number) => {
    const el = trackRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const r = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    const raw = min + r * (max - min);
    const snapped = Math.round(raw / step) * step;
    onChange(Number(Math.min(max, Math.max(min, snapped)).toFixed(3)));
  };

  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    draggingRef.current = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    updateFromClientX(e.clientX);
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (draggingRef.current) updateFromClientX(e.clientX);
  };

  const handlePointerUp = () => {
    draggingRef.current = false;
  };

  const handleWheel = (e: WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? step : -step;
    onChange(Number(Math.min(max, Math.max(min, value + delta)).toFixed(3)));
  };

  const displayText = muted
    ? 'MUTE'
    : formatValue
      ? formatValue(value)
      : `${value > 0 && min < 0 ? '+' : ''}${value.toFixed(1)}${unit}`;

  return (
    <div className="fader-unit" onWheel={handleWheel}>
      <div className="fader-header">
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
          {onToggleMute && (
            <button
              type="button"
              onClick={onToggleMute}
              title="Toggle mute (M)"
              aria-label={muted ? 'Unmute' : 'Mute'}
              style={{ display: 'inline-flex', alignItems: 'center', color: muted ? 'var(--accent)' : 'inherit' }}
            >
              {muted ? <VolumeX size={12} /> : <Volume2 size={12} />}
            </button>
          )}
          <span>{label}</span>
        </span>
        <span className="font-mono" style={{ color: muted ? 'var(--accent)' : 'var(--text-primary)' }}>
          {displayText}
        </span>
      </div>

      <div
        ref={trackRef}
        className="fader-track"
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        title={defaultValue !== undefined ? 'Scroll to adjust · Double-click to reset' : 'Scroll to adjust'}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerUp}
        onDoubleClick={() => {
          if (defaultValue !== undefined) onChange(defaultValue);
        }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowRight' || e.key === 'ArrowUp') {
            onChange(Math.min(max, Number((value + step).toFixed(3))));
          }
          if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') {
            onChange(Math.max(min, Number((value - step).toFixed(3))));
          }
        }}
      >
        <div className="fader-rail">
          <div className="fader-fill" style={{ width: `${(ratio * 100).toFixed(2)}%` }} />
        </div>
        <div className="fader-thumb" style={{ left: `${(ratio * 100).toFixed(2)}%` }} />
      </div>

      {ticks && (
        <div className="fader-ticks">
          {ticks.map((tick) => (
            <span key={tick}>{tick}</span>
          ))}
        </div>
      )}
    </div>
  );
}
