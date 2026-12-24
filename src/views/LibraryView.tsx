import {
  ChevronLeft,
  Disc3,
  FolderOpen,
  FolderPlus,
  Heart,
  ListPlus,
  MoreHorizontal,
  Music,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Search,
  Shuffle,
  Sparkles,
  Trash2,
  Upload,
  X,
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { SleeveGraphic, type DisplayTrack } from '../components/SleeveArtwork';
import { formatTime } from '../components/WaveformScrubber';
import { describeSmartRule } from '../lib/preferences';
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

type LibraryTab = 'tracks' | 'liked' | 'albums' | 'artists' | 'playlists' | 'folders';
type SongFilter = 'all' | 'recent';
type SortKey = 'artist' | 'title' | 'recent' | 'duration';

export interface BrowseRequest {
  kind: 'album' | 'artist';
  album?: string;
  artist: string;
  seq: number;
}

interface LibraryViewProps {
  isTauri: boolean;
  studioMode: boolean;
  tracks: DisplayTrack[];
  allTracks: DisplayTrack[];
  likedIds: Set<string>;
  recentlyPlayed: DisplayTrack[];
  albums: AlbumSummary[];
  artists: ArtistSummary[];
  folderSummaries: FolderSummary[];
  watchedFolders: string[];
  playlists: PlaylistDetail[];
  coverUrls: Record<string, string>;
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
  searchFocusSignal: number;
  browseRequest: BrowseRequest | null;
  onConsumeSearchFocus: () => void;
  onConsumeBrowseRequest: () => void;
  onDismissNotice: () => void;
  onSearch: (query: string) => void;
  onPlayList: (list: DisplayTrack[], startIndex: number, shuffle?: boolean) => void;
  onOpenNowPlaying: () => void;
  onToggleLike: (trackId: string) => void;
  onQueuePlayNext: (trackId: string) => void;
  onQueueAdd: (trackId: string) => void;
  onQueueList: (list: DisplayTrack[]) => void;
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
  onLoadAlbumTracks: (album: string, artist: string) => Promise<DisplayTrack[]>;
  onLoadArtistTracks: (artist: string) => Promise<DisplayTrack[]>;
  onEnsureCover: (coverHash: string) => void;
  onCreateStaticPlaylist: (name: string, trackIds?: string[]) => Promise<PlaylistDetail | null>;
  onCreateSmartPlaylist: (name: string, spec: SmartPlaylistSpec) => Promise<void>;
  onDeletePlaylist: (playlistId: string) => Promise<void>;
  onRenamePlaylist: (playlistId: string, name: string) => Promise<void>;
  onAddTrackToPlaylist: (playlistId: string, playlistName: string, trackId: string) => Promise<void>;
  onRemoveTrackFromPlaylist: (playlistId: string, trackId: string) => Promise<void>;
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

function makeAlbumPlaceholderTrack(album: AlbumSummary): DisplayTrack {
  return {
    id: album.id,
    catalogNo: '',
    trackNumber: 1,
    title: album.title,
    artist: album.artist,
    album: album.title,
    year: album.year ?? null,
    genre: '',
    durationSec: album.totalDurationMs / 1000,
    codec: '',
    sampleRateHz: 44100,
    bitDepth: null,
    bitrateKbps: 0,
    lossless: false,
    bpm: null,
    replayGainDb: 0,
    sleeveTint: album.sleeveTint ?? '#8E7D67',
    sleeveVariant: 'concentric',
    linerNotes: '',
    waveform: [],
    lyrics: [],
    coverHash: album.coverHash ?? null,
  };
}

export function LibraryView({
  isTauri,
  studioMode,
  tracks,
  allTracks,
  likedIds,
  recentlyPlayed,
  albums,
  artists,
  folderSummaries,
  watchedFolders,
  playlists,
  coverUrls,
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
  searchFocusSignal,
  browseRequest,
  onConsumeSearchFocus,
  onConsumeBrowseRequest,
  onDismissNotice,
  onSearch,
  onPlayList,
  onOpenNowPlaying,
  onToggleLike,
  onQueuePlayNext,
  onQueueAdd,
  onQueueList,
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
  onLoadAlbumTracks,
  onLoadArtistTracks,
  onEnsureCover,
  onCreateStaticPlaylist,
  onCreateSmartPlaylist,
  onDeletePlaylist,
  onRenamePlaylist,
  onAddTrackToPlaylist,
  onRemoveTrackFromPlaylist,
}: LibraryViewProps) {
  const [tab, setTab] = useState<LibraryTab>('tracks');
  const [songFilter, setSongFilter] = useState<SongFilter>('all');
  const [sortBy, setSortBy] = useState<SortKey>('artist');
  const [query, setQuery] = useState('');

  const [addMenuOpen, setAddMenuOpen] = useState(false);
  const [openRowPlaylistId, setOpenRowPlaylistId] = useState<string | null>(null);
  const [openRowMoreId, setOpenRowMoreId] = useState<string | null>(null);
  const [quickPlName, setQuickPlName] = useState('');

  const [newPlOpen, setNewPlOpen] = useState(false);
  const [newPlName, setNewPlName] = useState('');
  const [renamingPl, setRenamingPl] = useState(false);
  const [renamePlValue, setRenamePlValue] = useState('');

  const [builderOpen, setBuilderOpen] = useState(false);
  const [newSmartName, setNewSmartName] = useState('');
  const [matchAll, setMatchAll] = useState(true);
  const [rules, setRules] = useState<SmartRule[]>([
    { field: 'codec', op: 'equals', value: 'FLAC' },
  ]);

  const [selectedAlbum, setSelectedAlbum] = useState<AlbumSummary | null>(null);
  const [albumTracks, setAlbumTracks] = useState<DisplayTrack[]>([]);
  const [selectedArtist, setSelectedArtist] = useState<string | null>(null);
  const [artistTracks, setArtistTracks] = useState<DisplayTrack[]>([]);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const staticPlaylists = useMemo(() => playlists.filter((p) => !p.isSmart), [playlists]);

  // Focus search input on '/' or 'Ctrl+K'
  useEffect(() => {
    if (searchFocusSignal > 0) {
      searchInputRef.current?.focus();
      searchInputRef.current?.select();
      onConsumeSearchFocus();
    }
  }, [searchFocusSignal, onConsumeSearchFocus]);

  // Close menus on Escape
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setAddMenuOpen(false);
        setOpenRowPlaylistId(null);
        setOpenRowMoreId(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // Trigger cover art loads for album grid
  useEffect(() => {
    if (tab !== 'albums' && !selectedArtist) return;
    for (const alb of albums) {
      if (alb.coverHash && !coverUrls[alb.coverHash]) {
        onEnsureCover(alb.coverHash);
      }
    }
  }, [tab, selectedArtist, albums, coverUrls, onEnsureCover]);

  // Respond to artist/album jump links from Now Playing
  useEffect(() => {
    if (!browseRequest) return;
    if (browseRequest.kind === 'artist') {
      setTab('artists');
      setSelectedAlbum(null);
      setSelectedArtist(browseRequest.artist);
      void onLoadArtistTracks(browseRequest.artist).then(setArtistTracks);
    } else if (browseRequest.kind === 'album' && browseRequest.album) {
      const match =
        albums.find(
          (a) =>
            a.title.toLowerCase() === browseRequest.album!.toLowerCase() &&
            a.artist.toLowerCase() === browseRequest.artist.toLowerCase(),
        ) ??
        albums.find((a) => a.title.toLowerCase() === browseRequest.album!.toLowerCase());
      setTab('albums');
      setSelectedArtist(null);
      if (match) {
        setSelectedAlbum(match);
        void onLoadAlbumTracks(match.title, match.artist).then(setAlbumTracks);
      } else {
        const fallback: AlbumSummary = {
          id: `${browseRequest.artist}::${browseRequest.album}`,
          title: browseRequest.album,
          artist: browseRequest.artist,
          trackCount: 0,
          totalDurationMs: 0,
        };
        setSelectedAlbum(fallback);
        void onLoadAlbumTracks(browseRequest.album, browseRequest.artist).then(setAlbumTracks);
      }
    }
    onConsumeBrowseRequest();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [browseRequest?.seq]);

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

  const sortedSongs = useMemo(() => {
    const base = songFilter === 'recent' ? recentlyPlayed : tracks;
    if (songFilter === 'recent') return base;
    const copy = [...base];
    if (sortBy === 'title') {
      copy.sort((a, b) => a.title.localeCompare(b.title));
    } else if (sortBy === 'recent') {
      copy.sort((a, b) => (b.addedAtUnix ?? 0) - (a.addedAtUnix ?? 0));
    } else if (sortBy === 'duration') {
      copy.sort((a, b) => b.durationSec - a.durationSec);
    } else {
      copy.sort(
        (a, b) =>
          a.artist.localeCompare(b.artist) ||
          a.album.localeCompare(b.album) ||
          a.trackNumber - b.trackNumber ||
          a.title.localeCompare(b.title),
      );
    }
    return copy;
  }, [tracks, recentlyPlayed, songFilter, sortBy]);

  const likedTracks = useMemo(() => {
    const byId = new Map(allTracks.map((t) => [t.id, t]));
    return Array.from(likedIds)
      .map((id) => byId.get(id))
      .filter((t): t is DisplayTrack => Boolean(t));
  }, [allTracks, likedIds]);

  const artistAlbums = useMemo(() => {
    if (!selectedArtist) return [];
    const target = selectedArtist.toLowerCase();
    return albums.filter((a) => a.artist.toLowerCase() === target);
  }, [albums, selectedArtist]);

  const handleSelectAlbum = (alb: AlbumSummary) => {
    setSelectedAlbum(alb);
    void onLoadAlbumTracks(alb.title, alb.artist).then(setAlbumTracks);
  };

  const handleSelectArtist = (name: string) => {
    setSelectedArtist(name);
    void onLoadArtistTracks(name).then(setArtistTracks);
  };

  const renderTrackTable = (list: DisplayTrack[], removablePlaylistId?: string) => (
    <div className="track-table-wrap">
      <table className="editorial-table">
        <thead>
          <tr>
            <th className="col-num" style={{ width: 42 }}>#</th>
            <th style={{ width: 32 }} aria-label="Liked" />
            <th>Title</th>
            <th className="col-album">Album</th>
            {studioMode && (
              <>
                <th>Format</th>
                <th>Sample Rate</th>
              </>
            )}
            <th style={{ textAlign: 'right', width: 68 }}>Time</th>
            <th style={{ textAlign: 'right', width: 132 }}>Actions</th>
          </tr>
        </thead>
        <tbody>
          {list.map((track, idx) => {
            const isPlaying = track.id === currentTrackId;
            const isLiked = likedIds.has(track.id);
            const plOpen = openRowPlaylistId === track.id;
            const moreOpen = openRowMoreId === track.id;
            const openUpward = idx >= 2 && idx >= list.length - 2;
            return (
              <tr
                key={`${track.id}-${idx}`}
                className={isPlaying ? 'is-playing' : ''}
                onClick={() => onPlayList(list, idx, false)}
                onDoubleClick={() => {
                  onPlayList(list, idx, false);
                  onOpenNowPlaying();
                }}
                style={{ cursor: 'pointer' }}
                title="Click to play · Double-click to open Now Playing"
              >
                <td
                  className="col-num font-mono"
                  style={{ fontSize: 11, color: isPlaying ? 'var(--accent)' : 'var(--text-tertiary)' }}
                >
                  {String(idx + 1).padStart(2, '0')}
                </td>
                <td onClick={(e) => e.stopPropagation()} style={{ paddingLeft: 4, paddingRight: 4 }}>
                  <button
                    type="button"
                    className={`win-btn ${isLiked ? 'is-liked' : ''}`}
                    style={{ width: 24, height: 24 }}
                    onClick={() => onToggleLike(track.id)}
                    aria-label={isLiked ? `Unlike ${track.title}` : `Like ${track.title}`}
                    aria-pressed={isLiked}
                  >
                    <Heart size={12} fill={isLiked ? 'currentColor' : 'none'} />
                  </button>
                </td>
                <td>
                  <div style={{ fontWeight: 500 }}>{track.title}</div>
                  <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                    {track.artist}
                    {track.year ? ` · ${track.year}` : ''}
                  </div>
                </td>
                <td className="col-album font-editorial" style={{ fontSize: 16 }}>
                  {track.album}
                </td>
                {studioMode && (
                  <>
                    <td className="font-mono" style={{ fontSize: 11 }}>
                      {track.codec} {track.bitDepth ? `${track.bitDepth}b` : `${track.bitrateKbps}k`}
                    </td>
                    <td className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                      {(track.sampleRateHz / 1000).toFixed(1)} kHz
                    </td>
                  </>
                )}
                <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                  {formatTime(track.durationSec)}
                </td>
                <td style={{ textAlign: 'right' }} onClick={(e) => e.stopPropagation()}>
                  <div style={{ display: 'inline-flex', gap: 2, alignItems: 'center' }}>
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

                    <div className="popover-anchor">
                      <button
                        type="button"
                        className="win-btn"
                        title="Add to playlist"
                        onClick={() => {
                          setOpenRowMoreId(null);
                          setOpenRowPlaylistId(plOpen ? null : track.id);
                          setQuickPlName('');
                        }}
                        aria-label={`Add ${track.title} to playlist`}
                      >
                        <Plus size={12} />
                      </button>
                      {plOpen && (
                        <div className={`popover-menu ${openUpward ? 'is-upward' : ''}`} style={{ minWidth: 200 }}>
                          {staticPlaylists.length === 0 ? (
                            <div
                              className="font-mono"
                              style={{ padding: '4px 8px', fontSize: 10, color: 'var(--text-tertiary)' }}
                            >
                              No playlists yet
                            </div>
                          ) : (
                            staticPlaylists.map((pl) => (
                              <button
                                key={pl.id}
                                type="button"
                                className="popover-item"
                                onClick={() => {
                                  void onAddTrackToPlaylist(pl.id, pl.name, track.id);
                                  setOpenRowPlaylistId(null);
                                }}
                              >
                                <span className="popover-item-left">{pl.name}</span>
                                <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
                                  {pl.trackCount}
                                </span>
                              </button>
                            ))
                          )}
                          <div className="popover-sep" />
                          <div style={{ display: 'flex', gap: 4, padding: '2px 4px' }}>
                            <input
                              type="text"
                              value={quickPlName}
                              onChange={(e) => setQuickPlName(e.target.value)}
                              placeholder="New playlist..."
                              onKeyDown={(e) => {
                                if (e.key === 'Enter' && quickPlName.trim()) {
                                  void onCreateStaticPlaylist(quickPlName.trim(), [track.id]).then(() => {
                                    setQuickPlName('');
                                    setOpenRowPlaylistId(null);
                                  });
                                }
                              }}
                              style={{
                                flex: 1,
                                minWidth: 0,
                                height: 26,
                                padding: '0 6px',
                                border: '1px solid var(--border-strong)',
                                background: 'var(--bg-elevated)',
                                fontSize: 11,
                              }}
                            />
                            <button
                              type="button"
                              className="hardware-pill is-active"
                              disabled={!quickPlName.trim()}
                              onClick={() => {
                                void onCreateStaticPlaylist(quickPlName.trim(), [track.id]).then(() => {
                                  setQuickPlName('');
                                  setOpenRowPlaylistId(null);
                                });
                              }}
                            >
                              Add
                            </button>
                          </div>
                        </div>
                      )}
                    </div>

                    {(isTauri || removablePlaylistId) && (
                      <div className="popover-anchor">
                        <button
                          type="button"
                          className="win-btn"
                          title="More actions"
                          onClick={() => {
                            setOpenRowPlaylistId(null);
                            setOpenRowMoreId(moreOpen ? null : track.id);
                          }}
                          aria-label={`More actions for ${track.title}`}
                        >
                          <MoreHorizontal size={13} />
                        </button>
                        {moreOpen && (
                          <div className={`popover-menu ${openUpward ? 'is-upward' : ''}`} style={{ minWidth: 190 }}>
                            {isTauri && (
                              <>
                                <button
                                  type="button"
                                  className="popover-item"
                                  onClick={() => {
                                    setOpenRowMoreId(null);
                                    onEditTrackTags(track);
                                  }}
                                >
                                  <span className="popover-item-left">
                                    <Pencil size={12} />
                                    <span>{studioMode ? 'Edit Tags' : 'Edit Song Info'}</span>
                                  </span>
                                </button>
                                <button
                                  type="button"
                                  className="popover-item"
                                  disabled={enrichingTrackId !== null}
                                  onClick={() => {
                                    setOpenRowMoreId(null);
                                    onAutoEnrichTrack(track.id);
                                  }}
                                >
                                  <span className="popover-item-left">
                                    <Sparkles size={12} />
                                    <span>Auto-Fill Cover &amp; Info</span>
                                  </span>
                                </button>
                              </>
                            )}
                            {removablePlaylistId && (
                              <>
                                {isTauri && <div className="popover-sep" />}
                                <button
                                  type="button"
                                  className="popover-item"
                                  onClick={() => {
                                    setOpenRowMoreId(null);
                                    void onRemoveTrackFromPlaylist(removablePlaylistId, track.id);
                                  }}
                                >
                                  <span className="popover-item-left" style={{ color: 'var(--accent)' }}>
                                    <Trash2 size={12} />
                                    <span>Remove from Playlist</span>
                                  </span>
                                </button>
                              </>
                            )}
                          </div>
                        )}
                      </div>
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

  const showStatusStrip = importing || scanning || Boolean(importNotice);

  return (
    <section
      className="editorial-page"
      aria-label="Library"
      onClick={() => {
        if (addMenuOpen) setAddMenuOpen(false);
        if (openRowPlaylistId) setOpenRowPlaylistId(null);
        if (openRowMoreId) setOpenRowMoreId(null);
      }}
    >
      <div className="page-masthead">
        <div>
          <div className="track-kicker" style={{ marginBottom: 6 }}>
            <span>
              {isTauri
                ? studioMode
                  ? `SQLITE + FTS5 INDEX / ${allTracks.length} TRACKS`
                  : `${allTracks.length} SONGS`
                : `${allTracks.length} SONGS · PREVIEW`}
            </span>
          </div>
          <h1 className="page-title">{studioMode ? 'Local Archive' : 'Library'}</h1>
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
              ref={searchInputRef}
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={
                studioMode
                  ? 'FTS5 search (title, artist, album, codec)...'
                  : 'Search songs, artists, albums...'
              }
              aria-label="Search library"
              style={{
                border: 'none',
                outline: 'none',
                background: 'transparent',
                fontSize: 12,
                width: 220,
              }}
            />
            {query && (
              <button
                type="button"
                className="win-btn"
                style={{ width: 18, height: 18 }}
                onClick={() => setQuery('')}
                aria-label="Clear search"
              >
                <X size={11} />
              </button>
            )}
          </div>

          {isTauri && (
            <div className="popover-anchor" onClick={(e) => e.stopPropagation()}>
              <button
                type="button"
                className={`hardware-pill ${addMenuOpen || importing || scanning ? 'is-active' : ''}`}
                style={{ height: 30, padding: '0 12px' }}
                onClick={() => setAddMenuOpen((v) => !v)}
              >
                <Plus size={12} />
                <span>
                  {importing
                    ? 'Importing...'
                    : scanning
                      ? scanProgress
                        ? `Scanning ${scanProgress.done}/${scanProgress.total}`
                        : 'Scanning...'
                      : 'Add Music'}
                </span>
              </button>

              {addMenuOpen && (
                <div className="popover-menu" style={{ minWidth: 250 }}>
                  <button
                    type="button"
                    className="popover-item"
                    disabled={importing}
                    onClick={() => {
                      setAddMenuOpen(false);
                      onImportFiles();
                    }}
                  >
                    <span className="popover-item-left">
                      <Upload size={13} />
                      <span>Import Audio Files…</span>
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    disabled={importing}
                    onClick={() => {
                      setAddMenuOpen(false);
                      onAddFolders();
                    }}
                  >
                    <span className="popover-item-left">
                      <FolderPlus size={13} />
                      <span>Add Music Folder…</span>
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    disabled={importing}
                    onClick={() => {
                      setAddMenuOpen(false);
                      onQuickImportMusicDir();
                    }}
                  >
                    <span className="popover-item-left">
                      <Music size={13} />
                      <span>Scan System Music Folder</span>
                    </span>
                  </button>
                  <div className="popover-sep" />
                  <button
                    type="button"
                    className="popover-item"
                    disabled={scanning || importing}
                    onClick={() => {
                      setAddMenuOpen(false);
                      onRescan();
                    }}
                  >
                    <span className="popover-item-left">
                      <RefreshCw size={13} />
                      <span>Rescan Library</span>
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    onClick={onToggleAutoEnrich}
                  >
                    <span className="popover-item-left">
                      <Sparkles size={13} />
                      <span>Auto-Tag &amp; Fetch Covers</span>
                    </span>
                    <span className="font-mono" style={{ fontSize: 10, color: autoEnrich ? 'var(--accent)' : 'var(--text-tertiary)' }}>
                      {autoEnrich ? 'ON' : 'OFF'}
                    </span>
                  </button>
                  <button
                    type="button"
                    className="popover-item"
                    onClick={() => {
                      setAddMenuOpen(false);
                      onSeedDemo();
                    }}
                  >
                    <span className="popover-item-left">
                      <Disc3 size={13} />
                      <span>Load Demo Track</span>
                    </span>
                  </button>

                  {watchedFolders.length > 0 && (
                    <>
                      <div className="popover-sep" />
                      <div
                        className="font-mono"
                        style={{ padding: '4px 10px 2px', fontSize: 9, letterSpacing: '0.1em', color: 'var(--text-tertiary)' }}
                      >
                        WATCHED FOLDERS
                      </div>
                      {watchedFolders.map((folder) => (
                        <div key={folder} className="popover-item" style={{ padding: '5px 8px 5px 10px' }}>
                          <span
                            className="font-mono"
                            title={folder}
                            style={{
                              fontSize: 10,
                              color: 'var(--text-secondary)',
                              overflow: 'hidden',
                              textOverflow: 'ellipsis',
                              whiteSpace: 'nowrap',
                              maxWidth: 185,
                            }}
                          >
                            {folder}
                          </span>
                          <button
                            type="button"
                            className="win-btn"
                            style={{ width: 22, height: 22, flexShrink: 0 }}
                            onClick={() => onRemoveFolder(folder)}
                            aria-label={`Remove ${folder}`}
                          >
                            <Trash2 size={11} />
                          </button>
                        </div>
                      ))}
                    </>
                  )}
                </div>
              )}
            </div>
          )}
        </div>
      </div>

      {isTauri && showStatusStrip && (
        <div
          className="font-mono"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 10,
            padding: '9px 14px',
            border: '1px solid var(--border-strong)',
            background: 'var(--bg-recessed)',
            fontSize: 11,
          }}
        >
          <span>
            {importing && importStatus
              ? `${importStatus.message} (${importStatus.done}/${importStatus.total})`
              : scanning
                ? scanProgress
                  ? `Scanning library... ${scanProgress.done}/${scanProgress.total}`
                  : 'Scanning library...'
                : importNotice}
          </span>
          {!importing && !scanning && importNotice && (
            <button type="button" className="win-btn" style={{ width: 20, height: 20 }} onClick={onDismissNotice} aria-label="Dismiss message">
              <X size={11} />
            </button>
          )}
        </div>
      )}

      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
        {(
          [
            ['tracks', `Songs (${tracks.length})`],
            ['liked', `Liked (${likedTracks.length})`],
            ['albums', `Albums (${albums.length})`],
            ['artists', `Artists (${artists.length})`],
            ['playlists', `Playlists (${playlists.length})`],
            ['folders', `Folders (${folderSummaries.length})`],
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
              if (id !== 'albums') setSelectedAlbum(null);
              if (id !== 'artists') setSelectedArtist(null);
            }}
          >
            {label}
          </button>
        ))}
      </div>

      {allTracks.length === 0 && isTauri ? (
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
            No music added yet.
          </div>
          <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
            Drag &amp; drop audio files anywhere in this window, or choose a folder to start listening.
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button type="button" className="mech-btn is-primary" onClick={onImportFiles}>
              <Upload size={14} />
              <span>IMPORT FILES</span>
            </button>
            <button type="button" className="mech-btn" onClick={onAddFolders}>
              <FolderPlus size={14} />
              <span>ADD FOLDER</span>
            </button>
          </div>
        </div>
      ) : tab === 'liked' ? (
        likedTracks.length === 0 ? (
          <div
            style={{
              border: '1px dashed var(--border-hairline)',
              background: 'var(--bg-recessed)',
              padding: 32,
              display: 'flex',
              flexDirection: 'column',
              gap: 8,
            }}
          >
            <div className="font-editorial" style={{ fontSize: 22 }}>
              No liked songs yet.
            </div>
            <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
              Click the heart icon on any song (or press L while playing) to save favorites here.
            </div>
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <button
                type="button"
                className="mech-btn is-primary"
                onClick={() => onPlayList(likedTracks, 0, false)}
              >
                <Play size={13} />
                <span>PLAY ALL</span>
              </button>
              <button
                type="button"
                className="mech-btn"
                onClick={() => onPlayList(likedTracks, 0, true)}
              >
                <Shuffle size={13} />
                <span>SHUFFLE</span>
              </button>
            </div>
            {renderTrackTable(likedTracks)}
          </div>
        )
      ) : tab === 'playlists' ? (
        selectedPlaylist ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
              <button type="button" className="hardware-pill" onClick={() => { setRenamingPl(false); onOpenPlaylist(null); }}>
                <ChevronLeft size={12} />
                <span>All Playlists</span>
              </button>

              {renamingPl && !selectedPlaylist.isSmart ? (
                <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                  <input
                    type="text"
                    value={renamePlValue}
                    onChange={(e) => setRenamePlValue(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' && renamePlValue.trim()) {
                        void onRenamePlaylist(selectedPlaylist.id, renamePlValue.trim()).then(() => {
                          setRenamingPl(false);
                        });
                      }
                    }}
                    style={{
                      height: 30,
                      padding: '0 8px',
                      border: '1px solid var(--border-strong)',
                      background: 'var(--bg-elevated)',
                      fontSize: 13,
                    }}
                  />
                  <button
                    type="button"
                    className="hardware-pill is-active"
                    onClick={() => {
                      if (!renamePlValue.trim()) return;
                      void onRenamePlaylist(selectedPlaylist.id, renamePlValue.trim()).then(() => {
                        setRenamingPl(false);
                      });
                    }}
                  >
                    Save
                  </button>
                </div>
              ) : (
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <div className="font-editorial" style={{ fontSize: 24 }}>
                    {selectedPlaylist.name}
                  </div>
                  {!selectedPlaylist.isSmart && isTauri && (
                    <button
                      type="button"
                      className="win-btn"
                      title="Rename playlist"
                      onClick={() => {
                        setRenamePlValue(selectedPlaylist.name);
                        setRenamingPl(true);
                      }}
                    >
                      <Pencil size={12} />
                    </button>
                  )}
                </div>
              )}

              {playlistTracks.length > 0 && (
                <div style={{ display: 'flex', gap: 8 }}>
                  <button
                    type="button"
                    className="mech-btn is-primary"
                    onClick={() => onPlayList(playlistTracks, 0, false)}
                  >
                    <Play size={13} />
                    <span>PLAY ALL</span>
                  </button>
                  <button
                    type="button"
                    className="mech-btn"
                    onClick={() => onPlayList(playlistTracks, 0, true)}
                  >
                    <Shuffle size={13} />
                    <span>SHUFFLE</span>
                  </button>
                </div>
              )}
            </div>
            {playlistTracks.length === 0 ? (
              <div className="font-mono" style={{ padding: 24, border: '1px dashed var(--border-hairline)', fontSize: 11, color: 'var(--text-tertiary)' }}>
                This playlist is empty. Click the + button on any song to add it here.
              </div>
            ) : (
              renderTrackTable(
                playlistTracks,
                !selectedPlaylist.isSmart ? selectedPlaylist.id : undefined,
              )
            )}
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
              <span className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                YOUR PLAYLISTS &amp; AUTO-COLLECTIONS
              </span>
              <div style={{ display: 'flex', gap: 8 }}>
                <button
                  type="button"
                  className="hardware-pill is-active"
                  onClick={() => {
                    setBuilderOpen(false);
                    setNewPlOpen((v) => !v);
                  }}
                >
                  <Plus size={12} />
                  <span>New Playlist</span>
                </button>
                {isTauri && (
                  <button
                    type="button"
                    className={`hardware-pill ${builderOpen ? 'is-active' : ''}`}
                    onClick={() => {
                      setNewPlOpen(false);
                      setBuilderOpen((v) => !v);
                    }}
                  >
                    <Sparkles size={11} />
                    <span>Smart Playlist</span>
                  </button>
                )}
              </div>
            </div>

            {newPlOpen && (
              <div
                style={{
                  display: 'flex',
                  gap: 8,
                  padding: 14,
                  border: '1px solid var(--border-strong)',
                  background: 'var(--bg-recessed)',
                  alignItems: 'center',
                }}
              >
                <input
                  type="text"
                  value={newPlName}
                  onChange={(e) => setNewPlName(e.target.value)}
                  placeholder="Playlist name (e.g. Late Night Focus)..."
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && newPlName.trim()) {
                      void onCreateStaticPlaylist(newPlName.trim(), []).then(() => {
                        setNewPlName('');
                        setNewPlOpen(false);
                      });
                    }
                  }}
                  style={{
                    flex: 1,
                    height: 30,
                    padding: '0 10px',
                    border: '1px solid var(--border-strong)',
                    background: 'var(--bg-elevated)',
                    fontSize: 12,
                  }}
                />
                <button
                  type="button"
                  className="mech-btn is-primary"
                  disabled={!newPlName.trim()}
                  onClick={() => {
                    void onCreateStaticPlaylist(newPlName.trim(), []).then(() => {
                      setNewPlName('');
                      setNewPlOpen(false);
                    });
                  }}
                >
                  CREATE
                </button>
              </div>
            )}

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
                      {pl.isSmart ? (studioMode ? 'SMART RULE' : 'AUTO PLAYLIST') : 'PLAYLIST'}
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
                      {pl.rules.rules
                        .map((r) => (studioMode ? `${r.field} ${r.op} ${r.value}` : describeSmartRule(r)))
                        .join(pl.rules.matchAll ? ' · ' : ' or ')}
                    </div>
                  )}
                  <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)', marginTop: 4 }}>
                    {pl.trackCount} {pl.trackCount === 1 ? 'SONG' : 'SONGS'}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )
      ) : tab === 'albums' ? (
        selectedAlbum ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <button type="button" className="hardware-pill" onClick={() => setSelectedAlbum(null)}>
                <ChevronLeft size={12} />
                <span>All Albums</span>
              </button>
            </div>
            <div style={{ display: 'flex', gap: 22, alignItems: 'flex-end', flexWrap: 'wrap' }}>
              <div
                style={{
                  width: 136,
                  height: 136,
                  border: '1px solid var(--border-strong)',
                  background: 'var(--bg-recessed)',
                  overflow: 'hidden',
                  flexShrink: 0,
                }}
              >
                <SleeveGraphic
                  track={albumTracks[0] ?? makeAlbumPlaceholderTrack(selectedAlbum)}
                  coverDataUrl={selectedAlbum.coverHash ? coverUrls[selectedAlbum.coverHash] : null}
                />
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8, minWidth: 0 }}>
                <span className="tech-spec-label">ALBUM</span>
                <h2 className="font-editorial" style={{ margin: 0, fontSize: 32, fontWeight: 400, lineHeight: 1.08 }}>
                  {selectedAlbum.title}
                </h2>
                <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                  <button
                    type="button"
                    className="inline-link-btn"
                    onClick={() => {
                      setSelectedAlbum(null);
                      setTab('artists');
                      handleSelectArtist(selectedAlbum.artist);
                    }}
                  >
                    {selectedAlbum.artist}
                  </button>
                  {selectedAlbum.year ? ` · ${selectedAlbum.year}` : ''} · {albumTracks.length}{' '}
                  {albumTracks.length === 1 ? 'song' : 'songs'} ·{' '}
                  {formatTime(albumTracks.reduce((s, t) => s + t.durationSec, 0))}
                </div>
                {albumTracks.length > 0 && (
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                    <button
                      type="button"
                      className="mech-btn is-primary"
                      onClick={() => onPlayList(albumTracks, 0, false)}
                    >
                      <Play size={13} />
                      <span>PLAY ALBUM</span>
                    </button>
                    <button
                      type="button"
                      className="mech-btn"
                      onClick={() => onPlayList(albumTracks, 0, true)}
                    >
                      <Shuffle size={13} />
                      <span>SHUFFLE</span>
                    </button>
                    <button
                      type="button"
                      className="mech-btn"
                      onClick={() => onQueueList(albumTracks)}
                    >
                      <ListPlus size={13} />
                      <span>QUEUE</span>
                    </button>
                  </div>
                )}
              </div>
            </div>
            {renderTrackTable(albumTracks)}
          </div>
        ) : (
          <div className="album-grid">
            {albums.map((alb) => (
              <div
                key={alb.id}
                className="album-card"
                role="button"
                tabIndex={0}
                onClick={() => handleSelectAlbum(alb)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') handleSelectAlbum(alb);
                }}
              >
                <div className="album-card-art">
                  <SleeveGraphic
                    track={makeAlbumPlaceholderTrack(alb)}
                    coverDataUrl={alb.coverHash ? coverUrls[alb.coverHash] : null}
                  />
                  <button
                    type="button"
                    className="album-card-play"
                    aria-label={`Play ${alb.title}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      void onLoadAlbumTracks(alb.title, alb.artist).then((list) => {
                        if (list.length > 0) onPlayList(list, 0, false);
                      });
                    }}
                  >
                    <Play size={14} fill="currentColor" />
                  </button>
                </div>
                <div style={{ minWidth: 0 }}>
                  <div
                    className="font-editorial"
                    style={{ fontSize: 17, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}
                  >
                    {alb.title}
                  </div>
                  <div
                    className="font-mono"
                    style={{ fontSize: 10, color: 'var(--text-secondary)', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}
                  >
                    {alb.artist}
                    {alb.year ? ` · ${alb.year}` : ''}
                  </div>
                </div>
              </div>
            ))}
          </div>
        )
      ) : tab === 'artists' ? (
        selectedArtist ? (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10 }}>
              <button type="button" className="hardware-pill" onClick={() => setSelectedArtist(null)}>
                <ChevronLeft size={12} />
                <span>All Artists</span>
              </button>
              <div style={{ display: 'flex', gap: 8 }}>
                {artistTracks.length > 0 && (
                  <>
                    <button
                      type="button"
                      className="mech-btn is-primary"
                      onClick={() => onPlayList(artistTracks, 0, false)}
                    >
                      <Play size={13} />
                      <span>PLAY ALL</span>
                    </button>
                    <button
                      type="button"
                      className="mech-btn"
                      onClick={() => onPlayList(artistTracks, 0, true)}
                    >
                      <Shuffle size={13} />
                      <span>SHUFFLE</span>
                    </button>
                  </>
                )}
              </div>
            </div>
            <div>
              <span className="tech-spec-label">ARTIST</span>
              <h2 className="font-editorial" style={{ margin: '4px 0 0', fontSize: 32, fontWeight: 400 }}>
                {selectedArtist}
              </h2>
              <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)', marginTop: 4 }}>
                {artistAlbums.length} {artistAlbums.length === 1 ? 'album' : 'albums'} · {artistTracks.length}{' '}
                {artistTracks.length === 1 ? 'song' : 'songs'}
              </div>
            </div>
            {artistAlbums.length > 1 && (
              <div className="album-grid">
                {artistAlbums.map((alb) => (
                  <div
                    key={alb.id}
                    className="album-card"
                    role="button"
                    tabIndex={0}
                    onClick={() => {
                      setSelectedArtist(null);
                      setTab('albums');
                      handleSelectAlbum(alb);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        setSelectedArtist(null);
                        setTab('albums');
                        handleSelectAlbum(alb);
                      }
                    }}
                  >
                    <div className="album-card-art">
                      <SleeveGraphic
                        track={makeAlbumPlaceholderTrack(alb)}
                        coverDataUrl={alb.coverHash ? coverUrls[alb.coverHash] : null}
                      />
                    </div>
                    <div className="font-editorial" style={{ fontSize: 16 }}>
                      {alb.title}
                    </div>
                  </div>
                ))}
              </div>
            )}
            {renderTrackTable(artistTracks)}
          </div>
        ) : (
          <div style={{ overflowX: 'auto' }}>
            <table className="editorial-table">
              <thead>
                <tr>
                  <th style={{ width: 48 }}>#</th>
                  <th>Artist</th>
                  <th>Albums</th>
                  <th>Songs</th>
                  <th style={{ textAlign: 'right' }}>Duration</th>
                </tr>
              </thead>
              <tbody>
                {artists.map((art, idx) => (
                  <tr
                    key={art.name}
                    onClick={() => handleSelectArtist(art.name)}
                    style={{ cursor: 'pointer' }}
                  >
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
        )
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
                  onClick={() => onPlayList(folderTracks, 0, false)}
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
                  <th>Songs</th>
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
        <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
            <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
              <button
                type="button"
                className={`hardware-pill ${songFilter === 'all' ? 'is-active' : ''}`}
                onClick={() => setSongFilter('all')}
              >
                All
              </button>
              <button
                type="button"
                className={`hardware-pill ${songFilter === 'recent' ? 'is-active' : ''}`}
                onClick={() => setSongFilter('recent')}
              >
                Recently Played
              </button>
            </div>

            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              {songFilter === 'all' && (
                <label style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
                    SORT
                  </span>
                  <select
                    value={sortBy}
                    onChange={(e) => setSortBy(e.target.value as SortKey)}
                    aria-label="Sort songs"
                    style={{
                      height: 28,
                      lineHeight: '26px',
                      padding: '0 8px',
                      verticalAlign: 'middle',
                      border: '1px solid var(--border-strong)',
                      background: 'var(--bg-elevated)',
                      fontSize: 11,
                    }}
                  >
                    <option value="artist">Artist</option>
                    <option value="title">Title</option>
                    <option value="recent">Recently Added</option>
                    <option value="duration">Duration</option>
                  </select>
                </label>
              )}
              {sortedSongs.length > 0 && (
                <button
                  type="button"
                  className="hardware-pill"
                  onClick={() => onPlayList(sortedSongs, 0, true)}
                >
                  <Shuffle size={11} />
                  <span>Shuffle</span>
                </button>
              )}
            </div>
          </div>

          {songFilter === 'recent' && sortedSongs.length === 0 ? (
            <div className="font-mono" style={{ padding: 24, border: '1px dashed var(--border-hairline)', fontSize: 11, color: 'var(--text-tertiary)' }}>
              No recently played songs yet. Play any song and it will appear here.
            </div>
          ) : (
            renderTrackTable(sortedSongs)
          )}
        </div>
      )}
    </section>
  );
}
