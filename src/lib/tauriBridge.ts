import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import { open } from '@tauri-apps/plugin-dialog';

export type SpeedPitchMode = 'varispeed' | 'independent';
export type ReplayGainMode = 'off' | 'track' | 'album';
export type PlaybackStatus = 'stopped' | 'playing' | 'paused';
export type RepeatMode = 'off' | 'all' | 'one';

export interface AppStatus {
  appName: string;
  version: string;
  targetOs: string;
  defaultSpeedPitchMode: SpeedPitchMode;
}

export interface TrackMeta {
  id: string;
  path: string;
  folder: string;
  title: string;
  artist: string;
  album: string;
  albumArtist?: string | null;
  trackNumber?: number | null;
  discNumber?: number | null;
  year?: number | null;
  genre?: string | null;
  composer?: string | null;
  durationMs: number;
  codec: string;
  sampleRateHz: number;
  bitDepth?: number | null;
  bitrateKbps: number;
  lossless: boolean;
  bpm?: number | null;
  replayGainTrackDb?: number | null;
  replayGainAlbumDb?: number | null;
  coverHash?: string | null;
  sleeveTint?: string | null;
  addedAtUnix: number;
}

export interface AlbumSummary {
  id: string;
  title: string;
  artist: string;
  year?: number | null;
  trackCount: number;
  totalDurationMs: number;
  coverHash?: string | null;
  sleeveTint?: string | null;
}

export interface ArtistSummary {
  name: string;
  trackCount: number;
  albumCount: number;
  totalDurationMs: number;
}

export interface FolderSummary {
  folder: string;
  trackCount: number;
  totalDurationMs: number;
}

export interface ScanResult {
  scannedFiles: number;
  indexedTracks: number;
  removedTracks: number;
  coversCached: number;
}

export interface PlaybackSnapshot {
  status: PlaybackStatus;
  trackId?: string | null;
  positionMs: number;
  durationMs: number;
  volumeDb: number;
  muted: boolean;
  speed: number;
  pitchSemitones: number;
  speedPitchMode: SpeedPitchMode;
  replayGain: ReplayGainMode;
  crossfadeMs: number;
  gapless: boolean;
  eqEnabled: boolean;
}

export interface VuLevels {
  leftDb: number;
  rightDb: number;
  leftPeakDb: number;
  rightPeakDb: number;
}

export interface QueueSnapshot {
  tracks: TrackMeta[];
  currentIndex?: number | null;
  shuffle: boolean;
  repeatMode: RepeatMode;
}

export interface ScanProgressPayload {
  done: number;
  total: number;
}

export interface WaveformReadyPayload {
  trackId: string;
  peaks: number[];
}

export interface EqBand {
  freqHz: number;
  gainDb: number;
  q: number;
}

export interface EqConfig {
  enabled: boolean;
  preampDb: number;
  bands: EqBand[];
}

export interface EqPreset {
  name: string;
  preampDb: number;
  bands: EqBand[];
  builtIn: boolean;
}

export type SleepTimerSpec =
  | { mode: 'off' }
  | { mode: 'minutes'; minutes: number }
  | { mode: 'end_of_track' };

export interface SleepTimerStatus {
  mode: 'off' | 'minutes' | 'end_of_track' | string;
  remainingSec?: number | null;
}

export interface TrackLyrics {
  synced: { timeSec: number; text: string }[];
  unsynced?: string | null;
  comment?: string | null;
  source: string;
}

export interface TrackTagUpdate {
  title: string;
  artist: string;
  album: string;
  albumArtist?: string | null;
  trackNumber?: number | null;
  discNumber?: number | null;
  year?: number | null;
  genre?: string | null;
  composer?: string | null;
  bpm?: number | null;
  comment?: string | null;
  coverImagePath?: string | null;
}

export type SmartField =
  | 'codec'
  | 'lossless'
  | 'sampleRateHz'
  | 'bitrateKbps'
  | 'genre'
  | 'artist'
  | 'album'
  | 'title'
  | 'folder'
  | 'year'
  | 'addedWithinDays'
  | 'playCount';

export type SmartOp =
  | 'equals'
  | 'notEquals'
  | 'contains'
  | 'greaterThan'
  | 'lessThan'
  | 'atLeast'
  | 'atMost';

export interface SmartRule {
  field: SmartField;
  op: SmartOp;
  value: string;
}

