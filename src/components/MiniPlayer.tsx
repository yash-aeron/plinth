import { Maximize2, Pause, Play, SkipBack, SkipForward } from 'lucide-react';
import { SleeveGraphic, type DisplayTrack } from './SleeveArtwork';
import { formatTime } from './WaveformScrubber';

interface MiniPlayerProps {
  track: DisplayTrack;
  coverDataUrl?: string | null;
  isPlaying: boolean;
  positionSec: number;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  onExpand: () => void;
}

export function MiniPlayer({
  track,
  coverDataUrl,
  isPlaying,
  positionSec,
  onTogglePlay,
  onPrev,
  onNext,
  onExpand,
}: MiniPlayerProps) {
  const ratio =
    track.durationSec > 0
      ? Math.min(100, Math.max(0, (positionSec / track.durationSec) * 100))
      : 0;

  return (
    <div className="mini-deck">
      <div
        style={{
          width: 76,
          height: 76,
          border: '1px solid var(--border-strong)',
          padding: 4,
          background: 'var(--bg-recessed)',
        }}
      >
        <SleeveGraphic track={track} coverDataUrl={coverDataUrl} />
      </div>

      <div style={{ minWidth: 0, display: 'flex', flexDirection: 'column', gap: 6 }}>
        <div
          className="font-editorial"
          style={{
            fontSize: 18,
            whiteSpace: 'nowrap',
            overflow: 'hidden',
            textOverflow: 'ellipsis',
          }}
        >
          {track.title}
        </div>
        <div
          className="font-mono"
          style={{ fontSize: 10, color: 'var(--text-secondary)', letterSpacing: '0.06em' }}
        >
          {track.artist.toUpperCase()} · {track.codec} · {formatTime(positionSec)} /{' '}
          {formatTime(track.durationSec)}
        </div>
        <div style={{ height: 2, background: 'var(--border-hairline)', position: 'relative' }}>
          <div style={{ height: '100%', width: `${ratio.toFixed(2)}%`, background: 'var(--accent)' }} />
        </div>
      </div>

      <div className="transport-group">
        <button type="button" className="mech-btn" onClick={onPrev} aria-label="Previous track">
          <SkipBack size={13} />
        </button>
        <button
          type="button"
          className={`mech-btn is-primary ${isPlaying ? 'is-playing' : ''}`}
          style={{ minWidth: 42 }}
          onClick={onTogglePlay}
          aria-label={isPlaying ? 'Pause' : 'Play'}
        >
          {isPlaying ? <Pause size={14} /> : <Play size={14} />}
        </button>
        <button type="button" className="mech-btn" onClick={onNext} aria-label="Next track">
          <SkipForward size={13} />
        </button>
        <button type="button" className="mech-btn" onClick={onExpand} title="Restore full deck">
          <Maximize2 size={13} />
        </button>
      </div>
    </div>
  );
}
