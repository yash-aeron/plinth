import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  BarChart2,
  Check,
  Disc3,
  FolderPlus,
  Heart,
  Library,
  ListMusic,
  Pencil,
  Plus,
  Radio,
  Upload,
} from 'lucide-react';
import { EditorialRail, type RailTab } from './components/EditorialRail';
import { EqualizerRack } from './components/EqualizerRack';
import { MiniPlayer } from './components/MiniPlayer';
import { PersistentPlayerBar } from './components/PersistentPlayerBar';
import { PrecisionFader } from './components/PrecisionFader';
import { ShortcutsModal } from './components/ShortcutsModal';
import { SleeveArtwork, type DisplayTrack } from './components/SleeveArtwork';
import { TagEditorModal } from './components/TagEditorModal';
import { Titlebar, type NavSection, type ThemeMode } from './components/Titlebar';
import { ToastBanner } from './components/ToastBanner';
import { TransportDeck } from './components/TransportDeck';
import { VuMeter } from './components/VuMeter';
import { WaveformScrubber } from './components/WaveformScrubber';
import { MOCK_TRACKS, type MockTrack } from './data/mockCatalog';
import { dbToPercent, loadPrefs, savePrefs } from './lib/preferences';
import {
  addTrackToPlaylist,
  createSmartPlaylist,
  createStaticPlaylist,
  deleteEqPreset,
  deletePlaylist,
  enrichTrackMetadata,
  fetchAppStatus,
  fetchTrackLyricsOnline,
  getAlbums,
  getAlbumTracks,
  getArtists,
  getArtistTracks,
  getCoverDataUrl,
  getEqConfig,
  getFolderSummaries,
  getLikedTrackIds,
  getPlaybackState,
  getPlaylistTracks,
  getQueue,
  getRecentlyPlayed,
  getSleepTimer,
  getSystemMusicDir,
  getTrackLyrics,
  getTracks,
  getTracksInFolder,
  getWaveform,
  importLocalPaths,
  importTrackLyrics,
  isTauriRuntime,
  listEqPresets,
  listMusicFolders,
  listPlaylists,
  nextTrack,
  onImportStatus,
  onPlaybackUpdate,
  onQueueUpdate,
  onRemoteTrack,
  onScanProgress,
  onSleepTimerUpdate,
  onStatsUpdated,
  onVuUpdate,
  onWaveformReady,
  onWindowFileDrop,
  pickAudioFiles,
  pickLyricsFile,
  pickMusicFolders,
  playTrack,
  playTrackList,
  prevTrack,
  queueAdd,
  queueClear,
  queuePlayNext,
  queueRemove,
  queueReorder,
  removeMusicFolder,
  removeTrackFromPlaylist,
  renamePlaylist,
  saveEqPreset,
  saveQueueAsPlaylist,
  scanLibrary,
  searchTracks,
  seedDemoTrack,
  seekMs,
  setCrossfadeMs as setNativeCrossfadeMs,
  setEqConfig as setNativeEqConfig,
  setMiniPlayerWindow,
  setMuted as setNativeMuted,
  setPitchSemitones as setNativePitchSemitones,
  setRepeatMode as setNativeRepeatMode,
  setReplayGainMode as setNativeReplayGainMode,
  setShuffle as setNativeShuffle,
  setSleepTimer as setNativeSleepTimer,
  setSpeed as setNativeSpeed,
  setSpeedPitchMode as setNativeSpeedPitchMode,
  setVolumeDb as setNativeVolumeDb,
  togglePlay,
  toggleTrackLiked,
  updateTrackTags,
  type AlbumSummary,
  type ArtistSummary,
  type EqConfig,
  type EqPreset,
  type FolderSummary,
  type ImportStatusPayload,
  type OnlineMetadataMatch,
  type PlaylistDetail,
  type RemoteTrackInfo,
  type RepeatMode,
  type ReplayGainMode,
  type ScanProgressPayload,
  type SleepTimerSpec,
  type SleepTimerStatus,
  type SmartPlaylistSpec,
  type SpeedPitchMode,
  type TrackLyrics,
  type TrackMeta,
  type TrackTagUpdate,
} from './lib/tauriBridge';
import { LibraryView } from './views/LibraryView';
import { StatsView } from './views/StatsView';
import { SyncView } from './views/SyncView';

const DEFAULT_WAVEFORM = Array.from({ length: 88 }, (_, i) =>
  Number((0.28 + Math.abs(Math.sin(i * 0.24)) * 0.42).toFixed(3)),
);

const DEFAULT_EQ_CONFIG: EqConfig = {
  enabled: false,
  preampDb: 0,
  bands: [31.5, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000].map((freqHz) => ({
    freqHz,
    gainDb: 0,
    q: 1.414,
  })),
};