export interface SmartPlaylistSpec {
  matchAll: boolean;
  rules: SmartRule[];
  limit?: number | null;
}

export interface PlaylistDetail {
  id: string;
  name: string;
  isSmart: boolean;
  rules?: SmartPlaylistSpec | null;
  trackCount: number;
  updatedAtUnix: number;
}

export type ListeningRange = 'today' | 'days7' | 'days30' | 'year' | 'all_time';

export interface RankedEntity {
  name: string;
  plays: number;
  listenedMs: number;
}

export interface RankedAlbum {
  title: string;
  artist: string;
  plays: number;
  listenedMs: number;
}

export interface RankedTrack {
  trackId: string;
  title: string;
  artist: string;
  album: string;
  plays: number;
  listenedMs: number;
}

export interface HeatmapDay {
  dateLabel: string;
  listenedMs: number;
  plays: number;
  level: number;
}

export interface BucketCount {
  label: string;
  count: number;
}

export interface LibraryHealth {
  totalTracks: number;
  losslessTracks: number;
  lossyTracks: number;
  losslessRatioPct: number;
  codecBreakdown: BucketCount[];
  sampleRateBreakdown: BucketCount[];
  bitrateBreakdown: BucketCount[];
}

export interface RecapCard {
  periodLabel: string;
  periodKind: string;
  totalHours: number;
  tracksPlayed: number;
  topArtist?: string | null;
  topAlbum?: string | null;
  topTrack?: string | null;
  topGenre?: string | null;
  losslessPct: number;
}

export interface ListeningStatsReport {
  range: ListeningRange;
  totalListenedMs: number;
  tracksPlayed: number;
  completedPlays: number;
  skippedPlays: number;
  currentStreakDays: number;
  longestStreakDays: number;
  activeWeeks: number;
  peakHour: number;
  hourlyClock: number[];
  heatmapDays: HeatmapDay[];
  topArtists: RankedEntity[];
  topAlbums: RankedAlbum[];
  topTracks: RankedTrack[];
  topGenres: RankedEntity[];
  libraryHealth: LibraryHealth;
  recaps: RecapCard[];
}

export interface SyncNodeInfo {
  deviceId: string;
  name: string;
  platform: string;
  address: string;
  port: number;
  pin: string;
  expiresAtUnix: number;
  qrSvg: string;
}

export interface LanPeer {
  deviceId: string;
  name: string;
  platform: string;
  address: string;
  port: number;
  paired: boolean;
  online: boolean;
  lastSeenUnix: number;
}

export interface MergeSummary {
  playlistsUpdated: number;
  sessionsInserted: number;
  sessionsSkipped: number;
}

export interface RemoteTrackInfo {
  id: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  codec: string;
  sampleRateHz: number;
  bitDepth?: number | null;
  bitrateKbps: number;
  lossless: boolean;
  fileName: string;
  replayGainTrackDb?: number | null;
  replayGainAlbumDb?: number | null;
}

export interface MirrorProgressPayload {
  trackId: string;
  downloadedBytes: number;
  totalBytes: number;
}

export interface OnlineMetadataMatch {
  title: string;
  artist: string;
  album: string;
  albumArtist?: string | null;
  trackNumber?: number | null;
  discNumber?: number | null;
  year?: number | null;
  genre?: string | null;
  artworkUrl?: string | null;
  source: string;
}

export interface ImportResult {
  importedTracks: TrackMeta[];
  importedLyricsCount: number;
  enrichedCount: number;
  skippedCount: number;
}

