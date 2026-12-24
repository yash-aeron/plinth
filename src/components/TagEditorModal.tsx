import { ImagePlus, Save, Search, Sparkles, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import {
  pickCoverImage,
  searchOnlineMetadata,
  type OnlineMetadataMatch,
  type TrackTagUpdate,
} from '../lib/tauriBridge';
import type { DisplayTrack } from './SleeveArtwork';

interface TagEditorModalProps {
  track: DisplayTrack | null;
  studioMode?: boolean;
  initialComment?: string | null;
  onClose: () => void;
  onSave: (trackId: string, patch: TrackTagUpdate) => Promise<void>;
  onApplyOnlineMatch?: (trackId: string, match: OnlineMetadataMatch) => Promise<void>;
}

export function TagEditorModal({
  track,
  studioMode = false,
  initialComment,
  onClose,
  onSave,
  onApplyOnlineMatch,
}: TagEditorModalProps) {
  const [title, setTitle] = useState('');
  const [artist, setArtist] = useState('');
  const [album, setAlbum] = useState('');
  const [albumArtist, setAlbumArtist] = useState('');
  const [trackNumber, setTrackNumber] = useState('');
  const [year, setYear] = useState('');
  const [genre, setGenre] = useState('');
  const [composer, setComposer] = useState('');
  const [bpm, setBpm] = useState('');
  const [comment, setComment] = useState('');
  const [coverImagePath, setCoverImagePath] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [lookupQuery, setLookupQuery] = useState('');
  const [searchingOnline, setSearchingOnline] = useState(false);
  const [applyingMatchIdx, setApplyingMatchIdx] = useState<number | null>(null);
  const [onlineMatches, setOnlineMatches] = useState<OnlineMetadataMatch[]>([]);
  const [lookupNote, setLookupNote] = useState<string | null>(null);

  const commentDirtyRef = useRef(false);

  useEffect(() => {
    if (!track) return;
    commentDirtyRef.current = false;
    setTitle(track.title);
    setArtist(track.artist);
    setAlbum(track.album);
    setAlbumArtist(track.artist);
    setTrackNumber(track.trackNumber ? String(track.trackNumber) : '');
    setYear(track.year ? String(track.year) : '');
    setGenre(track.genre || '');
    setComposer('');
    setBpm(track.bpm ? String(track.bpm) : '');
    setComment(initialComment ?? '');
    setCoverImagePath(null);
    setError(null);

    const artistPart =
      track.artist && !/^unknown artist$/i.test(track.artist.trim()) ? `${track.artist.trim()} ` : '';
    setLookupQuery(`${artistPart}${track.title}`.trim());
    setOnlineMatches([]);
    setLookupNote(null);
    setApplyingMatchIdx(null);
  }, [track]);

  useEffect(() => {
    if (!track || commentDirtyRef.current) return;
    setComment(initialComment ?? '');
  }, [track, initialComment]);

  useEffect(() => {
    if (!track) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [track, onClose]);

  if (!track) return null;

  const handleLookupOnline = async () => {
    const q = lookupQuery.trim();
    if (!q) return;
    setSearchingOnline(true);
    setLookupNote(null);
    setError(null);
    try {
      const results = await searchOnlineMetadata(q);
      setOnlineMatches(results.slice(0, 5));
      if (results.length === 0) {
        setLookupNote(`No matches found online for "${q}". Try shortening the query.`);
      }
    } catch (err) {
      setLookupNote(err instanceof Error ? err.message : String(err));
    } finally {
      setSearchingOnline(false);
    }
  };

  const handleApplyCandidate = async (match: OnlineMetadataMatch, idx: number) => {
    if (onApplyOnlineMatch) {
      setApplyingMatchIdx(idx);
      setError(null);
      try {
        await onApplyOnlineMatch(track.id, match);
        onClose();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setApplyingMatchIdx(null);
      }
      return;
    }
    setTitle(match.title);
    setArtist(match.artist);
    setAlbum(match.album);
    setAlbumArtist(match.albumArtist ?? match.artist);
    setTrackNumber(match.trackNumber ? String(match.trackNumber) : '');
    setYear(match.year ? String(match.year) : '');
    setGenre(match.genre ?? '');
  };

  const handleSubmit = async () => {
    setSaving(true);
    setError(null);
    try {
      const parseOptionalUint = (raw: string, max: number): number | null => {
        const trimmed = raw.trim();
        if (!trimmed) return null;
        const num = Number(trimmed);
        if (!Number.isFinite(num) || num < 0) return null;
        return Math.min(max, Math.round(num));
      };
      await onSave(track.id, {
        title: title.trim() || track.title,
        artist: artist.trim() || track.artist,
        album: album.trim() || track.album,
        albumArtist: albumArtist.trim() || null,
        trackNumber: parseOptionalUint(trackNumber, 65535),
        discNumber: null,
        year: parseOptionalUint(year, 9999),
        genre: genre.trim() || null,
        composer: composer.trim() || null,
        bpm: parseOptionalUint(bpm, 999),
        comment: comment.trim() || null,
        coverImagePath,
      });
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const inputStyle = {
    width: '100%',
    height: 32,
    padding: '0 10px',
    border: '1px solid var(--border-strong)',
    background: 'var(--bg-elevated)',
    fontSize: 13,
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Edit Track Metadata"
      style={{
        position: 'fixed',
        inset: 0,
        zIndex: 60,
        background: 'rgba(15, 14, 12, 0.56)',
        display: 'grid',
        placeItems: 'center',
        padding: 20,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(620px, 100%)',
          maxHeight: '90vh',
          overflowY: 'auto',
          background: 'var(--bg-canvas)',
          border: '1px solid var(--border-strong)',
          padding: 24,
          display: 'flex',
          flexDirection: 'column',
          gap: 16,
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            paddingBottom: 12,
            borderBottom: '1px solid var(--border-hairline)',
          }}
        >
          <div>
            {studioMode && (
              <div className="track-kicker">
                <span>LOFTY METADATA WRITER / ON-DISK TAGS</span>
              </div>
            )}
            <h2 className="font-editorial" style={{ margin: studioMode ? '4px 0 0' : 0, fontSize: 26, fontWeight: 400 }}>
              {studioMode ? 'Edit Sleeve Tags' : 'Edit Song Info'}
            </h2>
          </div>
          <button type="button" className="win-btn" onClick={onClose} aria-label="Close tag editor">
            <X size={15} />
          </button>
        </div>

        <div
          style={{
            border: '1px solid var(--border-hairline)',
            background: 'var(--bg-recessed)',
            padding: 12,
            display: 'flex',
            flexDirection: 'column',
            gap: 10,
          }}
        >
          <div className="signal-label-row">
            <span>{studioMode ? 'Online Metadata & Cover Lookup' : 'Find Info & Cover Online'}</span>
            {studioMode && <span>ITUNES / MUSICBRAINZ</span>}
          </div>
          <div style={{ display: 'flex', gap: 8 }}>
            <input
              style={{ ...inputStyle, flex: 1 }}
              value={lookupQuery}
              onChange={(e) => setLookupQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  void handleLookupOnline();
                }
              }}
              placeholder="Song title & artist (e.g. Soft and Wet)"
              aria-label="Search online metadata"
            />
            <button
              type="button"
              className="hardware-pill is-active"
              style={{ height: 32, padding: '0 12px', flexShrink: 0 }}
              disabled={searchingOnline}
              onClick={() => void handleLookupOnline()}
            >
              <Search size={11} />
              <span>{searchingOnline ? 'SEARCHING...' : 'FETCH ONLINE'}</span>
            </button>
          </div>

          {lookupNote && (
            <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
              {lookupNote}
            </div>
          )}

          {onlineMatches.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              {onlineMatches.map((m, idx) => (
                <div key={`${m.source}-${m.title}-${m.album}-${idx}`} className="online-match-row">
                  {m.artworkUrl ? (
                    <img
                      src={m.artworkUrl}
                      alt=""
                      style={{ width: 42, height: 42, objectFit: 'cover', border: '1px solid var(--border-hairline)' }}
                    />
                  ) : (
                    <div
                      style={{
                        width: 42,
                        height: 42,
                        border: '1px solid var(--border-hairline)',
                        display: 'grid',
                        placeItems: 'center',
                        fontSize: 9,
                      }}
                      className="font-mono"
                    >
                      NO ART
                    </div>
                  )}
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 500, fontSize: 13, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {m.title}
                    </div>
                    <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {m.artist} · {m.album}
                      {m.year ? ` (${m.year})` : ''}
                      {m.genre ? ` · ${m.genre}` : ''}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="hardware-pill"
                    disabled={applyingMatchIdx !== null}
                    onClick={() => void handleApplyCandidate(m, idx)}
                  >
                    <Sparkles size={11} />
                    <span>
                      {applyingMatchIdx === idx
                        ? studioMode
                          ? 'EMBEDDING...'
                          : 'SAVING...'
                        : studioMode
                          ? 'APPLY & EMBED'
                          : 'APPLY'}
                    </span>
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
          <label style={{ gridColumn: '1 / -1' }}>
            <span className="tech-spec-label">Title</span>
            <input style={inputStyle} value={title} onChange={(e) => setTitle(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Artist</span>
            <input style={inputStyle} value={artist} onChange={(e) => setArtist(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Album</span>
            <input style={inputStyle} value={album} onChange={(e) => setAlbum(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Album Artist</span>
            <input style={inputStyle} value={albumArtist} onChange={(e) => setAlbumArtist(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Genre</span>
            <input style={inputStyle} value={genre} onChange={(e) => setGenre(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Track #</span>
            <input style={inputStyle} type="number" value={trackNumber} onChange={(e) => setTrackNumber(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Year</span>
            <input style={inputStyle} type="number" value={year} onChange={(e) => setYear(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">Composer</span>
            <input style={inputStyle} value={composer} onChange={(e) => setComposer(e.target.value)} />
          </label>
          <label>
            <span className="tech-spec-label">BPM</span>
            <input style={inputStyle} type="number" value={bpm} onChange={(e) => setBpm(e.target.value)} />
          </label>
          <label style={{ gridColumn: '1 / -1' }}>
            <span className="tech-spec-label">Liner Notes / Comment</span>
            <input
              style={inputStyle}
              value={comment}
              onChange={(e) => {
                commentDirtyRef.current = true;
                setComment(e.target.value);
              }}
            />
          </label>
        </div>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          <button
            type="button"
            className="hardware-pill"
            onClick={() => void pickCoverImage().then((p) => p && setCoverImagePath(p))}
          >
            <ImagePlus size={12} />
            <span>{coverImagePath ? coverImagePath.split(/[\\/]/).pop() : 'Replace Cover Art...'}</span>
          </button>

          <div style={{ display: 'flex', gap: 8 }}>
            <button type="button" className="mech-btn" onClick={onClose}>
              CANCEL
            </button>
            <button
              type="button"
              className="mech-btn is-primary"
              disabled={saving}
              onClick={() => void handleSubmit()}
            >
              <Save size={13} />
              <span>{saving ? 'SAVING...' : studioMode ? 'WRITE TAGS' : 'SAVE'}</span>
            </button>
          </div>
        </div>

        {error && (
          <div className="font-mono" style={{ fontSize: 11, color: 'var(--accent)' }}>
            {error}
          </div>
        )}
      </div>
    </div>
  );
}
