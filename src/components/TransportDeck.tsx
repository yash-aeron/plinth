import { Pause, Play, Repeat, Shuffle, SkipBack, SkipForward } from 'lucide-react';

interface TransportDeckProps {
  isPlaying: boolean;
  shuffle: boolean;
  repeatOne: boolean;
  abState: 'off' | 'a-set' | 'active';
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
  repeatOne,
  abState,
  onTogglePlay,
  onPrev,
  onNext,
  onToggleShuffle,
  onToggleRepeat,
  onCycleAbLoop,
}: TransportDeckProps) {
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
        title="Previous track (P)"
        aria-label="Previous track"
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
        title="Next track (N)"
        aria-label="Next track"
      >
        <SkipForward size={15} />
      </button>

      <button
        type="button"
        className={`mech-btn ${repeatOne ? 'is-engaged' : ''}`}
        onClick={onToggleRepeat}
        title="Repeat track"
        aria-pressed={repeatOne}
      >
        <Repeat size={14} />
      </button>

      <button
        type="button"
        className={`mech-btn ${abState !== 'off' ? 'is-engaged' : ''}`}
        onClick={onCycleAbLoop}
        title="Cycle A-B loop repeat"
      >
        <span>{abState === 'off' ? 'A–B' : abState === 'a-set' ? 'A→' : 'A↔B'}</span>
      </button>
    </div>
  );
}