export interface ImportStatusPayload {
  phase: string;
  message: string;
  done: number;
  total: number;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function fetchAppStatus(): Promise<AppStatus> {
  if (!isTauriRuntime()) {
    return {
      appName: 'Plinth',
      version: '0.2.0',
      targetOs: 'browser-preview',
      defaultSpeedPitchMode: 'varispeed',
    };
  }
  return invoke<AppStatus>('get_app_status');
}

export async function pickMusicFolders(): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const selected = await open({
    directory: true,
    multiple: true,
    title: 'Select Local Music Folders',
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickAudioFiles(): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  const selected = await open({
    directory: false,
    multiple: true,
    title: 'Import Local Audio or Lyrics Files',
    filters: [
      {
        name: 'Audio & Lyrics',
        extensions: ['flac', 'wav', 'alac', 'm4a', 'aac', 'mp3', 'ogg', 'oga', 'opus', 'aiff', 'aif', 'lrc'],
      },
      {
        name: 'Lyrics (.lrc)',
        extensions: ['lrc'],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickLyricsFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    directory: false,
    multiple: false,
    title: 'Import Lyrics File',
    filters: [{ name: 'Lyrics Files', extensions: ['lrc', 'txt'] }],
  });
  if (!selected) return null;
  return Array.isArray(selected) ? (selected[0] ?? null) : selected;
}

export async function pickCoverImage(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    directory: false,
    multiple: false,
    title: 'Select Album Cover Artwork',
    filters: [{ name: 'Images', extensions: ['jpg', 'jpeg', 'png', 'webp'] }],
  });
  if (!selected) return null;
  return Array.isArray(selected) ? (selected[0] ?? null) : selected;
}

export const addMusicFolder = (path: string) =>
  invoke<string[]>('add_music_folder', { path });

export const removeMusicFolder = (path: string) =>
  invoke<string[]>('remove_music_folder', { path });

export const listMusicFolders = () => invoke<string[]>('list_music_folders');

export const scanLibrary = () => invoke<ScanResult>('scan_library');

export const getTracks = () => invoke<TrackMeta[]>('get_tracks');

export const searchTracks = (query: string) =>
  invoke<TrackMeta[]>('search_tracks', { query });

export const getAlbums = () => invoke<AlbumSummary[]>('get_albums');

export const getArtists = () => invoke<ArtistSummary[]>('get_artists');

export const getFolderSummaries = () =>
  invoke<FolderSummary[]>('get_folder_summaries');

export const getTracksInFolder = (folder: string) =>
  invoke<TrackMeta[]>('get_tracks_in_folder', { folder });

export const getCoverDataUrl = (coverHash: string) =>
  invoke<string | null>('get_cover_data_url', { coverHash });

export const getWaveform = (trackId: string) =>
  invoke<number[] | null>('get_waveform', { trackId });

export const playTrack = (trackId: string, replaceQueueFromLibrary = false) =>
  invoke<PlaybackSnapshot>('play_track', {
    trackId,
    replaceQueueFromLibrary,
  });

export const togglePlay = () => invoke<PlaybackSnapshot>('toggle_play');

export const seekMs = (ms: number) =>
  invoke<PlaybackSnapshot>('seek_ms', { ms: Math.max(0, Math.round(ms)) });

export const nextTrack = () => invoke<PlaybackSnapshot>('next_track');

export const prevTrack = () => invoke<PlaybackSnapshot>('prev_track');

export const setVolumeDb = (db: number) =>
  invoke<PlaybackSnapshot>('set_volume_db', { db });

export const setMuted = (muted: boolean) =>
  invoke<PlaybackSnapshot>('set_muted', { muted });

export const setSpeed = (speed: number) =>
  invoke<PlaybackSnapshot>('set_speed', { speed });

export const setPitchSemitones = (semitones: number) =>
  invoke<PlaybackSnapshot>('set_pitch_semitones', { semitones });

export const setSpeedPitchMode = (mode: SpeedPitchMode) =>
  invoke<PlaybackSnapshot>('set_speed_pitch_mode', { mode });

export const setReplayGainMode = (mode: ReplayGainMode) =>
  invoke<PlaybackSnapshot>('set_replay_gain_mode', { mode });

export const setCrossfadeMs = (ms: number) =>
  invoke<PlaybackSnapshot>('set_crossfade_ms', { ms });

export const getEqConfig = () => invoke<EqConfig>('get_eq_config');

export const setEqConfig = (config: EqConfig) =>
  invoke<EqConfig>('set_eq_config', { config });

export const listEqPresets = () => invoke<EqPreset[]>('list_eq_presets');

export const saveEqPreset = (name: string, preampDb: number, bands: EqBand[]) =>
  invoke<EqPreset[]>('save_eq_preset', { name, preampDb, bands });

export const deleteEqPreset = (name: string) =>
  invoke<EqPreset[]>('delete_eq_preset', { name });

export const setSleepTimer = (spec: SleepTimerSpec) =>
  invoke<SleepTimerStatus>('set_sleep_timer', { spec });

export const getSleepTimer = () =>
  invoke<SleepTimerStatus>('get_sleep_timer');

export const getTrackLyrics = (trackId: string) =>
  invoke<TrackLyrics>('get_track_lyrics', { trackId });

export const importTrackLyrics = (trackId: string, lyricsPath: string) =>
  invoke<TrackLyrics>('import_track_lyrics', { trackId, lyricsPath });

export const fetchTrackLyricsOnline = (trackId: string) =>
  invoke<TrackLyrics>('fetch_track_lyrics_online', { trackId });

export const updateTrackTags = (trackId: string, patch: TrackTagUpdate) =>
  invoke<TrackMeta>('update_track_tags', { trackId, patch });

export const listPlaylists = () => invoke<PlaylistDetail[]>('list_playlists');

export const getPlaylistTracks = (playlistId: string) =>
  invoke<TrackMeta[]>('get_playlist_tracks', { playlistId });

export const createStaticPlaylist = (name: string, trackIds: string[]) =>
  invoke<PlaylistDetail>('create_static_playlist', { name, trackIds });

export const saveQueueAsPlaylist = (name: string) =>
  invoke<PlaylistDetail>('save_queue_as_playlist', { name });

export const createSmartPlaylist = (name: string, spec: SmartPlaylistSpec) =>
  invoke<PlaylistDetail>('create_smart_playlist', { name, spec });

export const deletePlaylist = (playlistId: string) =>
  invoke<void>('delete_playlist', { playlistId });

export const setShuffle = (shuffle: boolean) =>
  invoke<QueueSnapshot>('set_shuffle', { shuffle });

export const setRepeatMode = (mode: RepeatMode) =>
  invoke<QueueSnapshot>('set_repeat_mode', { mode });

export const getPlaybackState = () =>
  invoke<PlaybackSnapshot>('get_playback_state');

export const getQueue = () => invoke<QueueSnapshot>('get_queue');

export const queuePlayNext = (trackId: string) =>
  invoke<QueueSnapshot>('queue_play_next', { trackId });

export const queueAdd = (trackId: string) =>
  invoke<QueueSnapshot>('queue_add', { trackId });

export const queueReorder = (from: number, to: number) =>
  invoke<QueueSnapshot>('queue_reorder', { from, to });

export const queueRemove = (index: number) =>
  invoke<QueueSnapshot>('queue_remove', { index });

export const playTrackList = (
  trackIds: string[],
  startIndex?: number | null,
  shuffle?: boolean | null,
) =>
  invoke<PlaybackSnapshot>('play_track_list', {
    trackIds,
    startIndex: startIndex ?? null,
    shuffle: shuffle ?? null,
  });

export const queueClear = () => invoke<QueueSnapshot>('queue_clear');

export const getLikedTrackIds = () => invoke<string[]>('get_liked_track_ids');

export const toggleTrackLiked = (trackId: string) =>
  invoke<boolean>('toggle_track_liked', { trackId });

export const getRecentlyPlayed = (limit?: number) =>
  invoke<TrackMeta[]>('get_recently_played', { limit: limit ?? 50 });

export const getAlbumTracks = (album: string, artist: string) =>
  invoke<TrackMeta[]>('get_album_tracks', { album, artist });

export const getArtistTracks = (artist: string) =>
  invoke<TrackMeta[]>('get_artist_tracks', { artist });

export const addTrackToPlaylist = (playlistId: string, trackId: string) =>
  invoke<void>('add_track_to_playlist', { playlistId, trackId });

export const removeTrackFromPlaylist = (playlistId: string, trackId: string) =>
  invoke<void>('remove_track_from_playlist', { playlistId, trackId });

export const renamePlaylist = (playlistId: string, name: string) =>
  invoke<void>('rename_playlist', { playlistId, name });

export const getListeningStats = (range: ListeningRange, tzOffsetSecs: number) =>
  invoke<ListeningStatsReport>('get_listening_stats', { range, tzOffsetSecs });

export const getSyncNodeInfo = () =>
  invoke<SyncNodeInfo>('get_sync_node_info');

export const regeneratePairingPin = () =>
  invoke<SyncNodeInfo>('regenerate_pairing_pin');

export const listLanPeers = () => invoke<LanPeer[]>('list_lan_peers');

export const pairLanPeer = (address: string, port: number, pin: string) =>
  invoke<LanPeer>('pair_lan_peer', { address, port, pin });

export const unpairLanPeer = (deviceId: string) =>
  invoke<LanPeer[]>('unpair_lan_peer', { deviceId });

export const syncWithPeer = (deviceId: string) =>
  invoke<MergeSummary>('sync_with_peer', { deviceId });

export const browsePeerCatalog = (deviceId: string) =>
  invoke<RemoteTrackInfo[]>('browse_peer_catalog', { deviceId });

export const mirrorRemoteTrack = (deviceId: string, trackId: string) =>
  invoke<TrackMeta>('mirror_remote_track', { deviceId, trackId });

export const streamRemoteTrack = (deviceId: string, trackId: string) =>
  invoke<PlaybackSnapshot>('stream_remote_track', { deviceId, trackId });

export const seedDemoTrack = () => invoke<TrackMeta>('seed_demo_track');

export const getSystemMusicDir = () => invoke<string | null>('get_system_music_dir');

export const importLocalPaths = (
  paths: string[],
  autoEnrich: boolean,
  activeTrackId?: string | null,
) =>
  invoke<ImportResult>('import_local_paths', {
    paths,
    autoEnrich,
    activeTrackId: activeTrackId ?? null,
  });

export const searchOnlineMetadata = (query: string) =>
  invoke<OnlineMetadataMatch[]>('search_online_metadata', { query });

export const enrichTrackMetadata = (
  trackId: string,
  candidate?: OnlineMetadataMatch | null,
) =>
  invoke<TrackMeta>('enrich_track_metadata', {
    trackId,
    candidate: candidate ?? null,
  });

export function onImportStatus(
  cb: (payload: ImportStatusPayload) => void,
): Promise<UnlistenFn> {
  return listen<ImportStatusPayload>('plinth://import-status', (e) => cb(e.payload));
}

export async function onWindowFileDrop(handlers: {
  onHoverChange: (hovering: boolean) => void;
  onDropPaths: (paths: string[]) => void;
}): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === 'enter') {
      handlers.onHoverChange(true);
    } else if (event.payload.type === 'leave') {
      handlers.onHoverChange(false);
    } else if (event.payload.type === 'drop') {
      handlers.onHoverChange(false);
      if (event.payload.paths.length > 0) {
        handlers.onDropPaths(event.payload.paths);
      }
    }
  });
}

