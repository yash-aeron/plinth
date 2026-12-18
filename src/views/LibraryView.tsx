import {
  ChevronLeft,
  Disc3,
  FolderOpen,
  FolderPlus,
  ListPlus,
  Music,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
  Trash2,
  Upload,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { DisplayTrack } from '../components/SleeveArtwork';
import { formatTime } from '../components/WaveformScrubber';
import type {
  AlbumSummary,
  ArtistSummary,
  FolderSummary,
  ImportStatusPayload,
  PlaylistDetail,
  ScanProgressPayload,
  SmartField,
  SmartOp,
  SmartPlaylistSpec,
  SmartRule,
} from '../lib/tauriBridge';

type LibraryTab = 'tracks' | 'albums' | 'artists' | 'folders' | 'playlists';

interface LibraryViewProps {
  isTauri: boolean;
  tracks: DisplayTrack[];
  albums: AlbumSummary[];
  artists: ArtistSummary[];
  folderSummaries: FolderSummary[];
  watchedFolders: string[];
  playlists: PlaylistDetail[];
  selectedFolder: string | null;
  folderTracks: DisplayTrack[];
  selectedPlaylist: PlaylistDetail | null;
  playlistTracks: DisplayTrack[];
  scanProgress: ScanProgressPayload | null;
  scanning: boolean;
  importing: boolean;
  importStatus: ImportStatusPayload | null;
  importNotice: string | null;
  autoEnrich: boolean;
  enrichingTrackId: string | null;
  currentTrackId: string;
  onSearch: (query: string) => void;
  onPlayTrack: (trackId: string) => void;
  onQueuePlayNext: (trackId: string) => void;
  onQueueAdd: (trackId: string) => void;
  onEditTrackTags: (track: DisplayTrack) => void;
  onAutoEnrichTrack: (trackId: string) => void;
  onImportFiles: () => void;
  onAddFolders: () => void;
  onQuickImportMusicDir: () => void;
  onToggleAutoEnrich: () => void;
  onRemoveFolder: (folder: string) => void;
  onRescan: () => void;
  onSeedDemo: () => void;
  onOpenFolder: (folder: string | null) => void;
  onOpenPlaylist: (playlist: PlaylistDetail | null) => void;
  onCreateSmartPlaylist: (name: string, spec: SmartPlaylistSpec) => Promise<void>;
  onDeletePlaylist: (playlistId: string) => Promise<void>;
}

const SMART_FIELDS: { value: SmartField; label: string }[] = [
  { value: 'codec', label: 'Codec' },
  { value: 'lossless', label: 'Lossless' },
  { value: 'sampleRateHz', label: 'Sample Rate (Hz)' },
  { value: 'bitrateKbps', label: 'Bitrate (kbps)' },
  { value: 'genre', label: 'Genre' },
  { value: 'artist', label: 'Artist' },
  { value: 'year', label: 'Year' },
  { value: 'addedWithinDays', label: 'Added Within Days' },
  { value: 'playCount', label: 'Play Count' },
];

const SMART_OPS: { value: SmartOp; label: string }[] = [
  { value: 'equals', label: 'is' },
  { value: 'notEquals', label: 'is not' },
  { value: 'contains', label: 'contains' },
  { value: 'atLeast', label: '>=' },
  { value: 'atMost', label: '<=' },
  { value: 'greaterThan', label: '>' },
  { value: 'lessThan', label: '<' },
];

export function LibraryView({
  isTauri,
  tracks,
  albums,
  artists,
  folderSummaries,
  watchedFolders,
  playlists,
  selectedFolder,
  folderTracks,
  selectedPlaylist,
  playlistTracks,
  scanProgress,
  scanning,
  importing,
  importStatus,
  importNotice,
  autoEnrich,
  enrichingTrackId,
  currentTrackId,
  onSearch,
  onPlayTrack,
  onQueuePlayNext,
  onQueueAdd,
  onEditTrackTags,
  onAutoEnrichTrack,
  onImportFiles,
  onAddFolders,
  onQuickImportMusicDir,
  onToggleAutoEnrich,
  onRemoveFolder,
  onRescan,
  onSeedDemo,
  onOpenFolder,
  onOpenPlaylist,
  onCreateSmartPlaylist,
  onDeletePlaylist,
}: LibraryViewProps) {
  const [tab, setTab] = useState<LibraryTab>('tracks');
  const [query, setQuery] = useState('');
  const [builderOpen, setBuilderOpen] = useState(false);
  const [newSmartName, setNewSmartName] = useState('');
  const [matchAll, setMatchAll] = useState(true);
  const [rules, setRules] = useState<SmartRule[]>([
    { field: 'codec', op: 'equals', value: 'FLAC' },
  ]);

  const didMountSearchRef = useRef(false);
  useEffect(() => {
    if (!didMountSearchRef.current) {
      didMountSearchRef.current = true;
      return;
    }
    const timer = window.setTimeout(() => {
      onSearch(query);
    }, 120);
    return () => window.clearTimeout(timer);
  }, [query, onSearch]);

  const renderTrackTable = (list: DisplayTrack[]) => (
    <div style={{ overflowX: 'auto' }}>
      <table className="editorial-table">
        <thead>
          <tr>
            <th style={{ width: 48 }}>#</th>
            <th>Title</th>
            <th>Album</th>
            <th>Format</th>
            <th>Sample Rate</th>
            <th style={{ textAlign: 'right' }}>Time</th>
            <th style={{ textAlign: 'right', width: 120 }}>Actions</th>
          </tr>
        </thead>
        <tbody>
          {list.map((track, idx) => {
            const isPlaying = track.id === currentTrackId;
            return (
              <tr
                key={track.id}
                className={isPlaying ? 'is-playing' : ''}
                onClick={() => onPlayTrack(track.id)}
                style={{ cursor: 'pointer' }}
              >
                <td
                  className="font-mono"
                  style={{ fontSize: 11, color: isPlaying ? 'var(--accent)' : 'var(--text-tertiary)' }}
                >
                  {String(idx + 1).padStart(2, '0')}
                </td>
                <td>
                  <div style={{ fontWeight: 500 }}>{track.title}</div>
                  <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                    {track.artist}
                    {track.year ? ` · ${track.year}` : ''}
                  </div>
                </td>
                <td className="font-editorial" style={{ fontSize: 16 }}>
                  {track.album}
                </td>
                <td className="font-mono" style={{ fontSize: 11 }}>
                  {track.codec} {track.bitDepth ? `${track.bitDepth}b` : `${track.bitrateKbps}k`}
                </td>
                <td className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                  {(track.sampleRateHz / 1000).toFixed(1)} kHz
                </td>
                <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                  {formatTime(track.durationSec)}
                </td>
                <td style={{ textAlign: 'right' }} onClick={(e) => e.stopPropagation()}>
                  <div style={{ display: 'inline-flex', gap: 4 }}>
                    <button
                      type="button"
                      className="win-btn"
                      title="Play next"
                      onClick={() => onQueuePlayNext(track.id)}
                      aria-label={`Play ${track.title} next`}
                    >
                      <Play size={11} />
                    </button>
                    <button
                      type="button"
                      className="win-btn"
                      title="Add to queue"
                      onClick={() => onQueueAdd(track.id)}
                      aria-label={`Add ${track.title} to queue`}
                    >
                      <ListPlus size={12} />
                    </button>
                    {isTauri && (
                      <>
                        <button
                          type="button"
                          className={`win-btn ${enrichingTrackId === track.id ? 'is-active' : ''}`}
                          title="Auto-fetch online cover & tags"
                          disabled={enrichingTrackId !== null}
                          onClick={() => onAutoEnrichTrack(track.id)}
                          aria-label={`Fetch online metadata for ${track.title}`}
                        >
                          <Sparkles size={11} />
                        </button>
                        <button
                          type="button"
                          className="win-btn"
                          title="Edit tags"
                          onClick={() => onEditTrackTags(track)}
                          aria-label={`Edit tags for ${track.title}`}
                        >
                          <Pencil size={11} />
                        </button>
                      </>
                    )}
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );

  return (
    <section className="editorial-page" aria-label="Local Library">
      <div className="page-masthead">
        <div>
          <div className="track-kicker" style={{ marginBottom: 6 }}>
            <span>
              {isTauri
                ? `SQLITE + FTS5 INDEX / ${tracks.length} TRACKS`
                : 'CATALOG INDEX / BROWSER PREVIEW'}
            </span>
          </div>
          <h1 className="page-title">Local Archive</h1>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: 8,
              height: 30,
              padding: '0 10px',
              border: '1px solid var(--border-strong)',
              background: 'var(--bg-elevated)',
              borderRadius: 'var(--radius-sharp)',
            }}
          >
            <Search size={13} color="var(--text-tertiary)" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="FTS5 search (title, artist, album, codec)..."
              aria-label="Filter library"
              style={{
                border: 'none',
                outline: 'none',
                background: 'transparent',
                fontSize: 12,
                width: 220,
              }}
            />
          </div>

          {isTauri && (
            <>
              <button
                type="button"
                className="hardware-pill is-active"
                onClick={onImportFiles}
                disabled={importing}
              >
                <Upload size={12} />
                <span>{importing ? 'Importing...' : 'Import Files'}</span>
              </button>
              <button type="button" className="hardware-pill" onClick={onAddFolders} disabled={importing}>
                <FolderPlus size={12} />
                <span>Add Folder</span>
              </button>
              <button
                type="button"
                className="hardware-pill"
                onClick={onQuickImportMusicDir}
                disabled={importing}
                title="Scan your OS Music library folder"
              >
                <Music size={12} />
                <span>System Music</span>
              </button>
              <button
                type="button"
                className={`hardware-pill ${autoEnrich ? 'is-active' : ''}`}
                onClick={onToggleAutoEnrich}
                title="Automatically fetch cover art, artist & album online during import"
              >
                <Sparkles size={11} />
                <span>{autoEnrich ? 'Auto-Tag: ON' : 'Auto-Tag: OFF'}</span>
              </button>
              <button type="button" className="hardware-pill" onClick={onSeedDemo}>
                <Disc3 size={12} />
                <span>Demo Track</span>
              </button>
              <button
                type="button"
                className={`hardware-pill ${scanning ? 'is-active' : ''}`}
                onClick={onRescan}
                disabled={scanning || importing}
              >
                <RefreshCw size={12} />
                <span>
                  {scanning
                    ? scanProgress
                      ? `${scanProgress.done}/${scanProgress.total}`
                      : 'Scanning...'
                    : 'Rescan'}
                </span>
              </button>
            </>
          )}
        </div>
      </div>

      {isTauri && (
        <div
          className="import-drop-strip"
          role="button"
          tabIndex={0}
          onClick={onImportFiles}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              onImportFiles();
            }
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
            <Upload size={14} color="var(--accent)" style={{ flexShrink: 0 }} />
            <span className="font-mono" style={{ fontSize: 11 }}>
              {importing && importStatus
                ? `${importStatus.message} (${importStatus.done}/${importStatus.total})`
                : 'Drop audio files or folders anywhere here, or click to pick songs from storage · Auto-fetches cover art, artist & album online'}
            </span>
          </div>
          {importNotice && !importing && (
            <span className="font-mono" style={{ fontSize: 11, color: 'var(--accent)' }}>
              {importNotice}
            </span>
          )}
        </div>
      )}

      {isTauri && watchedFolders.length > 0 && (
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
          <span className="tech-spec-label" style={{ margin: 0 }}>
            WATCHED:
          </span>
          {watchedFolders.map((folder) => (
            <span
              key={folder}
              className="hardware-pill"
              style={{ gap: 8, textTransform: 'none', letterSpacing: '0.02em' }}
            >
              <span>{folder}</span>
              <button
                type="button"
                onClick={() => onRemoveFolder(folder)}
                aria-label={`Remove ${folder}`}
                style={{ display: 'inline-flex', color: 'var(--text-tertiary)' }}
              >
                <Trash2 size={11} />
              </button>
            </span>
          ))}
        </div>
      )}

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
        {(
          [
            ['tracks', `Tracks (${tracks.length})`],
            ['albums', `Albums (${albums.length})`],
            ['artists', `Artists (${artists.length})`],
            ['folders', `Folders (${folderSummaries.length})`],
            ['playlists', `Playlists (${playlists.length})`],
          ] as [LibraryTab, string][]
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={`hardware-pill ${tab === id ? 'is-active' : ''}`}
            onClick={() => {
              setTab(id);
              if (id !== 'folders') onOpenFolder(null);
              if (id !== 'playlists') onOpenPlaylist(null);
            }}
          >
            {label}
          </button>
        ))}
      </div>

      {tracks.length === 0 && isTauri ? (
        <div
          style={{
            border: '1px dashed var(--border-strong)',
            background: 'var(--bg-recessed)',
            padding: 36,
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'flex-start',
            gap: 12,
          }}
        >
          <div className="font-editorial" style={{ fontSize: 26 }}>
            No local audio files indexed yet.
          </div>
          <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
            Select a folder containing FLAC, WAV, ALAC, MP3, M4A, OGG, or Opus files to index via lofty + SQLite FTS5.
          </div>
          <button type="button" className="mech-btn is-primary" onClick={onAddFolders}>
            <FolderPlus size={14} />
            <span>ADD MUSIC FOLDER</span>
          </button>
        </div>
      ) : tab === 'playlists' ? (
        selectedPlaylist ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
              <button
                type="button"
                className="hardware-pill"
                onClick={() => onOpenPlaylist(null)}
              >
                <ChevronLeft size={12} />
                <span>All Playlists</span>
              </button>
              <div className="font-editorial" style={{ fontSize: 24 }}>
                {selectedPlaylist.name}
              </div>
              {playlistTracks.length > 0 && (
                <button
                  type="button"
                  className="mech-btn is-primary"
                  onClick={() => onPlayTrack(playlistTracks[0].id)}
                >
                  <Play size={13} />
                  <span>PLAY ALL</span>
                </button>
              )}
            </div>
            {renderTrackTable(playlistTracks)}
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <span className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                CURATED &amp; RULE-DRIVEN SMART PLAYLISTS
              </span>
              {isTauri && (
                <button
                  type="button"
                  className={`hardware-pill ${builderOpen ? 'is-active' : ''}`}
                  onClick={() => setBuilderOpen((v) => !v)}
                >
                  <Plus size={12} />
                  <span>New Smart Playlist</span>
                </button>
              )}
            </div>

            {builderOpen && (
              <div
                style={{
                  border: '1px solid var(--border-strong)',
                  background: 'var(--bg-recessed)',
                  padding: 18,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 12,
                }}
              >
                <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', alignItems: 'center' }}>
                  <input
                    type="text"
                    value={newSmartName}
                    onChange={(e) => setNewSmartName(e.target.value)}
                    placeholder="Smart playlist name (e.g. Hi-Res Jazz)..."
                    style={{
                      flex: 1,
                      minWidth: 200,
                      height: 30,
                      padding: '0 10px',
                      border: '1px solid var(--border-strong)',
                      background: 'var(--bg-elevated)',
                      fontSize: 12,
                    }}
                  />
                  <button
                    type="button"
                    className="hardware-pill"
                    onClick={() => setMatchAll((v) => !v)}
                  >
                    {matchAll ? 'Match ALL rules' : 'Match ANY rule'}
                  </button>
                </div>

                {rules.map((rule, idx) => (
                  <div key={idx} style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                    <select
                      value={rule.field}
                      onChange={(e) => {
                        const val = e.target.value as SmartField;
                        setRules((prev) => prev.map((r, i) => (i === idx ? { ...r, field: val } : r)));
                      }}
                      style={{ height: 28, background: 'var(--bg-elevated)', border: '1px solid var(--border-strong)', padding: '0 6px', fontSize: 12 }}
                    >
                      {SMART_FIELDS.map((f) => (
                        <option key={f.value} value={f.value}>
                          {f.label}
                        </option>
                      ))}
                    </select>

                    <select
                      value={rule.op}
                      onChange={(e) => {
                        const val = e.target.value as SmartOp;
                        setRules((prev) => prev.map((r, i) => (i === idx ? { ...r, op: val } : r)));
                      }}
                      style={{ height: 28, background: 'var(--bg-elevated)', border: '1px solid var(--border-strong)', padding: '0 6px', fontSize: 12 }}
                    >
                      {SMART_OPS.map((o) => (
                        <option key={o.value} value={o.value}>
                          {o.label}
                        </option>
                      ))}
                    </select>

                    <input
                      type="text"
                      value={rule.value}
                      onChange={(e) => {
                        const val = e.target.value;
                        setRules((prev) => prev.map((r, i) => (i === idx ? { ...r, value: val } : r)));
                      }}
                      placeholder="Value..."
                      style={{
                        flex: 1,
                        minWidth: 140,
                        height: 28,
                        padding: '0 8px',
                        border: '1px solid var(--border-strong)',
                        background: 'var(--bg-elevated)',
                        fontSize: 12,
                      }}
                    />

                    {rules.length > 1 && (
                      <button
                        type="button"
                        className="win-btn"
                        onClick={() => setRules((prev) => prev.filter((_, i) => i !== idx))}
                      >
                        <Trash2 size={12} />
                      </button>
                    )}
                  </div>
                ))}

                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <button
                    type="button"
                    className="hardware-pill"
                    onClick={() => setRules((prev) => [...prev, { field: 'lossless', op: 'equals', value: 'true' }])}
                  >
                    <Plus size={11} />
                    <span>Add Rule</span>
                  </button>

                  <button
                    type="button"
                    className="mech-btn is-primary"
                    disabled={!newSmartName.trim()}
                    onClick={() => {
                      const clean = newSmartName.trim();
                      if (!clean) return;
                      void onCreateSmartPlaylist(clean, { matchAll, rules, limit: null }).then(() => {
                        setNewSmartName('');
                        setBuilderOpen(false);
                      });
                    }}
                  >
                    CREATE SMART PLAYLIST
                  </button>
                </div>
              </div>
            )}

            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(260px, 1fr))', gap: 16 }}>
              {playlists.map((pl) => (
                <div
                  key={pl.id}
                  onClick={() => onOpenPlaylist(pl)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') onOpenPlaylist(pl);
                  }}
                  style={{
                    border: '1px solid var(--border-hairline)',
                    background: 'var(--bg-recessed)',
                    padding: 18,
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 8,
                    cursor: 'pointer',
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span className="font-mono" style={{ fontSize: 10, color: 'var(--accent)' }}>
                      {pl.isSmart ? 'SMART RULE' : 'PLAYLIST'}
                    </span>
                    {isTauri && !pl.id.startsWith('smart-hires') && !pl.id.startsWith('smart-recent') && !pl.id.startsWith('smart-studio') && (
                      <button
                        type="button"
                        className="win-btn"
                        onClick={(e) => {
                          e.stopPropagation();
                          void onDeletePlaylist(pl.id);
                        }}
                        aria-label={`Delete ${pl.name}`}
                      >
                        <Trash2 size={12} />
                      </button>
                    )}
                  </div>
                  <div className="font-editorial" style={{ fontSize: 22 }}>
                    {pl.name}
                  </div>
                  {pl.rules && (
                    <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)' }}>
                      {pl.rules.rules.map((r) => `${r.field} ${r.op} ${r.value}`).join(pl.rules.matchAll ? ' AND ' : ' OR ')}
                    </div>
                  )}
                  <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)', marginTop: 4 }}>
                    {pl.trackCount} TRACKS
                  </div>
                </div>
              ))}
            </div>
          </div>
        )
      ) : tab === 'albums' ? (
        <div style={{ overflowX: 'auto' }}>
          <table className="editorial-table">
            <thead>
              <tr>
                <th style={{ width: 48 }}>#</th>
                <th>Album</th>
                <th>Artist</th>
                <th>Year</th>
                <th>Tracks</th>
                <th style={{ textAlign: 'right' }}>Duration</th>
              </tr>
            </thead>
            <tbody>
              {albums.map((alb, idx) => (
                <tr key={alb.id}>
                  <td className="font-mono" style={{ fontSize: 11, color: 'var(--text-tertiary)' }}>
                    {String(idx + 1).padStart(2, '0')}
                  </td>
                  <td className="font-editorial" style={{ fontSize: 18 }}>
                    {alb.title}
                  </td>
                  <td>{alb.artist}</td>
                  <td className="font-mono" style={{ fontSize: 11 }}>
                    {alb.year ?? '—'}
                  </td>
                  <td className="font-mono" style={{ fontSize: 11 }}>
                    {alb.trackCount}
                  </td>
                  <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                    {formatTime(alb.totalDurationMs / 1000)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : tab === 'artists' ? (
        <div style={{ overflowX: 'auto' }}>
          <table className="editorial-table">
            <thead>
              <tr>
                <th style={{ width: 48 }}>#</th>
                <th>Artist</th>
                <th>Albums</th>
                <th>Tracks</th>
                <th style={{ textAlign: 'right' }}>Duration</th>
              </tr>
            </thead>
            <tbody>
              {artists.map((art, idx) => (
                <tr key={art.name}>
                  <td className="font-mono" style={{ fontSize: 11, color: 'var(--text-tertiary)' }}>
                    {String(idx + 1).padStart(2, '0')}
                  </td>
                  <td className="font-editorial" style={{ fontSize: 18 }}>
                    {art.name}
                  </td>
                  <td className="font-mono" style={{ fontSize: 11 }}>
                    {art.albumCount}
                  </td>
                  <td className="font-mono" style={{ fontSize: 11 }}>
                    {art.trackCount}
                  </td>
                  <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                    {formatTime(art.totalDurationMs / 1000)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : tab === 'folders' ? (
        selectedFolder ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
              <button type="button" className="hardware-pill" onClick={() => onOpenFolder(null)}>
                <ChevronLeft size={12} />
                <span>All Directories</span>
              </button>
              <span className="font-mono" style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                {selectedFolder}
              </span>
              {folderTracks.length > 0 && (
                <button
                  type="button"
                  className="mech-btn is-primary"
                  onClick={() => onPlayTrack(folderTracks[0].id)}
                >
                  <Play size={13} />
                  <span>PLAY FOLDER</span>
                </button>
              )}
            </div>
            {renderTrackTable(folderTracks)}
          </div>
        ) : (
          <div style={{ overflowX: 'auto' }}>
            <table className="editorial-table">
              <thead>
                <tr>
                  <th style={{ width: 48 }}>#</th>
                  <th>Directory</th>
                  <th>Tracks</th>
                  <th style={{ textAlign: 'right' }}>Duration</th>
                </tr>
              </thead>
              <tbody>
                {folderSummaries.map((dir, idx) => (
                  <tr
                    key={dir.folder}
                    onClick={() => onOpenFolder(dir.folder)}
                    style={{ cursor: 'pointer' }}
                  >
                    <td className="font-mono" style={{ fontSize: 11, color: 'var(--text-tertiary)' }}>
                      {String(idx + 1).padStart(2, '0')}
                    </td>
                    <td className="font-mono" style={{ fontSize: 12 }}>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                        <FolderOpen size={13} color="var(--accent)" />
                        <span>{dir.folder}</span>
                      </span>
                    </td>
                    <td className="font-mono" style={{ fontSize: 11 }}>
                      {dir.trackCount}
                    </td>
                    <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                      {formatTime(dir.totalDurationMs / 1000)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )
      ) : (
        renderTrackTable(tracks)
      )}
    </section>
  );
}
