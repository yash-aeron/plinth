import { useRef, useState, type PointerEvent } from 'react';

interface WaveformScrubberProps {
  peaks: number[];
  positionSec: number;
  durationSec: number;
  onSeek: (nextSec: number) => void;
  loopRange: [number, number] | null;
  statusLabel?: string;
}

export function formatTime(seconds: number): string {
  const clamped = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

export function WaveformScrubber({
  peaks,
  positionSec,
  durationSec,
  onSeek,
  loopRange,
  statusLabel,
}: WaveformScrubberProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [hoverSec, setHoverSec] = useState<number | null>(null);
  const draggingRef = useRef(false);

  const progressRatio = durationSec > 0 ? Math.min(1, Math.max(0, positionSec / durationSec)) : 0;

  const clientXToSeconds = (clientX: number): number => {
    const el = containerRef.current;
    if (!el || durationSec <= 0) return 0;
    const rect = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    return ratio * durationSec;
  };

  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    draggingRef.current = true;
    e.currentTarget.setPointerCapture(e.pointerId);
    onSeek(clientXToSeconds(e.clientX));
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const sec = clientXToSeconds(e.clientX);
    setHoverSec(sec);
    if (draggingRef.current) {
      onSeek(sec);
    }
  };

  const handlePointerUp = () => {
    draggingRef.current = false;
  };

  return (
    <div className="waveform-wrap">
      <div
        ref={containerRef}
        className="waveform-bars"
        role="slider"
        tabIndex={0}
        aria-label="Track waveform scrubber"
        aria-valuemin={0}
        aria-valuemax={durationSec}
        aria-valuenow={Math.floor(positionSec)}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={() => {
          draggingRef.current = false;
          setHoverSec(null);
        }}
        onPointerLeave={() => {
          setHoverSec(null);
        }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowRight') onSeek(Math.min(durationSec, positionSec + 5));
          if (e.key === 'ArrowLeft') onSeek(Math.max(0, positionSec - 5));
        }}
      >
        {peaks.map((peak, idx) => {
          const barRatio = (idx + 0.5) / peaks.length;
          const barSec = barRatio * durationSec;
          const isPlayed = barRatio <= progressRatio;
          const isInLoop =
            loopRange !== null && barSec >= loopRange[0] && barSec <= loopRange[1];

          return (
            <span
              key={idx}
              className={`waveform-bar ${isPlayed ? 'is-played' : ''} ${
                isInLoop ? 'is-in-loop' : ''
              }`}
              style={{ height: `${Math.round(peak * 100)}%` }}
            />
          );
        })}
        <span
          className="waveform-playhead"
          style={{ left: `${(progressRatio * 100).toFixed(3)}%` }}
          aria-hidden="true"
        />
      </div>

      <div className="waveform-times">
        <span>{formatTime(positionSec)}</span>
        <span>
          {hoverSec !== null
            ? `CUE ${formatTime(hoverSec)}`
            : loopRange
              ? `A–B ${formatTime(loopRange[0])} → ${formatTime(loopRange[1])}`
              : (statusLabel ?? '')}
        </span>
        <span>−{formatTime(Math.max(0, durationSec - positionSec))}</span>
      </div>
    </div>
  );
}
