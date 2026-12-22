import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { BarChart2, Disc3, FolderPlus, Library, ListMusic, Pencil, Radio, Upload } from 'lucide-react';
import { EditorialRail, type RailTab } from './components/EditorialRail';
import { EqualizerRack } from './components/EqualizerRack';
import { MiniPlayer } from './components/MiniPlayer';
import { PrecisionFader } from './components/PrecisionFader';
import { SleeveArtwork, type DisplayTrack } from './components/SleeveArtwork';
import { TagEditorModal } from './components/TagEditorModal';
import { Titlebar, type NavSection, type ThemeMode } from './components/Titlebar';
import { TransportDeck } from './components/TransportDeck';
import { VuMeter } from './components/VuMeter';
import { WaveformScrubber } from './components/WaveformScrubber';
import { MOCK_TRACKS, type MockTrack } from './data/mockCatalog';
import {
  createSmartPlaylist,
  deleteEqPreset,
  deletePlaylist,
  enrichTrackMetadata,
  fetchAppStatus,
  fetchTrackLyricsOnline,
  getAlbums,
  getArtists,
  getCoverDataUrl,
  getEqConfig,
  getFolderSummaries,
  getPlaybackState,
  getPlaylistTracks,
  getQueue,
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
  onVuUpdate,
  onWaveformReady,
  onWindowFileDrop,
  pickAudioFiles,
  pickLyricsFile,
  pickMusicFolders,
  playTrack,
  prevTrack,
  queueAdd,
  queuePlayNext,
  queueRemove,
  queueReorder,
  removeMusicFolder,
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
  setRepeatMode,
  setReplayGainMode as setNativeReplayGainMode,
  setShuffle as setNativeShuffle,
  setSleepTimer as setNativeSleepTimer,
  setSpeed as setNativeSpeed,
  setSpeedPitchMode as setNativeSpeedPitchMode,
  setVolumeDb as setNativeVolumeDb,
  togglePlay,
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
  type ReplayGainMode,
  type ScanProgressPayload,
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
    name: 'Warm Tape',
    preampDb: -1.5,
    bands: [2.5, 2.0, 1.2, 0.5, 0, -0.5, -0.8, -1.2, -1.8, -2.5].map((gainDb, i) => ({
      freqHz: DEFAULT_EQ_CONFIG.bands[i].freqHz,
      gainDb,
      q: 1.414,
    })),
    builtIn: true,
  },
];

const VARIANTS: MockTrack['sleeveVariant'][] = ['monolith', 'concentric', 'meridian', 'grid'];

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
  };
}