export function onPlaybackUpdate(
  cb: (snap: PlaybackSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<PlaybackSnapshot>('plinth://playback', (e) => cb(e.payload));
}

export function onVuUpdate(cb: (vu: VuLevels) => void): Promise<UnlistenFn> {
  return listen<VuLevels>('plinth://vu', (e) => cb(e.payload));
}

export function onQueueUpdate(
  cb: (q: QueueSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<QueueSnapshot>('plinth://queue', (e) => cb(e.payload));
}

export function onWaveformReady(
  cb: (payload: WaveformReadyPayload) => void,
): Promise<UnlistenFn> {
  return listen<WaveformReadyPayload>('plinth://waveform-ready', (e) =>
    cb(e.payload),
  );
}

export function onScanProgress(
  cb: (payload: ScanProgressPayload) => void,
): Promise<UnlistenFn> {
  return listen<ScanProgressPayload>('plinth://scan-progress', (e) =>
    cb(e.payload),
  );
}

export function onSleepTimerUpdate(
  cb: (status: SleepTimerStatus) => void,
): Promise<UnlistenFn> {
  return listen<SleepTimerStatus>('plinth://sleep-timer', (e) =>
    cb(e.payload),
  );
}

export function onStatsUpdated(cb: () => void): Promise<UnlistenFn> {
  return listen('plinth://stats-updated', () => cb());
}

export function onMirrorProgress(
  cb: (payload: MirrorProgressPayload) => void,
): Promise<UnlistenFn> {
  return listen<MirrorProgressPayload>('plinth://mirror-progress', (e) =>
    cb(e.payload),
  );
}

export function onRemoteTrack(
  cb: (info: RemoteTrackInfo) => void,
): Promise<UnlistenFn> {
  return listen<RemoteTrackInfo>('plinth://remote-track', (e) =>
    cb(e.payload),
  );
}

export async function minimizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().minimize();
}

export async function toggleMaximizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().toggleMaximize();
}

export async function closeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().close();
}

export async function setMiniPlayerWindow(enabled: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  const win = getCurrentWindow();
  if (enabled) {
    await win.setAlwaysOnTop(true);
    await win.setSize(new LogicalSize(460, 140));
  } else {
    await win.setAlwaysOnTop(false);
    await win.setSize(new LogicalSize(1280, 820));
  }
}
