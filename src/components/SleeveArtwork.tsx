import { useRef, useState, type PointerEvent } from 'react';
import type { MockTrack } from '../data/mockCatalog';

export interface DisplayTrack {
  id: string;
  catalogNo: string;
  trackNumber: number;
  title: string;
  artist: string;
  album: string;
  year: number | null;
  genre: string;
  durationSec: number;
  codec: string;
  sampleRateHz: number;
  bitDepth: number | null;
  bitrateKbps: number;
  lossless: boolean;
  bpm: number | null;
  replayGainDb: number;
  sleeveTint: string;
  sleeveVariant: MockTrack['sleeveVariant'];
  linerNotes: string;
  waveform: number[];
  lyrics: MockTrack['lyrics'];
  coverHash?: string | null;
  addedAtUnix?: number;
}

interface SleeveArtworkProps {
  track: DisplayTrack;
  coverDataUrl?: string | null;
  onSwipeNext: () => void;
  onSwipePrev: () => void;
  compact?: boolean;
  showStamp?: boolean;
}

export function SleeveGraphic({
  track,
  coverDataUrl,
}: {
  track: DisplayTrack;
  coverDataUrl?: string | null;
}) {
  if (coverDataUrl) {
    return (
      <img
        src={coverDataUrl}
        alt={`${track.album} by ${track.artist} sleeve artwork`}
        draggable={false}
        style={{
          display: 'block',
          width: '100%',
          height: '100%',
          objectFit: 'cover',
        }}
      />
    );
  }

  const accent = track.sleeveTint;
  return (
    <svg
      viewBox="0 0 400 400"
      width="100%"
      height="100%"
      role="img"
      aria-label={`${track.album} by ${track.artist} sleeve artwork`}
      style={{ display: 'block' }}
    >
      <rect width="400" height="400" fill="var(--bg-recessed)" />
      <rect x="0" y="0" width="400" height="400" fill={accent} fillOpacity="0.16" />

      <line x1="28" y1="28" x2="372" y2="28" stroke="var(--text-primary)" strokeOpacity="0.22" strokeWidth="1" />
      <line x1="28" y1="372" x2="372" y2="372" stroke="var(--text-primary)" strokeOpacity="0.22" strokeWidth="1" />

      {track.sleeveVariant === 'monolith' && (
        <>
          <rect x="92" y="76" width="216" height="220" fill={accent} fillOpacity="0.45" />
          <rect x="118" y="102" width="164" height="168" fill="none" stroke="var(--text-primary)" strokeOpacity="0.48" strokeWidth="1" />
          <circle cx="200" cy="186" r="36" fill="var(--accent)" fillOpacity="0.88" />
        </>
      )}

      {track.sleeveVariant === 'concentric' && (
        <>
          <circle cx="200" cy="190" r="118" fill="none" stroke="var(--text-primary)" strokeOpacity="0.25" strokeWidth="1" />
          <circle cx="200" cy="190" r="88" fill="none" stroke={accent} strokeOpacity="0.72" strokeWidth="14" />
          <circle cx="200" cy="190" r="52" fill="none" stroke="var(--text-primary)" strokeOpacity="0.4" strokeWidth="1" />
          <circle cx="200" cy="190" r="9" fill="var(--accent)" />
        </>
      )}

      {track.sleeveVariant === 'meridian' && (
        <>
          <rect x="64" y="96" width="272" height="184" fill={accent} fillOpacity="0.24" />
          <line x1="64" y1="188" x2="336" y2="188" stroke="var(--text-primary)" strokeOpacity="0.55" strokeWidth="1.2" />
          <circle cx="200" cy="188" r="74" fill="none" stroke="var(--text-primary)" strokeOpacity="0.45" strokeWidth="1" />
          <rect x="184" y="172" width="32" height="32" fill="var(--accent)" />
        </>
      )}

      {track.sleeveVariant === 'grid' && (
        <>
          {[110, 155, 200, 245, 290].map((pos) => (
            <line
              key={`v-${pos}`}
              x1={pos}
              y1="78"
              x2={pos}
              y2="278"
              stroke="var(--text-primary)"
              strokeOpacity="0.18"
              strokeWidth="1"
            />
          ))}
          {[100, 145, 190, 235].map((pos) => (
            <line
              key={`h-${pos}`}
              x1="82"
              y1={pos}
              x2="318"
              y2={pos}
              stroke="var(--text-primary)"
              strokeOpacity="0.18"
              strokeWidth="1"
            />
          ))}
          <circle cx="245" cy="145" r="28" fill={accent} fillOpacity="0.78" />
          <circle cx="155" cy="235" r="12" fill="var(--accent)" />
        </>
      )}

      <text
        x="28"
        y="334"
        fill="var(--text-primary)"
        fontSize="13"
        fontFamily="var(--font-mono)"
        letterSpacing="2"
      >
        {track.artist.toUpperCase()}
      </text>
      <text
        x="28"
        y="356"
        fill="var(--text-secondary)"
        fontSize="11"
        fontFamily="var(--font-mono)"
        letterSpacing="1"
      >
        {track.album.toUpperCase()}
        {track.year ? ` · ${track.year}` : ''}
      </text>
    </svg>
  );
}

export function SleeveArtwork({
  track,
  coverDataUrl,
  onSwipeNext,
  onSwipePrev,
  compact = false,
  showStamp = true,
}: SleeveArtworkProps) {
  const startXRef = useRef<number | null>(null);
  const [dragOffset, setDragOffset] = useState(0);

  const handlePointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (compact) return;
    startXRef.current = e.clientX;
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (startXRef.current === null) return;
    const delta = e.clientX - startXRef.current;
    setDragOffset(Math.max(-56, Math.min(56, delta * 0.45)));
  };

  const handlePointerUp = (e: PointerEvent<HTMLDivElement>) => {
    if (startXRef.current === null) return;
    const delta = e.clientX - startXRef.current;
    startXRef.current = null;
    setDragOffset(0);
    if (delta < -48) onSwipeNext();
    else if (delta > 48) onSwipePrev();
  };

  return (
    <div
      className="sleeve-frame"
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={() => {
        startXRef.current = null;
        setDragOffset(0);
      }}
      style={{
        transform: dragOffset ? `translateX(${dragOffset}px)` : undefined,
        transition: dragOffset === 0 ? 'transform 180ms ease-out' : undefined,
      }}
      title="Swipe left or right to change track"
    >
      <div className="sleeve-inner">
        <SleeveGraphic track={track} coverDataUrl={coverDataUrl} />
      </div>
      {!compact && showStamp && <span className="sleeve-stamp">{track.codec}</span>}
    </div>
  );
}