export function App() {
  const inTauri = isTauriRuntime();
  const [theme, setTheme] = useState<ThemeMode>('paper');
  const [activeSection, setActiveSection] = useState<NavSection>('now-playing');
  const [miniMode, setMiniMode] = useState(false);
  const [railTab, setRailTab] = useState<RailTab>('queue');
  const [mobileRailOpen, setMobileRailOpen] = useState(false);

  const [libraryTracks, setLibraryTracks] = useState<DisplayTrack[]>(() =>
    inTauri ? [] : MOCK_TRACKS.map((t) => ({ ...t })),
  );
  const [filteredTracks, setFilteredTracks] = useState<DisplayTrack[]>(() =>
    inTauri ? [] : MOCK_TRACKS.map((t) => ({ ...t })),
  );
  const [albums, setAlbums] = useState<AlbumSummary[]>([]);
  const [artists, setArtists] = useState<ArtistSummary[]>([]);
  const [folderSummaries, setFolderSummaries] = useState<FolderSummary[]>([]);
  const [watchedFolders, setWatchedFolders] = useState<string[]>([]);
  const [playlists, setPlaylists] = useState<PlaylistDetail[]>([]);
  const [selectedFolder, setSelectedFolder] = useState<string | null>(null);
  const [folderTracks, setFolderTracks] = useState<DisplayTrack[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<PlaylistDetail | null>(null);
  const [playlistTracks, setPlaylistTracks] = useState<DisplayTrack[]>([]);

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
    inTauri ? [] : MOCK_TRACKS.map((t) => ({ ...t })),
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
  const [volumeDb, setVolumeDb] = useState(-6.0);
  const [muted, setMuted] = useState(false);
  const [shuffle, setShuffle] = useState(false);
  const [repeatOne, setRepeatOne] = useState(false);

  const [abPoints, setAbPoints] = useState<{ a: number | null; b: number | null }>({
    a: null,
    b: null,
  });

  const [speedPitchMode, setSpeedPitchMode] = useState<SpeedPitchMode>('varispeed');
  const [speed, setSpeed] = useState(1.0);
  const [pitchSemitones, setPitchSemitones] = useState(0);
  const [replayGain, setReplayGain] = useState<ReplayGainMode>('track');
  const [crossfadeMs, setCrossfadeMs] = useState(0);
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

  const refreshLibrary = useCallback(async () => {
    if (!inTauri) return;
    const [trks, albs, arts, dirs, folders, pls, qs] = await Promise.all([
      getTracks(),
      getAlbums(),
      getArtists(),
      getFolderSummaries(),
      listMusicFolders(),
      listPlaylists(),
      getQueue(),
    ]);
    const display = trks.map((t, idx) => toDisplayTrack(t, idx));
    setLibraryTracks(display);
    setFilteredTracks(display);
    setAlbums(albs);
    setArtists(arts);
    setFolderSummaries(dirs);
    setWatchedFolders(folders);
    setPlaylists(pls);
    const qDisplay = qs.tracks.map((t, idx) => toDisplayTrack(t, idx));
    setQueue(qDisplay);
    setShuffle(qs.shuffle);
    setRepeatOne(qs.repeatMode === 'one');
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

    void refreshLibrary();
    void getEqConfig().then(setEqConfig);
    void listEqPresets().then(setEqPresets);
    void getSleepTimer().then(setSleepTimerStatus);
    void getPlaybackState().then((snap) => {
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
    });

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
        setRepeatOne(qs.repeatMode === 'one');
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
      onSleepTimerUpdate(setSleepTimerStatus),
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
      }
    },
    [inTauri],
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
          if (repeatOne) return 0;
          const idx = queue.findIndex((t) => t.id === currentTrack.id);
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
    repeatOne,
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
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;

      if (e.code === 'Space') {
        e.preventDefault();
        handleTogglePlay();
      } else if (e.key === 'ArrowRight' && currentTrack) {
        handleSeek(Math.min(currentTrack.durationSec, positionSec + 5));
      } else if (e.key === 'ArrowLeft') {
        handleSeek(Math.max(0, positionSec - 5));
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        const nextVol = Math.min(0, Number((volumeDb + 1.5).toFixed(1)));
        setVolumeDb(nextVol);
        if (inTauri) void setNativeVolumeDb(nextVol);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        const nextVol = Math.max(-48, Number((volumeDb - 1.5).toFixed(1)));
        setVolumeDb(nextVol);
        if (inTauri) void setNativeVolumeDb(nextVol);
      } else if (e.key === 'n' || e.key === 'N') {
        handleNext();
      } else if (e.key === 'p' || e.key === 'P') {
        handlePrev();
      } else if (e.key === 't' || e.key === 'T') {
        setTheme((prev) => (prev === 'paper' ? 'espresso' : 'paper'));
      } else if (e.key === 'm' || e.key === 'M') {
        setMuted((prev) => {
          const next = !prev;
          if (inTauri) void setNativeMuted(next);
          return next;
        });
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    inTauri,
    currentTrack,
    positionSec,
    volumeDb,
    handleTogglePlay,
    handleSeek,
    handleNext,
    handlePrev,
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

  return (
    <div className="app-shell">
      <Titlebar
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        theme={theme}
        onToggleTheme={() => setTheme((t) => (t === 'paper' ? 'espresso' : 'paper'))}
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
                    <span>PLINTH / LOCAL HI-FI ARCHIVE</span>
                  </div>
                  <h1 className="page-title">Your listening deck is ready.</h1>
                  <p className="font-editorial" style={{ fontSize: 20, color: 'var(--text-secondary)', margin: 0 }}>
                    Add a local music folder containing FLAC, WAV, ALAC, MP3, M4A, OGG, or Opus files to index tags, cover art, and waveforms.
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
                      <span>{currentTrack.catalogNo}</span>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                        {inTauri && (
                          <button
                            type="button"
                            className="hardware-pill"
                            onClick={() => setEditingTrack(currentTrack)}
                          >
                            <Pencil size={10} />
                            <span>Edit Tags</span>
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
                          <span>Queue &amp; DSP</span>
                        </button>
                      </div>
                    </div>

                    <div className="sleeve-deck-row">
                      <SleeveArtwork
                        track={currentTrack}
                        coverDataUrl={activeCoverUrl}
                        onSwipeNext={handleNext}
                        onSwipePrev={handlePrev}
                      />

                      <div className="track-dossier">
                        <div className="track-kicker">
                          <span>{isPlaying ? 'SIGNAL ACTIVE' : 'DECK STANDBY'}</span>
                          <span>·</span>
                          <span>{currentTrack.genre}</span>
                        </div>

                        <div>
                          <h1 className="track-title">{currentTrack.title}</h1>
                          <p className="track-subtitle">
                            {currentTrack.artist} — {currentTrack.album}
                            {currentTrack.year ? ` (${currentTrack.year})` : ''}
                          </p>
                        </div>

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
                      </div>
                    </div>

                    <div className="hardware-console">
                      <WaveformScrubber
                        peaks={currentTrack.waveform}
                        positionSec={positionSec}
                        durationSec={currentTrack.durationSec}
                        onSeek={handleSeek}
                        loopRange={loopRange}
                      />

                      <div className="console-controls-row">
                        <TransportDeck
                          isPlaying={isPlaying}
                          shuffle={shuffle}
                          repeatOne={repeatOne}
                          abState={abState}
                          onTogglePlay={handleTogglePlay}
                          onPrev={handlePrev}
                          onNext={handleNext}
                          onToggleShuffle={() => {
                            const next = !shuffle;
                            setShuffle(next);
                            if (inTauri) void setNativeShuffle(next);
                          }}
                          onToggleRepeat={() => {
                            const next = !repeatOne;
                            setRepeatOne(next);
                            if (inTauri) void setRepeatMode(next ? 'one' : 'off');
                          }}
                          onCycleAbLoop={handleCycleAbLoop}
                        />

                        <VuMeter
                          leftDb={vu.left}
                          rightDb={vu.right}
                          leftPeakDb={vu.leftPeak}
                          rightPeakDb={vu.rightPeak}
                        />

                        <PrecisionFader
                          label="Output Gain"
                          value={volumeDb}
                          min={-48}
                          max={0}
                          step={0.5}
                          unit=" dB"
                          ticks={['-48', '-24', '-12', '-6', '0 dB']}
                          muted={muted}
                          onToggleMute={() => {
                            const next = !muted;
                            setMuted(next);
                            if (inTauri) void setNativeMuted(next);
                          }}
                          onChange={(v) => {
                            if (muted) {
                              setMuted(false);
                              if (inTauri) void setNativeMuted(false);
                            }
                            setVolumeDb(v);
                            if (inTauri) void setNativeVolumeDb(v);
                          }}
                        />
                      </div>
                    </div>
                  </div>

                  <EditorialRail
                    openMobile={mobileRailOpen}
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
                    onSaveQueuePlaylist={async (name) => {
                      if (!inTauri) return;
                      await saveQueueAsPlaylist(name);
                      await refreshLibrary();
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
                    onChangeSleepTimer={(spec) => {
                      if (inTauri) {
                        void setNativeSleepTimer(spec).then(setSleepTimerStatus);
                      } else {
                        setSleepTimerStatus({
                          mode: spec.mode,
                          remainingSec: spec.mode === 'minutes' ? spec.minutes * 60 : null,
                        });
                      }
                    }}
                  />
                </div>
              ))}

            {activeSection === 'library' && (
              <LibraryView
                isTauri={inTauri}
                tracks={filteredTracks}
                albums={albums}
                artists={artists}
                folderSummaries={folderSummaries}
                watchedFolders={watchedFolders}
                playlists={playlists}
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
                onSearch={handleSearch}
                onPlayTrack={(id) => {
                  selectTrack(id, true);
                  setActiveSection('now-playing');
                }}
                onQueuePlayNext={(id) => {
                  if (inTauri) void queuePlayNext(id);
                }}
                onQueueAdd={(id) => {
                  if (inTauri) void queueAdd(id);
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
                onCreateSmartPlaylist={async (name: string, spec: SmartPlaylistSpec) => {
                  if (!inTauri) return;
                  await createSmartPlaylist(name, spec);
                  await refreshLibrary();
                }}
                onDeletePlaylist={async (id: string) => {
                  if (!inTauri) return;
                  await deletePlaylist(id);
                  await refreshLibrary();
                }}
              />
            )}

            {activeSection === 'stats' && <StatsView isTauri={inTauri} />}

            {activeSection === 'sync' && (
              <SyncView
                isTauri={inTauri}
                targetOs={targetOs}
                onTrackMirrored={() => void refreshLibrary()}
                onStreamStarted={() => setActiveSection('now-playing')}
              />
            )}
          </main>

          <nav className="mobile-bottom-nav" aria-label="Mobile navigation">
            {(
              [
                ['now-playing', 'Deck', Disc3],
                ['library', 'Library', Library],
                ['stats', 'Stats', BarChart2],
                ['sync', 'Sync', Radio],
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
        initialComment={editingTrackComment}
        onClose={() => setEditingTrack(null)}
        onSave={handleSaveTags}
        onApplyOnlineMatch={handleEnrichTrack}
      />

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
