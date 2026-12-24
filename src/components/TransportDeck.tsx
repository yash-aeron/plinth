import { Pause, Play, Repeat, Repeat1, Shuffle, SkipBack, SkipForward } from 'lucide-react';
import type { RepeatMode } from '../lib/tauriBridge';

interface TransportDeckProps {
  isPlaying: boolean;
  shuffle: boolean;
  repeatMode: RepeatMode;
  abState: 'off' | 'a-set' | 'active';
  showAbLoop: boolean;
  onTogglePlay: () => void;
  onPrev: () => void;
  onNext: () => void;
  onToggleShuffle: () => void;
  onToggleRepeat: () => void;
  onCycleAbLoop: () => void;
}

export function TransportDeck({
  isPlaying,
  shuffle,
  repeatMode,
  abState,
  showAbLoop,
  onTogglePlay,
  onPrev,
  onNext,
  onToggleShuffle,
  onToggleRepeat,
  onCycleAbLoop,
}: TransportDeckProps) {
  const repeatLabel =
    repeatMode === 'off'
      ? 'Repeat: Off'
      : repeatMode === 'all'
        ? 'Repeat: All'
        : 'Repeat: One';

  return (
    <div className="transport-group" role="group" aria-label="Playback transport">
      <button
        type="button"
        className={`mech-btn ${shuffle ? 'is-engaged' : ''}`}
        onClick={onToggleShuffle}
        title="Shuffle queue"
        aria-pressed={shuffle}
      >
        <Shuffle size={14} />
      </button>

      <button
        type="button"
        className="mech-btn"
        onClick={onPrev}
        title="Previous song (Shift+← or P)"
        aria-label="Previous song"
      >
        <SkipBack size={15} />
      </button>

      <button
        type="button"
        className={`mech-btn is-primary ${isPlaying ? 'is-playing' : ''}`}
        onClick={onTogglePlay}
        title="Play / Pause (Space)"
        aria-label={isPlaying ? 'Pause' : 'Play'}
      >
        {isPlaying ? <Pause size={15} /> : <Play size={15} />}
        <span>{isPlaying ? 'PAUSE' : 'PLAY'}</span>
      </button>

      <button
        type="button"
        className="mech-btn"
        onClick={onNext}
        title="Next song (Shift+→ or N)"
        aria-label="Next song"
      >
        <SkipForward size={15} />
      </button>

      <button
        type="button"
        className={`mech-btn ${repeatMode !== 'off' ? 'is-engaged' : ''}`}
        onClick={onToggleRepeat}
        title={repeatLabel}
        aria-label={repeatLabel}
        aria-pressed={repeatMode !== 'off'}
      >
        {repeatMode === 'one' ? <Repeat1 size={14} /> : <Repeat size={14} />}
      </button>

      {(showAbLoop || abState !== 'off') && (
        <button
          type="button"
          className={`mech-btn ${abState !== 'off' ? 'is-engaged' : ''}`}
          onClick={onCycleAbLoop}
          title="Cycle A-B loop repeat"
        >
          <span>{abState === 'off' ? 'A–B' : abState === 'a-set' ? 'A→' : 'A↔B'}</span>
        </button>
      )}
    </div>
  );
}