const DEFAULT_EQ_PRESETS: EqPreset[] = [
  { name: 'Flat', preampDb: 0, bands: DEFAULT_EQ_CONFIG.bands, builtIn: true },
  {
    name: 'Bass Boost',
    preampDb: -2.0,
    bands: [4.5, 4.0, 2.5, 1.0, 0, 0, 0.5, 1.0, 1.5, 1.0].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
  {
    name: 'Warm Tape',
    preampDb: -1.5,
    bands: [2.5, 2.0, 1.2, 0.5, 0, -0.5, -0.8, -1.2, -1.8, -2.5].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
  {
    name: 'Studio Vocal',
    preampDb: -1.0,
    bands: [-2.0, -1.5, -0.5, 0.5, 1.5, 2.5, 3.0, 2.0, 0.5, -0.5].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
  {
    name: 'Late Night',
    preampDb: -2.0,
    bands: [3.0, 2.5, 1.0, 0, -0.5, -0.5, 0, 1.0, 2.0, 1.5].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
  {
    name: 'Acoustic Room',
    preampDb: -1.0,
    bands: [1.5, 1.0, 0, -0.8, 0.5, 1.0, 1.5, 1.2, 1.0, 0.8].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
];

const VARIANTS: MockTrack['sleeveVariant'][] = ['monolith', 'concentric', 'meridian', 'grid'];

function buildMockAlbums(tracks: DisplayTrack[]): AlbumSummary[] {
  const map = new Map<string, AlbumSummary>();
  for (const t of tracks) {
    const key = `${t.artist}::${t.album}`;
    const existing = map.get(key);
    if (existing) {
      existing.trackCount += 1;
      existing.totalDurationMs += t.durationSec * 1000;
    } else {
      map.set(key, {
        id: key,
        title: t.album,
        artist: t.artist,
        year: t.year,
        trackCount: 1,
        totalDurationMs: t.durationSec * 1000,
        coverHash: t.coverHash ?? null,
        sleeveTint: t.sleeveTint,
      });
    }
  }
  return Array.from(map.values()).sort((a, b) => a.title.localeCompare(b.title));
}

function buildMockArtists(tracks: DisplayTrack[]): ArtistSummary[] {
  const map = new Map<string, { albums: Set<string>; tracks: number; ms: number }>();
  for (const t of tracks) {
    const cur = map.get(t.artist) ?? { albums: new Set<string>(), tracks: 0, ms: 0 };
    cur.albums.add(t.album);
    cur.tracks += 1;
    cur.ms += t.durationSec * 1000;
    map.set(t.artist, cur);
  }
  return Array.from(map.entries())
    .map(([name, info]) => ({
      name,
      albumCount: info.albums.size,
      trackCount: info.tracks,
      totalDurationMs: info.ms,
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

function toDisplayTrack(t: TrackMeta, index: number, waveform?: number[]): DisplayTrack {
  return {
    id: t.id,
    catalogNo: `${t.codec} / ${t.folder.split(/[\\/]/).pop() || 'LOCAL'}`,
    trackNumber: t.trackNumber ?? index + 1,
    title: t.title,
    artist: t.artist,
    album: t.album,
    year: t.year ?? null,
    genre: t.genre ?? 'Local Audio',
    durationSec: Math.max(1, t.durationMs / 1000),
    codec: t.codec,
    sampleRateHz: t.sampleRateHz,
    bitDepth: t.bitDepth ?? null,
    bitrateKbps: t.bitrateKbps,
    lossless: t.lossless,
    bpm: t.bpm ?? null,
    replayGainDb: t.replayGainTrackDb ?? 0,
    sleeveTint: t.sleeveTint ?? '#8E7D67',
    sleeveVariant: VARIANTS[index % VARIANTS.length],
    linerNotes: `${t.path}`,
    waveform: waveform ?? DEFAULT_WAVEFORM,
    lyrics: [],
    coverHash: t.coverHash ?? null,
    addedAtUnix: t.addedAtUnix,
  };
}

export function App() {
  const inTauri = isTauriRuntime();
  const initialPrefsRef = useRef(loadPrefs());
  const initialPrefs = initialPrefsRef.current;
  const mockDisplayTracks = useMemo(
    () => (inTauri ? [] : MOCK_TRACKS.map((t, idx) => ({ ...t, addedAtUnix: 1_700_000_000 + idx * 1000 }))),
    [inTauri],
  );

  const [theme, setTheme] = useState<ThemeMode>(initialPrefs.theme);
  const [studioMode, setStudioMode] = useState<boolean>(initialPrefs.studioMode);
  const [activeSection, setActiveSection] = useState<NavSection>('now-playing');
  const [miniMode, setMiniMode] = useState(false);
  const [railTab, setRailTab] = useState<RailTab>(initialPrefs.railTab);
  const [mobileRailOpen, setMobileRailOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [searchFocusSignal, setSearchFocusSignal] = useState(0);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 2400);
  }, []);

  const [libraryTracks, setLibraryTracks] = useState<DisplayTrack[]>(() =>
    inTauri ? [] : mockDisplayTracks,
  );
  const [filteredTracks, setFilteredTracks] = useState<DisplayTrack[]>(() =>
    inTauri ? [] : mockDisplayTracks,
  );
  const [albums, setAlbums] = useState<AlbumSummary[]>(() =>
    inTauri ? [] : buildMockAlbums(mockDisplayTracks),
  );
  const [artists, setArtists] = useState<ArtistSummary[]>(() =>
    inTauri ? [] : buildMockArtists(mockDisplayTracks),
  );
  const [folderSummaries, setFolderSummaries] = useState<FolderSummary[]>([]);
  const [watchedFolders, setWatchedFolders] = useState<string[]>([]);
  const [playlists, setPlaylists] = useState<PlaylistDetail[]>([]);
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [folderTracks, setFolderTracks] = useState<DisplayTrack[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<PlaylistDetail | null>(null);
  const [playlistTracks, setPlaylistTracks] = useState<DisplayTrack[]>([]);
  const [previewPlaylistTracks, setPreviewPlaylistTracks] = useState<Record<string, string[]>>({});
  const [likedIds, setLikedIds] = useState<Set<string>>(() =>
    inTauri ? new Set() : new Set(initialPrefs.previewLikedIds),
  );
  const [recentlyPlayed, setRecentlyPlayed] = useState<DisplayTrack[]>([]);
  const [npPlaylistOpen, setNpPlaylistOpen] = useState(false);
  const npPlaylistRef = useRef<HTMLDivElement | null>(null);
  const [showTrackSpecs, setShowTrackSpecs] = useState(false);
  const [activeSleepMinutes, setActiveSleepMinutes] = useState<number | null>(null);
  const [browseRequest, setBrowseRequest] = useState<{
    kind: 'album' | 'artist';
    album?: string;
    artist: string;
    seq: number;
  } | null>(null);

  const [scanning, setScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState<ScanProgressPayload | null>(null);
  const [autoEnrich, setAutoEnrich] = useState<boolean>(() => {
    try {
      const saved = window.localStorage.getItem('plinth.autoEnrich');
      return saved === null ? true : saved === 'true';
    } catch {
      return true;
    }
  });

  useEffect(() => {
    try {
      window.localStorage.setItem('plinth.autoEnrich', String(autoEnrich));
    } catch {
      // Ignore storage errors in restricted webviews.
    }
  }, [autoEnrich]);
  const [importing, setImporting] = useState(false);
  const [importStatus, setImportStatus] = useState<ImportStatusPayload | null>(null);
  const [importNotice, setImportNotice] = useState<string | null>(null);
  const [enrichingTrackId, setEnrichingTrackId] = useState<string | null>(null);
  const [isDraggingFiles, setIsDraggingFiles] = useState(false);

  const [queue, setQueue] = useState<DisplayTrack[]>(() =>
    inTauri ? [] : mockDisplayTracks,
  );
  const [currentTrackId, setCurrentTrackId] = useState<string>(inTauri ? '' : MOCK_TRACKS[0].id);
  const [remoteTrack, setRemoteTrack] = useState<DisplayTrack | null>(null);
  const [waveforms, setWaveforms] = useState<Record<string, number[]>>({});
  const [coverUrls, setCoverUrls] = useState<Record<string, string>>({});
  const [trackLyrics, setTrackLyrics] = useState<TrackLyrics | null>(null);
  const [fetchingLyrics, setFetchingLyrics] = useState(false);
  const [lyricsError, setLyricsError] = useState<string | null>(null);
  const [lyricsLoadedForId, setLyricsLoadedForId] = useState<string | null>(null);
  const prevLyricsTrackIdRef = useRef<string | null>(null);
  const autoFetchedLyricsIdsRef = useRef<Set<string>>(new Set());

  const [isPlaying, setIsPlaying] = useState(false);
  const [positionSec, setPositionSec] = useState(inTauri ? 0 : 42);
  const [volumeDb, setVolumeDb] = useState(initialPrefs.volumeDb);
  const [muted, setMuted] = useState(initialPrefs.muted);
  const [shuffle, setShuffle] = useState(initialPrefs.shuffle);
  const [repeatMode, setRepeatMode] = useState<RepeatMode>(initialPrefs.repeatMode);

  const [abPoints, setAbPoints] = useState<{ a: number | null; b: number | null }>({
    a: null,
    b: null,
  });

  const [speedPitchMode, setSpeedPitchMode] = useState<SpeedPitchMode>('varispeed');
  const [speed, setSpeed] = useState(1.0);
  const [pitchSemitones, setPitchSemitones] = useState(0);
  const [replayGain, setReplayGain] = useState<ReplayGainMode>(initialPrefs.replayGain);
  const [crossfadeMs, setCrossfadeMs] = useState(initialPrefs.crossfadeMs);
  const [eqConfig, setEqConfig] = useState<EqConfig>(DEFAULT_EQ_CONFIG);
  const [eqPresets, setEqPresets] = useState<EqPreset[]>(DEFAULT_EQ_PRESETS);
  const [activeEqPreset, setActiveEqPreset] = useState('Flat');
  const [eqRackOpen, setEqRackOpen] = useState(false);
  const [editingTrack, setEditingTrack] = useState<DisplayTrack | null>(null);
  const [editingTrackComment, setEditingTrackComment] = useState<string | null>(null);
  const [sleepTimerStatus, setSleepTimerStatus] = useState<SleepTimerStatus>({
    mode: 'off',
    remainingSec: null,
  });
  const [targetOs, setTargetOs] = useState('windows');

  const [vu, setVu] = useState({ left: -36, right: -36, leftPeak: -36, rightPeak: -36 });

  // Persist user preferences on change.
  useEffect(() => {
    savePrefs({
      theme,
      studioMode,
      volumeDb,
      muted,
      shuffle,
      repeatMode,
      crossfadeMs,
      replayGain,
      railTab,
      ...(inTauri ? {} : { previewLikedIds: Array.from(likedIds) }),
    });
  }, [theme, studioMode, volumeDb, muted, shuffle, repeatMode, crossfadeMs, replayGain, railTab, likedIds, inTauri]);

  const refreshLibrary = useCallback(async () => {
    if (!inTauri) return;
    const [trks, albs, arts, dirs, folders, pls, qs, likes, recent] = await Promise.all([
      getTracks(),
      getAlbums(),
      getArtists(),
      getFolderSummaries(),
      listMusicFolders(),
      listPlaylists(),
      getQueue(),
      getLikedTrackIds().catch(() => [] as string[]),
      getRecentlyPlayed(50).catch(() => [] as TrackMeta[]),
    ]);
    const display = trks.map((t, idx) => toDisplayTrack(t, idx));
    setLibraryTracks(display);
    setFilteredTracks(display);
    setAlbums(albs);
    setArtists(arts);
    setFolderSummaries(dirs);
    setWatchedFolders(folders);
    setPlaylists(pls);
    setLikedIds(new Set(likes));
    setRecentlyPlayed(recent.map((t, idx) => toDisplayTrack(t, idx)));
    const qDisplay = qs.tracks.map((t, idx) => toDisplayTrack(t, idx));
    setQueue(qDisplay);
    setShuffle(qs.shuffle);
    setRepeatMode(qs.repeatMode);
    setCurrentTrackId((prev) => {
      if (prev) return prev;
      if (qs.tracks.length > 0) {
        const idx = qs.currentIndex ?? 0;
        return qs.tracks[idx]?.id ?? qs.tracks[0].id;
      }
      if (display.length > 0) {
        return display[0].id;
      }
      return prev;
    });
  }, [inTauri]);

  useEffect(() => {
    void fetchAppStatus().then((status) => {
      setTargetOs(status.targetOs);
      setSpeedPitchMode(status.defaultSpeedPitchMode);
    });
    if (!inTauri) return;

    const p = initialPrefsRef.current;
    // Apply persisted preferences before reading queue/playback state so startup defaults don't clobber them.
    void (async () => {
      await Promise.all([
        setNativeVolumeDb(p.volumeDb),
        setNativeMuted(p.muted),
        setNativeShuffle(p.shuffle),
        setNativeRepeatMode(p.repeatMode),
        setNativeCrossfadeMs(p.crossfadeMs),
        setNativeReplayGainMode(p.replayGain),
      ]).catch(() => {
        // Ignore startup sync errors.
      });

      await Promise.all([
        refreshLibrary(),
        getEqConfig().then(setEqConfig),
        listEqPresets().then(setEqPresets),
        getSleepTimer().then(setSleepTimerStatus),
        getPlaybackState().then((snap) => {
          setIsPlaying(snap.status === 'playing');
          setPositionSec(snap.positionMs / 1000);
          setSpeed(snap.speed);
          setPitchSemitones(snap.pitchSemitones);
          setSpeedPitchMode(snap.speedPitchMode);
          if (snap.trackId) setCurrentTrackId(snap.trackId);
        }),
      ]).catch(() => {
        // Ignore initial load errors.
      });
    })();

    const unsubs: Promise<() => void>[] = [
      onPlaybackUpdate((snap) => {
        setIsPlaying(snap.status === 'playing');
        setPositionSec(snap.positionMs / 1000);
        setVolumeDb(snap.volumeDb);
        setMuted(snap.muted);
        setSpeed(snap.speed);
        setPitchSemitones(snap.pitchSemitones);
        setSpeedPitchMode(snap.speedPitchMode);
        setReplayGain(snap.replayGain);
        setCrossfadeMs(snap.crossfadeMs);
        if (snap.trackId) setCurrentTrackId(snap.trackId);
      }),
      onVuUpdate((levels) => {
        setVu({
          left: levels.leftDb,
          right: levels.rightDb,
          leftPeak: levels.leftPeakDb,
          rightPeak: levels.rightPeakDb,
        });
      }),
      onQueueUpdate((qs) => {
        setQueue(qs.tracks.map((t, idx) => toDisplayTrack(t, idx)));
        setShuffle(qs.shuffle);
        setRepeatMode(qs.repeatMode);
        if (qs.currentIndex !== undefined && qs.currentIndex !== null) {
          const cur = qs.tracks[qs.currentIndex];
          if (cur) setCurrentTrackId(cur.id);
        }
      }),
      onWaveformReady(({ trackId, peaks }) => {
        setWaveforms((prev) => ({ ...prev, [trackId]: peaks }));
      }),
      onScanProgress(setScanProgress),
      onImportStatus(setImportStatus),
      onSleepTimerUpdate((status) => {
        setSleepTimerStatus(status);
        if (status.mode !== 'minutes') setActiveSleepMinutes(null);
      }),
      onStatsUpdated(() => {
        void getRecentlyPlayed(50)
          .then((rows) => setRecentlyPlayed(rows.map((t, idx) => toDisplayTrack(t, idx))))
          .catch(() => {});
      }),
      onRemoteTrack((info: RemoteTrackInfo) => {
        setRemoteTrack({
          id: `remote::${info.id}`,
          catalogNo: `LAN STREAM / ${info.codec}`,
          trackNumber: 1,
          title: info.title,
          artist: info.artist,
          album: info.album,
          year: null,
          genre: 'LAN Stream',
          durationSec: Math.max(1, info.durationMs / 1000),
          codec: info.codec,
          sampleRateHz: info.sampleRateHz,
          bitDepth: info.bitDepth ?? null,
          bitrateKbps: info.bitrateKbps,
          lossless: info.lossless,
          bpm: null,
          replayGainDb: info.replayGainTrackDb ?? 0,
          sleeveTint: '#5c6f7e',
          sleeveVariant: 'meridian',
          linerNotes: `Streaming directly over LAN (${info.fileName})`,
          waveform: DEFAULT_WAVEFORM,
          lyrics: [],
          coverHash: null,
        });
        setCurrentTrackId(`remote::${info.id}`);
      }),
    ];

    return () => {
      void Promise.all(unsubs).then((fns) => fns.forEach((fn) => fn()));
    };
  }, [inTauri, refreshLibrary]);

  const currentTrack = useMemo(() => {
    if (currentTrackId.startsWith('remote::') && remoteTrack && remoteTrack.id === currentTrackId) {
      return remoteTrack;
    }
    const found =
      queue.find((t) => t.id === currentTrackId) ??
      libraryTracks.find((t) => t.id === currentTrackId) ??
      queue[0] ??
      libraryTracks[0];
    if (!found) return null;
    return {
      ...found,
      waveform: waveforms[found.id] ?? found.waveform,
    };
  }, [queue, libraryTracks, currentTrackId, waveforms, remoteTrack]);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  useEffect(() => {
    if (currentTrack) {
      document.documentElement.style.setProperty('--sleeve-tint', currentTrack.sleeveTint);
    }
  }, [currentTrack]);

  const waveformsRef = useRef(waveforms);
  waveformsRef.current = waveforms;
  const coverUrlsRef = useRef(coverUrls);
  coverUrlsRef.current = coverUrls;

  const activeTrackId = currentTrack?.id ?? null;
  const activeCoverHash = currentTrack?.coverHash ?? null;

  const refreshActiveLyrics = useCallback(async () => {
    if (!inTauri || !activeTrackId || activeTrackId.startsWith('remote::')) return;
    try {
      const res = await getTrackLyrics(activeTrackId);
      setTrackLyrics(res);
      setLyricsError(null);
      setLyricsLoadedForId(activeTrackId);
    } catch {
      setTrackLyrics(null);
      setLyricsLoadedForId(activeTrackId);
    }
  }, [inTauri, activeTrackId]);

  // Close Now Playing "+ Playlist" popover when clicking outside.
  useEffect(() => {
    if (!npPlaylistOpen) return;
    const onDocMouseDown = (e: MouseEvent) => {
      if (npPlaylistRef.current && !npPlaylistRef.current.contains(e.target as Node)) {
        setNpPlaylistOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocMouseDown);
    return () => document.removeEventListener('mousedown', onDocMouseDown);
  }, [npPlaylistOpen]);

  // Reset specs disclosure when active track changes.
  useEffect(() => {
    setShowTrackSpecs(false);
    setNpPlaylistOpen(false);
  }, [activeTrackId]);

  // Fetch waveform, cover art, and .lrc/embedded lyrics when active track changes.
  useEffect(() => {
    if (!inTauri || !activeTrackId) return;
    if (activeTrackId.startsWith('remote::')) {
      prevLyricsTrackIdRef.current = activeTrackId;
      setTrackLyrics(null);
      setLyricsError(null);
      setLyricsLoadedForId(null);
      return;
    }
    const trackChanged = prevLyricsTrackIdRef.current !== activeTrackId;
    if (trackChanged) {
      prevLyricsTrackIdRef.current = activeTrackId;
      setTrackLyrics(null);
      setLyricsError(null);
      setLyricsLoadedForId(null);
    }
    let cancelled = false;
    if (!waveformsRef.current[activeTrackId]) {
      void getWaveform(activeTrackId).then((peaks) => {
        if (!cancelled && peaks) {
          setWaveforms((prev) => ({ ...prev, [activeTrackId]: peaks }));
        }
      });
    }
    if (activeCoverHash && !coverUrlsRef.current[activeCoverHash]) {
      void getCoverDataUrl(activeCoverHash).then((url) => {
        if (!cancelled && url) {
          setCoverUrls((prev) => ({ ...prev, [activeCoverHash]: url }));
        }
      });
    }
    void getTrackLyrics(activeTrackId)
      .then((res) => {
        if (!cancelled) {
          setTrackLyrics(res);
          setLyricsLoadedForId(activeTrackId);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setTrackLyrics(null);
          setLyricsLoadedForId(activeTrackId);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [inTauri, activeTrackId, activeCoverHash]);

  const handleFetchLyricsOnline = useCallback(
    async (trackId: string) => {
      if (!inTauri || trackId.startsWith('remote::')) return;
      setFetchingLyrics(true);
      setLyricsError(null);
      try {
        const fetched = await fetchTrackLyricsOnline(trackId);
        if (prevLyricsTrackIdRef.current === trackId) {
          setTrackLyrics(fetched);
          setLyricsLoadedForId(trackId);
        }
      } catch (err) {
        if (prevLyricsTrackIdRef.current === trackId) {
          setLyricsError(err instanceof Error ? err.message : String(err));
        }
      } finally {
        setFetchingLyrics(false);
      }
    },
    [inTauri],
  );

  const handleImportTrackLyrics = useCallback(async () => {
    if (!inTauri || !activeTrackId || activeTrackId.startsWith('remote::')) return;
    const picked = await pickLyricsFile();
    if (!picked) return;
    setLyricsError(null);
    try {
      const updated = await importTrackLyrics(activeTrackId, picked);
      setTrackLyrics(updated);
      setLyricsLoadedForId(activeTrackId);
    } catch (err) {
      setLyricsError(err instanceof Error ? err.message : String(err));
    }
  }, [inTauri, activeTrackId]);

  // Auto-fetch synced lyrics from LRCLIB once when opening Lyrics tab on a track without local lyrics.
  useEffect(() => {
    if (
      !inTauri ||
      !autoEnrich ||
      railTab !== 'lyrics' ||
      !activeTrackId ||
      activeTrackId.startsWith('remote::') ||
      lyricsLoadedForId !== activeTrackId ||
      fetchingLyrics
    ) {
      return;
    }
    const artist = currentTrack?.artist.trim() ?? '';
    if (!artist || /^unknown artist$/i.test(artist)) {
      return;
    }
    const hasLyrics = Boolean(
      trackLyrics && (trackLyrics.synced.length > 0 || trackLyrics.unsynced),
    );
    if (hasLyrics || autoFetchedLyricsIdsRef.current.has(activeTrackId)) {
      return;
    }
    autoFetchedLyricsIdsRef.current.add(activeTrackId);
    void handleFetchLyricsOnline(activeTrackId);
  }, [
    inTauri,
    autoEnrich,
    railTab,
    activeTrackId,
    currentTrack?.artist,
    lyricsLoadedForId,
    fetchingLyrics,
    trackLyrics,
    handleFetchLyricsOnline,
  ]);

  // Load the edited track's own comment so editing a non-playing track never inherits the active track's comment.
  useEffect(() => {
    if (!editingTrack) {
      setEditingTrackComment(null);
      return;
    }
    if (!inTauri || editingTrack.id.startsWith('remote::')) {
      setEditingTrackComment(null);
      return;
    }
    if (editingTrack.id === activeTrackId) {
      setEditingTrackComment(trackLyrics?.comment ?? null);
      return;
    }
    let cancelled = false;
    setEditingTrackComment(null);
    void getTrackLyrics(editingTrack.id)
      .then((res) => {
        if (!cancelled) setEditingTrackComment(res.comment ?? null);
      })
      .catch(() => {
        if (!cancelled) setEditingTrackComment(null);
      });
    return () => {
      cancelled = true;
    };
  }, [inTauri, editingTrack, activeTrackId, trackLyrics]);

  // A-B loop check in Tauri runtime.
  useEffect(() => {
    if (!inTauri || !isPlaying) return;
    if (abPoints.a !== null && abPoints.b !== null && positionSec >= abPoints.b) {
      void seekMs(abPoints.a * 1000);
    }
  }, [inTauri, isPlaying, positionSec, abPoints]);

  const selectTrack = useCallback(
    (trackId: string, replaceQueue = false) => {
      setCurrentTrackId(trackId);
      setAbPoints({ a: null, b: null });
      if (inTauri) {
        void playTrack(trackId, replaceQueue);
      } else {
        setPositionSec(0);
        setIsPlaying(true);
        const found = libraryTracks.find((t) => t.id === trackId);
        if (found) {
          setRecentlyPlayed((prev) => [found, ...prev.filter((t) => t.id !== found.id)].slice(0, 50));
        }
      }
    },
    [inTauri, libraryTracks],
  );

  const handlePlayList = useCallback(
    (list: DisplayTrack[], startIndex = 0, startShuffled = false) => {
      if (list.length === 0) return;
      const idx = startShuffled
        ? Math.floor(Math.random() * list.length)
        : Math.max(0, Math.min(list.length - 1, startIndex));
      const chosen = list[idx];
      setCurrentTrackId(chosen.id);
      setAbPoints({ a: null, b: null });
      if (startShuffled) setShuffle(true);
      if (inTauri) {
        void playTrackList(
          list.map((t) => t.id),
          startShuffled ? null : idx,
          startShuffled ? true : null,
        );
      } else {
        setQueue(list);
        setPositionSec(0);
        setIsPlaying(true);
        setRecentlyPlayed((prev) => [chosen, ...prev.filter((t) => t.id !== chosen.id)].slice(0, 50));
      }
    },
    [inTauri],
  );

  const handleToggleLike = useCallback(
    (trackId: string) => {
      if (!trackId || trackId.startsWith('remote::')) return;
      if (inTauri) {
        void toggleTrackLiked(trackId).then((liked) => {
          setLikedIds((prev) => {
            const next = new Set(prev);
            if (liked) next.add(trackId);
            else next.delete(trackId);
            return next;
          });
          showToast(liked ? 'Added to Liked Songs' : 'Removed from Liked Songs');
        });
      } else {
        setLikedIds((prev) => {
          const next = new Set(prev);
          const willLike = !next.has(trackId);
          if (willLike) next.add(trackId);
          else next.delete(trackId);
          showToast(willLike ? 'Added to Liked Songs' : 'Removed from Liked Songs');
          return next;
        });
      }
    },
    [inTauri, showToast],
  );

  const handleClearQueue = useCallback(() => {
    if (inTauri) {
      void queueClear();
    } else {
      setQueue((prev) => {
        const cur = prev.find((t) => t.id === currentTrackId);
        return cur ? [cur] : [];
      });
    }
    showToast('Upcoming queue cleared');
  }, [inTauri, currentTrackId, showToast]);

  const handleCycleRepeat = useCallback(() => {
    const next: RepeatMode =
      repeatMode === 'off' ? 'all' : repeatMode === 'all' ? 'one' : 'off';
    setRepeatMode(next);
    if (inTauri) void setNativeRepeatMode(next);
    showToast(
      next === 'off' ? 'Repeat off' : next === 'all' ? 'Repeating all' : 'Repeating current song',
    );
  }, [repeatMode, inTauri, showToast]);

  const handleVolumeChange = useCallback(
    (v: number) => {
      const clamped = Math.max(-48, Math.min(0, Number(v.toFixed(1))));
      if (muted) {
        setMuted(false);
        if (inTauri) void setNativeMuted(false);
      }
      setVolumeDb(clamped);
      if (inTauri) void setNativeVolumeDb(clamped);
    },
    [muted, inTauri],
  );

  const handleToggleMute = useCallback(() => {
    setMuted((prev) => {
      const next = !prev;
      if (inTauri) void setNativeMuted(next);
      return next;
    });
  }, [inTauri]);

  const handleCreateStaticPlaylist = useCallback(
    async (name: string, trackIds: string[] = []): Promise<PlaylistDetail | null> => {
      const clean = name.trim();
      if (!clean) return null;
      if (inTauri) {
        const created = await createStaticPlaylist(clean, trackIds);
        await refreshLibrary();
        showToast(`Created playlist "${created.name}"`);
        return created;
      }
      const mockPl: PlaylistDetail = {
        id: `pl-${Date.now()}`,
        name: clean,
        isSmart: false,
        rules: null,
        trackCount: trackIds.length,
        updatedAtUnix: Math.floor(Date.now() / 1000),
      };
      setPreviewPlaylistTracks((prev) => ({ ...prev, [mockPl.id]: [...trackIds] }));
      setPlaylists((prev) => [mockPl, ...prev]);
      showToast(`Created playlist "${clean}"`);
      return mockPl;
    },
    [inTauri, refreshLibrary, showToast],
  );

  const handleAddTrackToPlaylist = useCallback(
    async (playlistId: string, playlistName: string, trackId: string) => {
      if (inTauri) {
        await addTrackToPlaylist(playlistId, trackId);
        await refreshLibrary();
      } else {
        setPreviewPlaylistTracks((prev) => {
          const cur = prev[playlistId] ?? [];
          if (cur.includes(trackId)) return prev;
          const nextIds = [...cur, trackId];
          setPlaylists((pls) =>
            pls.map((p) => (p.id === playlistId ? { ...p, trackCount: nextIds.length } : p)),
          );
          if (selectedPlaylist?.id === playlistId) {
            const byId = new Map(libraryTracks.map((t) => [t.id, t]));
            setPlaylistTracks(
              nextIds.map((id) => byId.get(id)).filter((t): t is DisplayTrack => Boolean(t)),
            );
          }
          return { ...prev, [playlistId]: nextIds };
        });
      }
      showToast(`Added to "${playlistName}"`);
    },
    [inTauri, refreshLibrary, showToast, selectedPlaylist?.id, libraryTracks],
  );

  const handleOpenAlbumInLibrary = useCallback((album: string, artist: string) => {
    setActiveSection('library');
    setBrowseRequest({ kind: 'album', album, artist, seq: Date.now() });
  }, []);

  const handleOpenArtistInLibrary = useCallback((artist: string) => {
    setActiveSection('library');
    setBrowseRequest({ kind: 'artist', artist, seq: Date.now() });
  }, []);

  const handleSleepTimerChange = useCallback(
    (spec: SleepTimerSpec) => {
      if (spec.mode === 'minutes') {
        setActiveSleepMinutes(spec.minutes);
        showToast(`Sleep timer set for ${spec.minutes}m`);
      } else if (spec.mode === 'end_of_track') {
        setActiveSleepMinutes(null);
        showToast('Will pause after this song');
      } else {
        setActiveSleepMinutes(null);
        showToast('Sleep timer off');
      }
      if (inTauri) {
        void setNativeSleepTimer(spec).then(setSleepTimerStatus);
      } else {
        setSleepTimerStatus({
          mode: spec.mode,
          remainingSec: spec.mode === 'minutes' ? spec.minutes * 60 : null,
        });
      }
    },
    [inTauri, showToast],
  );

  const handleTogglePlay = useCallback(() => {
    if (inTauri) {
      void togglePlay();
    } else {
      setIsPlaying((p) => !p);
    }
  }, [inTauri]);

  const handleNext = useCallback(() => {
    if (inTauri) {
      void nextTrack();
      return;
    }
    if (queue.length === 0 || !currentTrack) return;
    const idx = queue.findIndex((t) => t.id === currentTrack.id);
    selectTrack(queue[(idx + 1) % queue.length].id);
  }, [inTauri, queue, currentTrack, selectTrack]);

  const handlePrev = useCallback(() => {
    if (inTauri) {
      void prevTrack();
      return;
    }
    if (!currentTrack || queue.length === 0) return;
    if (positionSec > 4) {
      setPositionSec(0);
      return;
    }
    const idx = queue.findIndex((t) => t.id === currentTrack.id);
    selectTrack(queue[(idx - 1 + queue.length) % queue.length].id);
  }, [inTauri, currentTrack, queue, positionSec, selectTrack]);

  const handleSeek = useCallback(
    (sec: number) => {
      setPositionSec(sec);
      if (inTauri) void seekMs(sec * 1000);
    },
    [inTauri],
  );

  // Browser-preview mock clock
  useEffect(() => {
    if (inTauri || !currentTrack) return;
    const interval = window.setInterval(() => {
      if (!isPlaying) {
        setVu((prev) => ({
          left: Math.max(-36, prev.left - 3.5),
          right: Math.max(-36, prev.right - 3.5),
          leftPeak: Math.max(-36, prev.leftPeak - 1.2),
          rightPeak: Math.max(-36, prev.rightPeak - 1.2),
        }));
        return;
      }

      setPositionSec((prevPos) => {
        const nextPos = prevPos + 0.1 * speed;
        if (abPoints.a !== null && abPoints.b !== null && nextPos >= abPoints.b) {
          return abPoints.a;
        }
        if (nextPos >= currentTrack.durationSec) {
          if (sleepTimerStatus.mode === 'end_of_track') {
            setIsPlaying(false);
            setSleepTimerStatus({ mode: 'off', remainingSec: null });
            return 0;
          }
          if (repeatMode === 'one') return 0;
          const idx = queue.findIndex((t) => t.id === currentTrack.id);
          if (idx === queue.length - 1 && repeatMode === 'off') {
            setIsPlaying(false);
            return 0;
          }
          setCurrentTrackId(queue[(idx + 1) % queue.length].id);
          setAbPoints({ a: null, b: null });
          return 0;
        }
        return nextPos;
      });

      setVu((prev) => {
        const ratio =
          currentTrack.durationSec > 0 ? positionSec / currentTrack.durationSec : 0;
        const idx = Math.min(
          currentTrack.waveform.length - 1,
          Math.max(0, Math.floor(ratio * currentTrack.waveform.length)),
        );
        const barAmp = currentTrack.waveform[idx] ?? 0.4;
        const volOffset = muted ? -40 : volumeDb * 0.45;
        const targetL = Math.max(-36, Math.min(2, -26 + barAmp * 26 + volOffset));
        const targetR = Math.max(-36, Math.min(2, -26 + barAmp * 26 + volOffset));
        const nextL = prev.left * 0.45 + targetL * 0.55;
        const nextR = prev.right * 0.45 + targetR * 0.55;
        return {
          left: nextL,
          right: nextR,
          leftPeak: Math.max(nextL, prev.leftPeak - 0.35),
          rightPeak: Math.max(nextR, prev.rightPeak - 0.35),
        };
      });
    }, 100);

    return () => window.clearInterval(interval);
  }, [
    inTauri,
    isPlaying,
    speed,
    abPoints,
    currentTrack,
    repeatMode,
    queue,
    positionSec,
    muted,
    volumeDb,
    sleepTimerStatus.mode,
  ]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inInput = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';

      if ((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === 'k' || e.key.toLowerCase() === 'f')) {
        e.preventDefault();
        setActiveSection('library');
        setSearchFocusSignal((n) => n + 1);
        return;
      }

      if (e.key === 'Escape') {
        setShortcutsOpen(false);
        setNpPlaylistOpen(false);
        return;
      }

      if (inInput) return;

      if (e.code === 'Space') {
        e.preventDefault();
        handleTogglePlay();
      } else if (e.shiftKey && e.key === 'ArrowRight') {
        e.preventDefault();
        handleNext();
      } else if (e.shiftKey && e.key === 'ArrowLeft') {
        e.preventDefault();
        handlePrev();
      } else if (e.key === 'ArrowRight' && currentTrack) {
        handleSeek(Math.min(currentTrack.durationSec, positionSec + 5));
      } else if (e.key === 'ArrowLeft') {
        handleSeek(Math.max(0, positionSec - 5));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        handleVolumeChange(volumeDb + 1.5);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        handleVolumeChange(volumeDb - 1.5);
      } else if (e.key === 'n' || e.key === 'N') {
        handleNext();
      } else if (e.key === 'p' || e.key === 'P') {
        handlePrev();
      } else if (e.key === 't' || e.key === 'T') {
        setTheme((prev) => (prev === 'paper' ? 'espresso' : 'paper'));
      } else if (e.key === 'm' || e.key === 'M') {
        handleToggleMute();
      } else if (e.key === 'l' || e.key === 'L') {
        if (activeTrackId) handleToggleLike(activeTrackId);
      } else if (e.key === '/') {
        e.preventDefault();
        setActiveSection('library');
        setSearchFocusSignal((n) => n + 1);
      } else if (e.key === '?') {
        e.preventDefault();
        setShortcutsOpen((v) => !v);
      } else if (e.key === '1') {
        setActiveSection('now-playing');
      } else if (e.key === '2') {
        setActiveSection('library');
      } else if (e.key === '3') {
        setActiveSection('stats');
      } else if (e.key === '4') {
        setActiveSection('sync');
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    currentTrack,
    activeTrackId,
    positionSec,
    volumeDb,
    handleTogglePlay,
    handleSeek,
    handleNext,
    handlePrev,
    handleVolumeChange,
    handleToggleMute,
    handleToggleLike,
  ]);

  const handleImportPaths = useCallback(
    async (paths: string[]) => {
      if (!inTauri || paths.length === 0) return;
      setImporting(true);
      setImportNotice(null);
      setImportStatus({ phase: 'scanning', message: 'Preparing import...', done: 0, total: paths.length });
      try {
        const localActiveId =
          activeTrackId && !activeTrackId.startsWith('remote::') ? activeTrackId : null;
        const res = await importLocalPaths(paths, autoEnrich, localActiveId);
        await refreshLibrary();
        await refreshActiveLyrics();
        if (res.importedTracks.length > 0) {
          setCurrentTrackId((prev) => {
            const cur = libraryTracks.find((t) => t.id === prev);
            if (!prev || cur?.title === 'Warm Plinth Study') {
              return res.importedTracks[0].id;
            }
            return prev;
          });
        }
        const lyricsCount = res.importedLyricsCount ?? 0;
        const enrichedText = res.enrichedCount > 0 ? ` · ${res.enrichedCount} tagged online` : '';
        const skippedText = res.skippedCount > 0 ? ` · ${res.skippedCount} skipped` : '';
        if (res.importedTracks.length === 0 && lyricsCount > 0) {
          setImportNotice(`Imported ${lyricsCount} lyrics file(s)${skippedText}`);
        } else {
          const lyricsText = lyricsCount > 0 ? ` · ${lyricsCount} lyrics` : '';
          setImportNotice(
            `Imported ${res.importedTracks.length} track(s)${lyricsText}${enrichedText}${skippedText}`,
          );
        }
      } catch (err) {
        setImportNotice(err instanceof Error ? err.message : String(err));
      } finally {
        setImporting(false);
        setImportStatus(null);
        setScanProgress(null);
      }
    },
    [inTauri, autoEnrich, activeTrackId, refreshLibrary, refreshActiveLyrics, libraryTracks],
  );

  const handleImportPathsRef = useRef(handleImportPaths);
  handleImportPathsRef.current = handleImportPaths;

  useEffect(() => {
    if (!inTauri) return;
    const unsubPromise = onWindowFileDrop({
      onHoverChange: setIsDraggingFiles,
      onDropPaths: (paths) => void handleImportPathsRef.current(paths),
    });
    return () => {
      void unsubPromise.then((u) => u());
    };
  }, [inTauri]);

  const handleImportFiles = async () => {
    const picked = await pickAudioFiles();
    if (picked.length > 0) {
      await handleImportPaths(picked);
    }
  };

  const handleAddFolders = async () => {
    if (!inTauri) return;
    const picked = await pickMusicFolders();
    if (picked.length > 0) {
      await handleImportPaths(picked);
    }
  };

  const handleQuickImportMusicDir = async () => {
    if (!inTauri) return;
    const dir = await getSystemMusicDir();
    if (!dir) {
      setImportNotice('System Music folder not found. Use Import Files or Add Folder.');
      return;
    }
    await handleImportPaths([dir]);
  };

  const handleEnrichTrack = async (trackId: string, candidate?: OnlineMetadataMatch) => {
    if (!inTauri) return;
    setEnrichingTrackId(trackId);
    setImportNotice(null);
    try {
      const updated = await enrichTrackMetadata(trackId, candidate ?? null);
      await refreshLibrary();
      if (trackId === activeTrackId) {
        await refreshActiveLyrics();
      }
      setImportNotice(`Updated "${updated.title}" — ${updated.artist} (${updated.album})`);
    } catch (err) {
      setImportNotice(err instanceof Error ? err.message : String(err));
    } finally {
      setEnrichingTrackId(null);
    }
  };

  const handleRemoveFolder = async (folder: string) => {
    if (!inTauri) return;
    await removeMusicFolder(folder);
    await refreshLibrary();
  };

  const handleRescan = async () => {
    if (!inTauri) return;
    setScanning(true);
    try {
      await scanLibrary();
      await refreshLibrary();
      await refreshActiveLyrics();
    } finally {
      setScanning(false);
      setScanProgress(null);
    }
  };

  const handleSearch = useCallback(
    (query: string) => {
      if (inTauri) {
        void searchTracks(query).then((rows) => {
          setFilteredTracks(rows.map((t, idx) => toDisplayTrack(t, idx)));
        });
      } else {
        const q = query.trim().toLowerCase();
        setFilteredTracks(
          q
            ? libraryTracks.filter(
                (t) =>
                  t.title.toLowerCase().includes(q) ||
                  t.artist.toLowerCase().includes(q) ||
                  t.album.toLowerCase().includes(q) ||
                  t.codec.toLowerCase().includes(q),
              )
            : libraryTracks,
        );
      }
    },
    [inTauri, libraryTracks],
  );

  const handleUpdateEq = (next: EqConfig) => {
    setEqConfig(next);
    if (inTauri) void setNativeEqConfig(next);
  };

  const handleSelectEqPreset = (preset: EqPreset) => {
    setActiveEqPreset(preset.name);
    const next: EqConfig = {
      enabled: preset.name !== 'Flat',
      preampDb: preset.preampDb,
      bands: preset.bands,
    };
    handleUpdateEq(next);
  };

  const handleSaveEqPreset = async (name: string) => {
    if (!inTauri) return;
    const updated = await saveEqPreset(name, eqConfig.preampDb, eqConfig.bands);
    setEqPresets(updated);
    setActiveEqPreset(name);
  };

  const handleDeleteEqPreset = async (name: string) => {
    if (!inTauri) return;
    const updated = await deleteEqPreset(name);
    setEqPresets(updated);
    setActiveEqPreset('Flat');
  };

  const handleOpenFolder = async (folder: string | null) => {
    setSelectedFolder(folder);
    if (!folder) {
      setFolderTracks([]);
      return;
    }
    if (inTauri) {
      const rows = await getTracksInFolder(folder);
      setFolderTracks(rows.map((t, idx) => toDisplayTrack(t, idx)));
    }
  };

  const handleOpenPlaylist = async (playlist: PlaylistDetail | null) => {
    setSelectedPlaylist(playlist);
    if (!playlist) {
      setPlaylistTracks([]);
      return;
    }
    if (inTauri) {
      const rows = await getPlaylistTracks(playlist.id);
      setPlaylistTracks(rows.map((t, idx) => toDisplayTrack(t, idx)));
    } else {
      const ids = previewPlaylistTracks[playlist.id] ?? [];
      const byId = new Map(libraryTracks.map((t) => [t.id, t]));
      setPlaylistTracks(ids.map((id) => byId.get(id)).filter((t): t is DisplayTrack => Boolean(t)));
    }
  };

  const handleSaveTags = async (trackId: string, patch: TrackTagUpdate) => {
    if (!inTauri) return;
    await updateTrackTags(trackId, patch);
    await refreshLibrary();
    if (currentTrack?.id === trackId) {
      const updatedLyrics = await getTrackLyrics(trackId).catch(() => null);
      setTrackLyrics(updatedLyrics);
    }
  };

  const handleToggleMiniMode = () => {
    setMiniMode((prev) => {
      const next = !prev;
      void setMiniPlayerWindow(next);
      return next;
    });
  };

  const handleCycleAbLoop = () => {
    if (!currentTrack) return;
    if (abPoints.a === null) {
      setAbPoints({ a: positionSec, b: null });
    } else if (abPoints.b === null) {
      const start = Math.min(abPoints.a, positionSec);
      const end = Math.max(start + 3, Math.max(abPoints.a, positionSec));
      setAbPoints({ a: start, b: Math.min(currentTrack.durationSec, end) });
    } else {
      setAbPoints({ a: null, b: null });
    }
  };

  const handleMoveQueueItem = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= queue.length) return;
    if (inTauri) {
      void queueReorder(index, target);
    } else {
      setQueue((prev) => {
        const copy = [...prev];
        const [item] = copy.splice(index, 1);
        copy.splice(target, 0, item);
        return copy;
      });
    }
  };

  const handleRemoveQueueItem = (index: number) => {
    if (inTauri) {
      void queueRemove(index);
    } else {
      setQueue((prev) => prev.filter((_, i) => i !== index));
    }
  };

  const abState = abPoints.a === null ? 'off' : abPoints.b === null ? 'a-set' : 'active';
  const loopRange: [number, number] | null =
    abPoints.a !== null && abPoints.b !== null ? [abPoints.a, abPoints.b] : null;
  const activeCoverUrl = currentTrack?.coverHash ? coverUrls[currentTrack.coverHash] : null;
  const activeIsLiked = Boolean(currentTrack && likedIds.has(currentTrack.id));
  const staticPlaylists = useMemo(
    () => playlists.filter((p) => !p.isSmart),
    [playlists],
  );
  const npQualityLabel = currentTrack
    ? currentTrack.lossless
      ? `${currentTrack.codec} · Lossless`
      : `${currentTrack.codec} · ${currentTrack.bitrateKbps} kbps`
    : '';
  const waveformStatusLabel = studioMode
    ? crossfadeMs > 0
      ? `CROSSFADE ${(crossfadeMs / 1000).toFixed(0)}s · RG ${replayGain.toUpperCase()}`
      : `GAPLESS · RG ${replayGain.toUpperCase()}`
    : undefined;

  return (
    <div className="app-shell">
      <Titlebar
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        theme={theme}
        onToggleTheme={() => setTheme((t) => (t === 'paper' ? 'espresso' : 'paper'))}
        studioMode={studioMode}
        onToggleStudioMode={() => {
          setStudioMode((s) => {
            const next = !s;
            showToast(next ? 'Studio Mode on' : 'Simple Mode on');
            return next;
          });
        }}
        onOpenShortcuts={() => setShortcutsOpen(true)}
        isPlaying={isPlaying}
        miniMode={miniMode}
        onToggleMiniMode={handleToggleMiniMode}
      />

      {miniMode && currentTrack ? (
        <MiniPlayer
          track={currentTrack}
          coverDataUrl={activeCoverUrl}
          isPlaying={isPlaying}
          positionSec={positionSec}
          onTogglePlay={handleTogglePlay}
          onPrev={handlePrev}
          onNext={handleNext}
          onExpand={handleToggleMiniMode}
        />
      ) : (
        <>
          <main className="workspace-body">
            {activeSection === 'now-playing' &&
              (!currentTrack ? (
                <section className="editorial-page" style={{ justifyContent: 'center', maxWidth: 680 }}>
                  <div className="track-kicker">
                    <span>{studioMode ? 'PLINTH / LOCAL HI-FI ARCHIVE' : 'WELCOME TO PLINTH'}</span>
                  </div>
                  <h1 className="page-title">
                    {studioMode ? 'Your listening deck is ready.' : 'Add your music to start listening.'}
                  </h1>
                  <p className="font-editorial" style={{ fontSize: 20, color: 'var(--text-secondary)', margin: 0 }}>
                    Pick songs or a folder from your device — FLAC, MP3, M4A, WAV, OGG, and more work right away with album art and lyrics.
                  </p>
                  <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap' }}>
                    <button type="button" className="mech-btn is-primary" onClick={() => void handleImportFiles()}>
                      <Upload size={14} />
                      <span>IMPORT FILES</span>
                    </button>
                    <button type="button" className="mech-btn" onClick={() => void handleAddFolders()}>
                      <FolderPlus size={14} />
                      <span>ADD MUSIC FOLDER</span>
                    </button>
                    <button
                      type="button"
                      className="mech-btn"
                      onClick={() =>
                        void seedDemoTrack().then(async (trk) => {
                          await refreshLibrary();
                          selectTrack(trk.id, false);
                        })
                      }
                    >
                      <Disc3 size={14} />
                      <span>LOAD DEMO TRACK</span>
                    </button>
                    <button type="button" className="mech-btn" onClick={() => setActiveSection('library')}>
                      <span>OPEN LIBRARY</span>
                    </button>
                  </div>
                </section>
              ) : (
                <div className="now-playing-stage">
                  <div className="stage-primary">
                    <div className="stage-header-meta">
                      <span>
                        {studioMode
                          ? currentTrack.catalogNo
                          : `${currentTrack.album}${currentTrack.year ? ` · ${currentTrack.year}` : ''}`}
                      </span>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        {inTauri && (
                          <button
                            type="button"
                            className="hardware-pill"
                            onClick={() => setEditingTrack(currentTrack)}
                          >
                            <Pencil size={10} />
                            <span>{studioMode ? 'Edit Tags' : 'Edit Info'}</span>
                          </button>
                        )}
                        <span>
                          TRACK{' '}
                          {String(
                            (() => {
                              const qIdx = queue.findIndex((t) => t.id === currentTrack.id);
                              return qIdx >= 0 ? qIdx + 1 : currentTrack.trackNumber;
                            })(),
                          ).padStart(2, '0')}{' '}
                          / {String(queue.length).padStart(2, '0')}
                        </span>
                        <button
                          type="button"
                          className="hardware-pill mobile-sheet-trigger"
                          onClick={() => setMobileRailOpen(true)}
                        >
                          <ListMusic size={11} />
                          <span>{studioMode ? 'Queue & DSP' : 'Queue & Sound'}</span>
                        </button>
                      </div>
                    </div>

                    <div className="sleeve-deck-row">
                      <SleeveArtwork
                        track={currentTrack}
                        coverDataUrl={activeCoverUrl}
                        showStamp={studioMode}
                        onSwipeNext={handleNext}
                        onSwipePrev={handlePrev}
                      />

                      <div className="track-dossier">
                        <div className="track-kicker">
                          <span>
                            {studioMode
                              ? isPlaying
                                ? 'SIGNAL ACTIVE'
                                : 'DECK STANDBY'
                              : isPlaying
                                ? 'PLAYING'
                                : 'PAUSED'}
                          </span>
                          <span>·</span>
                          <span>{currentTrack.genre}</span>
                        </div>

                        <div>
                          <h1 className="track-title">{currentTrack.title}</h1>
                          <p className="track-subtitle">
                            <button
                              type="button"
                              className="inline-link-btn"
                              onClick={() => handleOpenArtistInLibrary(currentTrack.artist)}
                              title={`View ${currentTrack.artist} in Library`}
                            >
                              {currentTrack.artist}
                            </button>
                            {' — '}
                            <button
                              type="button"
                              className="inline-link-btn"
                              onClick={() =>
                                handleOpenAlbumInLibrary(currentTrack.album, currentTrack.artist)
                              }
                              title={`View ${currentTrack.album} in Library`}
                            >
                              {currentTrack.album}
                            </button>
                            {currentTrack.year ? ` (${currentTrack.year})` : ''}
                          </p>
                        </div>

                        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                          {!currentTrack.id.startsWith('remote::') && (
                            <>
                              <button
                                type="button"
                                className={`hardware-pill ${activeIsLiked ? 'is-liked' : ''}`}
                                onClick={() => handleToggleLike(currentTrack.id)}
                                aria-pressed={activeIsLiked}
                                title={activeIsLiked ? 'Remove from Liked (L)' : 'Save to Liked (L)'}
                              >
                                <Heart size={11} fill={activeIsLiked ? 'currentColor' : 'none'} />
                                <span>{activeIsLiked ? 'Liked' : 'Like'}</span>
                              </button>

                              <div className="popover-anchor" ref={npPlaylistRef}>
                                <button
                                  type="button"
                                  className="hardware-pill"
                                  onClick={() => setNpPlaylistOpen((v) => !v)}
                                >
                                  <Plus size={11} />
                                  <span>Playlist</span>
                                </button>
                                {npPlaylistOpen && (
                                  <div className="popover-menu" style={{ left: 0, right: 'auto' }}>
                                    {staticPlaylists.length === 0 ? (
                                      <div
                                        className="font-mono"
                                        style={{ padding: '6px 10px', fontSize: 10, color: 'var(--text-tertiary)' }}
                                      >
                                        No custom playlists yet.
                                      </div>
                                    ) : (
                                      staticPlaylists.map((pl) => (
                                        <button
                                          key={pl.id}
                                          type="button"
                                          className="popover-item"
                                          onClick={() => {
                                            void handleAddTrackToPlaylist(
                                              pl.id,
                                              pl.name,
                                              currentTrack.id,
                                            );
                                            setNpPlaylistOpen(false);
                                          }}
                                        >
                                          <span className="popover-item-left">{pl.name}</span>
                                          <span
                                            className="font-mono"
                                            style={{ fontSize: 10, color: 'var(--text-tertiary)' }}
                                          >
                                            {pl.trackCount}
                                          </span>
                                        </button>
                                      ))
                                    )}
                                    <div className="popover-sep" />
                                    <button
                                      type="button"
                                      className="popover-item"
                                      onClick={() => {
                                        setNpPlaylistOpen(false);
                                        setActiveSection('library');
                                      }}
                                    >
                                      <span className="popover-item-left">
                                        <Check size={11} />
                                        <span>Manage Playlists in Library</span>
                                      </span>
                                    </button>
                                  </div>
                                )}
                              </div>
                            </>
                          )}

                          {!studioMode && (
                            <button
                              type="button"
                              className={`hardware-pill ${showTrackSpecs ? 'is-active' : ''}`}
                              onClick={() => setShowTrackSpecs((v) => !v)}
                              title="Show or hide technical audio details"
                            >
                              <span>{npQualityLabel}</span>
                            </button>
                          )}
                        </div>

                        {(studioMode || showTrackSpecs) && (
                          <div className="tech-spec-grid">
                            <div className="tech-spec-cell">
                              <span className="tech-spec-label">Codec</span>
                              <span className="tech-spec-value">
                                {currentTrack.codec}{' '}
                                {currentTrack.lossless ? 'LOSSLESS' : 'LOSSY'}
                              </span>
                            </div>
                            <div className="tech-spec-cell">
                              <span className="tech-spec-label">Resolution</span>
                              <span className="tech-spec-value">
                                {(currentTrack.sampleRateHz / 1000).toFixed(1)} kHz
                                {currentTrack.bitDepth ? ` / ${currentTrack.bitDepth}-bit` : ''}
                              </span>
                            </div>
                            <div className="tech-spec-cell">
                              <span className="tech-spec-label">Bitrate</span>
                              <span className="tech-spec-value">{currentTrack.bitrateKbps} kbps</span>
                            </div>
                            <div className="tech-spec-cell">
                              <span className="tech-spec-label">Tempo / Gain</span>
                              <span className="tech-spec-value">
                                {currentTrack.bpm ?? '—'} BPM · {currentTrack.replayGainDb.toFixed(1)} dB
                              </span>
                            </div>
                          </div>
                        )}
                      </div>
                    </div>

                    <div className="hardware-console">
                      <WaveformScrubber
                        peaks={currentTrack.waveform}
                        positionSec={positionSec}
                        durationSec={currentTrack.durationSec}
                        onSeek={handleSeek}
                        loopRange={loopRange}
                        statusLabel={waveformStatusLabel}
                      />

                      <div className={`console-controls-row ${studioMode ? '' : 'is-simple'}`}>
                        <TransportDeck
                          isPlaying={isPlaying}
                          shuffle={shuffle}
                          repeatMode={repeatMode}
                          abState={abState}
                          showAbLoop={studioMode}
                          onTogglePlay={handleTogglePlay}
                          onPrev={handlePrev}
                          onNext={handleNext}
                          onToggleShuffle={() => {
                            const next = !shuffle;
                            setShuffle(next);
                            if (inTauri) void setNativeShuffle(next);
                            showToast(next ? 'Shuffle on' : 'Shuffle off');
                          }}
                          onToggleRepeat={handleCycleRepeat}
                          onCycleAbLoop={handleCycleAbLoop}
                        />

                        {studioMode && (
                          <VuMeter
                            leftDb={vu.left}
                            rightDb={vu.right}
                            leftPeakDb={vu.leftPeak}
                            rightPeakDb={vu.rightPeak}
                          />
                        )}

                        <PrecisionFader
                          label={studioMode ? 'Output Gain' : 'Volume'}
                          value={volumeDb}
                          min={-48}
                          max={0}
                          step={0.5}
                          defaultValue={-6}
                          unit={studioMode ? ' dB' : undefined}
                          ticks={studioMode ? ['-48', '-24', '-12', '-6', '0 dB'] : undefined}
                          formatValue={studioMode ? undefined : (v) => `${dbToPercent(v)}%`}
                          muted={muted}
                          onToggleMute={handleToggleMute}
                          onChange={handleVolumeChange}
                        />
                      </div>
                    </div>
                  </div>

                  <EditorialRail
                    openMobile={mobileRailOpen}
                    studioMode={studioMode}
                    onCloseMobile={() => setMobileRailOpen(false)}
                    activeTab={railTab}
                    onChangeTab={setRailTab}
                    queue={queue}
                    currentTrack={currentTrack}
                    positionSec={positionSec}
                    lyrics={trackLyrics}
                    canImportLyrics={inTauri && !currentTrack.id.startsWith('remote::')}
                    fetchingLyrics={fetchingLyrics}
                    lyricsError={lyricsError}
                    onImportLyrics={() => void handleImportTrackLyrics()}
                    onFetchLyricsOnline={() => void handleFetchLyricsOnline(currentTrack.id)}
                    onSelectTrack={(id) => selectTrack(id, false)}
                    onMoveQueueItem={handleMoveQueueItem}
                    onRemoveQueueItem={handleRemoveQueueItem}
                    onClearQueue={handleClearQueue}
                    onSaveQueuePlaylist={async (name) => {
                      if (inTauri) {
                        await saveQueueAsPlaylist(name);
                        await refreshLibrary();
                      }
                      showToast(`Saved queue as "${name}"`);
                    }}
                    onSeek={handleSeek}
                    speedPitchMode={speedPitchMode}
                    onChangeSpeedPitchMode={(mode) => {
                      setSpeedPitchMode(mode);
                      if (inTauri) void setNativeSpeedPitchMode(mode);
                    }}
                    speed={speed}
                    onChangeSpeed={(s) => {
                      setSpeed(s);
                      if (inTauri) void setNativeSpeed(s);
                    }}
                    pitchSemitones={pitchSemitones}
                    onChangePitch={(p) => {
                      setPitchSemitones(p);
                      if (inTauri) void setNativePitchSemitones(p);
                    }}
                    replayGain={replayGain}
                    onChangeReplayGain={(rg) => {
                      setReplayGain(rg);
                      if (inTauri) void setNativeReplayGainMode(rg);
                    }}
                    crossfadeMs={crossfadeMs}
                    onChangeCrossfadeMs={(ms) => {
                      setCrossfadeMs(ms);
                      if (inTauri) void setNativeCrossfadeMs(ms);
                    }}
                    eqConfig={eqConfig}
                    eqPresets={eqPresets}
                    activeEqPreset={activeEqPreset}
                    onSelectEqPreset={handleSelectEqPreset}
                    onOpenEqRack={() => setEqRackOpen(true)}
                    sleepTimerStatus={sleepTimerStatus}
                    activeSleepMinutes={activeSleepMinutes}
                    onChangeSleepTimer={handleSleepTimerChange}
                  />
                </div>
              ))}

            {activeSection === 'library' && (
              <LibraryView
                isTauri={inTauri}
                studioMode={studioMode}
                tracks={filteredTracks}
                allTracks={libraryTracks}
                likedIds={likedIds}
                recentlyPlayed={recentlyPlayed}
                albums={albums}
                artists={artists}
                folderSummaries={folderSummaries}
                watchedFolders={watchedFolders}
                playlists={playlists}
                coverUrls={coverUrls}
                selectedFolder={selectedFolder}
                folderTracks={folderTracks}
                selectedPlaylist={selectedPlaylist}
                playlistTracks={playlistTracks}
                scanProgress={scanProgress}
                scanning={scanning}
                importing={importing}
                importStatus={importStatus}
                importNotice={importNotice}
                autoEnrich={autoEnrich}
                enrichingTrackId={enrichingTrackId}
                currentTrackId={currentTrack?.id ?? ''}
                searchFocusSignal={searchFocusSignal}
                browseRequest={browseRequest}
                onConsumeSearchFocus={() => setSearchFocusSignal(0)}
                onConsumeBrowseRequest={() => setBrowseRequest(null)}
                onDismissNotice={() => setImportNotice(null)}
                onSearch={handleSearch}
                onPlayList={handlePlayList}
                onOpenNowPlaying={() => setActiveSection('now-playing')}
                onToggleLike={handleToggleLike}
                onQueuePlayNext={(id) => {
                  if (inTauri) void queuePlayNext(id);
                  else {
                    const found = libraryTracks.find((t) => t.id === id);
                    if (found) {
                      setQueue((prev) => {
                        const idx = prev.findIndex((t) => t.id === currentTrackId);
                        const copy = [...prev];
                        copy.splice(idx >= 0 ? idx + 1 : copy.length, 0, found);
                        return copy;
                      });
                    }
                  }
                  showToast('Playing next');
                }}
                onQueueAdd={(id) => {
                  if (inTauri) void queueAdd(id);
                  else {
                    const found = libraryTracks.find((t) => t.id === id);
                    if (found) setQueue((prev) => [...prev, found]);
                  }
                  showToast('Added to queue');
                }}
                onQueueList={(list) => {
                  if (inTauri) {
                    for (const t of list) void queueAdd(t.id);
                  } else {
                    setQueue((prev) => [...prev, ...list]);
                  }
                  showToast(`Added ${list.length} songs to queue`);
                }}
                onEditTrackTags={(track) => setEditingTrack(track)}
                onAutoEnrichTrack={(id) => void handleEnrichTrack(id)}
                onImportFiles={() => void handleImportFiles()}
                onAddFolders={() => void handleAddFolders()}
                onQuickImportMusicDir={() => void handleQuickImportMusicDir()}
                onToggleAutoEnrich={() => setAutoEnrich((v) => !v)}
                onRemoveFolder={(f) => void handleRemoveFolder(f)}
                onRescan={() => void handleRescan()}
                onSeedDemo={() =>
                  void seedDemoTrack().then(async (trk) => {
                    await refreshLibrary();
                    selectTrack(trk.id, false);
                    setActiveSection('now-playing');
                  })
                }
                onOpenFolder={(f) => void handleOpenFolder(f)}
                onOpenPlaylist={(pl) => void handleOpenPlaylist(pl)}
                onLoadAlbumTracks={async (album, artist) => {
                  if (inTauri) {
                    const rows = await getAlbumTracks(album, artist);
                    return rows.map((t, idx) => toDisplayTrack(t, idx));
                  }
                  return libraryTracks.filter(
                    (t) =>
                      t.album.toLowerCase() === album.toLowerCase() &&
                      t.artist.toLowerCase() === artist.toLowerCase(),
                  );
                }}
                onLoadArtistTracks={async (artist) => {
                  if (inTauri) {
                    const rows = await getArtistTracks(artist);
                    return rows.map((t, idx) => toDisplayTrack(t, idx));
                  }
                  return libraryTracks.filter(
                    (t) => t.artist.toLowerCase() === artist.toLowerCase(),
                  );
                }}
                onEnsureCover={(hash) => {
                  if (!inTauri || coverUrlsRef.current[hash]) return;
                  void getCoverDataUrl(hash).then((url) => {
                    if (url) setCoverUrls((prev) => ({ ...prev, [hash]: url }));
                  });
                }}
                onCreateStaticPlaylist={handleCreateStaticPlaylist}
                onCreateSmartPlaylist={async (name: string, spec: SmartPlaylistSpec) => {
                  if (!inTauri) return;
                  await createSmartPlaylist(name, spec);
                  await refreshLibrary();
                  showToast(`Created "${name}"`);
                }}
                onDeletePlaylist={async (id: string) => {
                  if (!inTauri) {
                    setPreviewPlaylistTracks((prev) => {
                      const next = { ...prev };
                      delete next[id];
                      return next;
                    });
                    setPlaylists((prev) => prev.filter((p) => p.id !== id));
                    setSelectedPlaylist((prev) => (prev && prev.id === id ? null : prev));
                    showToast('Playlist deleted');
                    return;
                  }
                  await deletePlaylist(id);
                  await refreshLibrary();
                  showToast('Playlist deleted');
                }}
                onRenamePlaylist={async (id: string, name: string) => {
                  if (inTauri) {
                    await renamePlaylist(id, name);
                    await refreshLibrary();
                    setSelectedPlaylist((prev) => (prev && prev.id === id ? { ...prev, name } : prev));
                  } else {
                    setPlaylists((prev) => prev.map((p) => (p.id === id ? { ...p, name } : p)));
                    setSelectedPlaylist((prev) => (prev && prev.id === id ? { ...prev, name } : prev));
                  }
                  showToast(`Renamed to "${name}"`);
                }}
                onAddTrackToPlaylist={handleAddTrackToPlaylist}
                onRemoveTrackFromPlaylist={async (playlistId: string, trackId: string) => {
                  if (inTauri) {
                    await removeTrackFromPlaylist(playlistId, trackId);
                    await refreshLibrary();
                    const rows = await getPlaylistTracks(playlistId);
                    setPlaylistTracks(rows.map((t, idx) => toDisplayTrack(t, idx)));
                  } else {
                    setPreviewPlaylistTracks((prev) => {
                      const nextIds = (prev[playlistId] ?? []).filter((id) => id !== trackId);
                      setPlaylists((pls) =>
                        pls.map((p) => (p.id === playlistId ? { ...p, trackCount: nextIds.length } : p)),
                      );
                      const byId = new Map(libraryTracks.map((t) => [t.id, t]));
                      setPlaylistTracks(
                        nextIds.map((id) => byId.get(id)).filter((t): t is DisplayTrack => Boolean(t)),
                      );
                      return { ...prev, [playlistId]: nextIds };
                    });
                  }
                  showToast('Removed from playlist');
                }}
              />
            )}

            {activeSection === 'stats' && (
              <StatsView
                isTauri={inTauri}
                studioMode={studioMode}
                onPlayTrack={(id) => {
                  selectTrack(id, false);
                  showToast('Playing song');
                }}
              />
            )}

            {activeSection === 'sync' && (
              <SyncView
                isTauri={inTauri}
                studioMode={studioMode}
                targetOs={targetOs}
                onTrackMirrored={() => void refreshLibrary()}
                onStreamStarted={() => setActiveSection('now-playing')}
              />
            )}
          </main>

          {activeSection !== 'now-playing' && currentTrack && (
            <PersistentPlayerBar
              track={currentTrack}
              coverDataUrl={activeCoverUrl}
              isPlaying={isPlaying}
              isLiked={activeIsLiked}
              positionSec={positionSec}
              volumeDb={volumeDb}
              muted={muted}
              studioMode={studioMode}
              onTogglePlay={handleTogglePlay}
              onPrev={handlePrev}
              onNext={handleNext}
              onSeek={handleSeek}
              onToggleLike={() => handleToggleLike(currentTrack.id)}
              onToggleMute={handleToggleMute}
              onChangeVolumeDb={handleVolumeChange}
              onOpenNowPlaying={() => setActiveSection('now-playing')}
            />
          )}

          <nav className="mobile-bottom-nav" aria-label="Mobile navigation">
            {(
              [
                ['now-playing', studioMode ? 'Deck' : 'Playing', Disc3],
                ['library', 'Library', Library],
                ['stats', 'Stats', BarChart2],
                ['sync', 'Devices', Radio],
              ] as const
            ).map(([id, label, Icon]) => (
              <button
                key={id}
                type="button"
                className={`mobile-nav-btn ${activeSection === id ? 'is-active' : ''}`}
                onClick={() => setActiveSection(id)}
              >
                <Icon size={16} />
                <span>{label}</span>
              </button>
            ))}
          </nav>
        </>
      )}

      <EqualizerRack
        open={eqRackOpen}
        studioMode={studioMode}
        config={eqConfig}
        presets={eqPresets}
        activePresetName={activeEqPreset}
        onClose={() => setEqRackOpen(false)}
        onChangeConfig={handleUpdateEq}
        onSelectPreset={handleSelectEqPreset}
        onSavePreset={(name) => void handleSaveEqPreset(name)}
        onDeletePreset={(name) => void handleDeleteEqPreset(name)}
      />

      <TagEditorModal
        track={editingTrack}
        studioMode={studioMode}
        initialComment={editingTrackComment}
        onClose={() => setEditingTrack(null)}
        onSave={handleSaveTags}
        onApplyOnlineMatch={handleEnrichTrack}
      />

      <ShortcutsModal open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />

      <ToastBanner message={toast} />

      {isDraggingFiles && (
        <div className="drop-overlay" aria-live="polite">
          <div className="drop-overlay-card">
            <div className="track-kicker">
              <span>PLINTH / LOCAL ARCHIVE INGEST</span>
            </div>
            <div className="font-editorial" style={{ fontSize: 28 }}>
              Drop Audio Files, Folders, or .LRC Lyrics to Import
            </div>
            <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
              {autoEnrich
                ? 'Auto-Tag ON: Missing cover art, artist & album metadata will be fetched online.'
                : 'Auto-Tag OFF: Importing local tags only.'}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
