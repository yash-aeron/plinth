import { Heart, Pause, Play, SkipBack, SkipForward, Volume2, VolumeX } from 'lucide-react';
import { useRef, useState, type PointerEvent, type WheelEvent } from 'react';
import { dbToPercent } from '../lib/preferences';
import { SleeveGraphic, type DisplayTrack } from './SleeveArtwork';
import { formatTime } from './WaveformScrubber';

interface PersistentPlayerBarProps {
  track: DisplayTrack;
  coverDataUrl?: string | null;
  isPlaying: boolean;
  isLiked: boolean;
  positionSec: number;
  volumeDb: number;
  muted: boolean;
  studioMode: boolean;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  onSeek: (sec: number) => void;
  onToggleLike: () => void;
  onToggleMute: () => void;
  onChangeVolumeDb: (db: number) => void;
  onOpenNowPlaying: () => void;
}

export function PersistentPlayerBar({
  track,
  coverDataUrl,
  isPlaying,
  isLiked,
  positionSec,
  volumeDb,
  muted,
  studioMode,
  onTogglePlay,
  onPrev,
  onNext,
  onSeek,
  onToggleLike,
  onToggleMute,
  onChangeVolumeDb,
  onOpenNowPlaying,
}: PersistentPlayerBarProps) {
  const barRef = useRef<HTMLDivElement | null>(null);
  const [hoverSec, setHoverSec] = useState<number | null>(null);

  const ratio =
    track.durationSec > 0 ? Math.min(100, Math.max(0, (positionSec / track.durationSec) * 100)) : 0;

  const clientXToSec = (clientX: number): number => {
    const el = barRef.current;
    if (!el || track.durationSec <= 0) return 0;
    const rect = el.getBoundingClientRect();
    const r = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    return r * track.durationSec;
  };

  const handleProgressDown = (e: PointerEvent<HTMLDivElement>) => {
    onSeek(clientXToSec(e.clientX));
  };

  const handleVolumeWheel = (e: WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? 1.5 : -1.5;
    onChangeVolumeDb(Math.max(-48, Math.min(0, Number((volumeDb + delta).toFixed(1)))));
  };

  const volLabel = muted
    ? 'MUTE'
    : studioMode
      ? `${volumeDb.toFixed(1)} dB`
      : `${dbToPercent(volumeDb)}%`;

  return (
    <div className="persistent-player-bar" role="region" aria-label="Now playing controls">
      <div
        ref={barRef}
        className="ppb-progress"
        onPointerDown={handleProgressDown}
        onPointerMove={(e) => setHoverSec(clientXToSec(e.clientX))}
        onPointerLeave={() => setHoverSec(null)}
        title={hoverSec !== null ? `Jump to ${formatTime(hoverSec)}` : 'Click to seek'}
      >
        <div className="ppb-progress-fill" style={{ width: `${ratio.toFixed(2)}%` }} />
      </div>

      <div className="ppb-inner">
        <div className="ppb-track">
          <button
            type="button"
            className="ppb-art"
            onClick={onOpenNowPlaying}
            aria-label="Open Now Playing"
          >
            <SleeveGraphic track={track} coverDataUrl={coverDataUrl} />
          </button>
          <button
            type="button"
            className="ppb-meta"
            onClick={onOpenNowPlaying}
            title="Open Now Playing"
          >
            <span className="ppb-title">{track.title}</span>
            <span className="ppb-artist">
              {track.artist}
              <span className="ppb-time">
                {' '}· {formatTime(positionSec)} / {formatTime(track.durationSec)}
              </span>
            </span>
          </button>
          <button
            type="button"
            className={`win-btn ${isLiked ? 'is-liked' : ''}`}
            onClick={onToggleLike}
            title={isLiked ? 'Remove from Liked (L)' : 'Save to Liked (L)'}
            aria-label={isLiked ? 'Unlike song' : 'Like song'}
            aria-pressed={isLiked}
          >
            <Heart size={14} fill={isLiked ? 'currentColor' : 'none'} />
          </button>
        </div>

        <div className="ppb-transport">
          <button type="button" className="win-btn" onClick={onPrev} aria-label="Previous song">
            <SkipBack size={14} />
          </button>
          <button
            type="button"
            className={`mech-btn is-primary ${isPlaying ? 'is-playing' : ''}`}
            style={{ height: 32, minWidth: 36, padding: '0 10px' }}
            onClick={onTogglePlay}
            aria-label={isPlaying ? 'Pause' : 'Play'}
          >
            {isPlaying ? <Pause size={14} /> : <Play size={14} />}
          </button>
          <button type="button" className="win-btn" onClick={onNext} aria-label="Next song">
            <SkipForward size={14} />
          </button>
        </div>

        <div className="ppb-volume" onWheel={handleVolumeWheel} title="Scroll to adjust volume">
          <button
            type="button"
            className="win-btn"
            onClick={onToggleMute}
            aria-label={muted ? 'Unmute' : 'Mute'}
          >
            {muted ? <VolumeX size={14} color="var(--accent)" /> : <Volume2 size={14} />}
          </button>
          <input
            type="range"
            min={-48}
            max={0}
            step={0.5}
            value={muted ? -48 : volumeDb}
            onChange={(e) => onChangeVolumeDb(Number(e.target.value))}
            onDoubleClick={() => onChangeVolumeDb(-6)}
            aria-label="Volume"
            className="ppb-volume-slider"
          />
          <span className="font-mono ppb-volume-val">{volLabel}</span>
        </div>
      </div>
    </div>
  );
}
