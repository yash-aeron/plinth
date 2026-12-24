import { ArrowDown, ArrowUp, BookmarkPlus, ChevronDown, ChevronRight, Sliders, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type {
  EqConfig,
  EqPreset,
  ReplayGainMode,
  SleepTimerSpec,
  SleepTimerStatus,
  SpeedPitchMode,
  TrackLyrics,
} from '../lib/tauriBridge';
import { PrecisionFader } from './PrecisionFader';
import type { DisplayTrack } from './SleeveArtwork';
import { formatTime } from './WaveformScrubber';

export type RailTab = 'queue' | 'lyrics' | 'signal';

interface EditorialRailProps {
  openMobile: boolean;
  studioMode: boolean;
  onCloseMobile: () => void;
  activeTab: RailTab;
  onChangeTab: (tab: RailTab) => void;
  queue: DisplayTrack[];
  currentTrack: DisplayTrack;
  positionSec: number;
  lyrics: TrackLyrics | null;
  canImportLyrics?: boolean;
  fetchingLyrics?: boolean;
  lyricsError?: string | null;
  onImportLyrics?: () => void;
  onFetchLyricsOnline?: () => void;
  onSelectTrack: (trackId: string) => void;
  onMoveQueueItem: (index: number, delta: -1 | 1) => void;
  onRemoveQueueItem: (index: number) => void;
  onClearQueue: () => void;
  onSaveQueuePlaylist: (name: string) => Promise<void>;
  onSeek: (sec: number) => void;
  speedPitchMode: SpeedPitchMode;
  onChangeSpeedPitchMode: (mode: SpeedPitchMode) => void;
  speed: number;
  onChangeSpeed: (next: number) => void;
  pitchSemitones: number;
  onChangePitch: (next: number) => void;
  replayGain: ReplayGainMode;
  onChangeReplayGain: (mode: ReplayGainMode) => void;
  crossfadeMs: number;
  onChangeCrossfadeMs: (ms: number) => void;
  eqConfig: EqConfig;
  eqPresets: EqPreset[];
  activeEqPreset: string;
  onSelectEqPreset: (preset: EqPreset) => void;
  onOpenEqRack: () => void;
  sleepTimerStatus: SleepTimerStatus;
  activeSleepMinutes: number | null;
  onChangeSleepTimer: (spec: SleepTimerSpec) => void;
}

const CROSSFADE_OPTIONS = [
  { label: 'Off', ms: 0 },
  { label: '2s', ms: 2000 },
  { label: '4s', ms: 4000 },
  { label: '6s', ms: 6000 },
];

const SLEEP_OPTIONS: { label: string; spec: SleepTimerSpec; key: string }[] = [
  { label: 'Off', spec: { mode: 'off' }, key: 'off' },
  { label: '15m', spec: { mode: 'minutes', minutes: 15 }, key: '15' },
  { label: '30m', spec: { mode: 'minutes', minutes: 30 }, key: '30' },
  { label: '60m', spec: { mode: 'minutes', minutes: 60 }, key: '60' },
  { label: 'End', spec: { mode: 'end_of_track' }, key: 'end' },
];

export function EditorialRail({
  openMobile,
  studioMode,
  onCloseMobile,
  activeTab,
  onChangeTab,
  queue,
  currentTrack,
  positionSec,
  lyrics,
  canImportLyrics = false,
  fetchingLyrics = false,
  lyricsError = null,
  onImportLyrics,
  onFetchLyricsOnline,
  onSelectTrack,
  onMoveQueueItem,
  onRemoveQueueItem,
  onClearQueue,
  onSaveQueuePlaylist,
  onSeek,
  speedPitchMode,
  onChangeSpeedPitchMode,
  speed,
  onChangeSpeed,
  pitchSemitones,
  onChangePitch,
  replayGain,
  onChangeReplayGain,
  crossfadeMs,
  onChangeCrossfadeMs,
  eqConfig,
  eqPresets,
  activeEqPreset,
  onSelectEqPreset,
  onOpenEqRack,
  sleepTimerStatus,
  activeSleepMinutes,
  onChangeSleepTimer,
}: EditorialRailProps) {
  const [showLinerNotes, setShowLinerNotes] = useState(false);
  const [savingQueue, setSavingQueue] = useState(false);
  const [playlistName, setPlaylistName] = useState('');
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const activeLyricRef = useRef<HTMLDivElement | null>(null);

  const hasNonDefaultAdvanced = Math.abs(speed - 1.0) > 0.01 || Math.abs(pitchSemitones) > 0.01;
  const showAdvanced = studioMode || advancedOpen;

  const syncedLines = lyrics && lyrics.synced.length > 0 ? lyrics.synced : currentTrack.lyrics;
  const activeLyricIndex = syncedLines.reduce((acc, line, idx) => {
    return line.timeSec <= positionSec ? idx : acc;
  }, -1);

  useEffect(() => {
    if (activeTab === 'lyrics' && !showLinerNotes && activeLyricRef.current) {
      activeLyricRef.current.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }
  }, [activeTab, showLinerNotes, activeLyricIndex]);

  const totalQueueSec = queue.reduce((sum, item) => sum + item.durationSec, 0);

  const sleepBadge =
    sleepTimerStatus.mode === 'end_of_track'
      ? 'END OF TRACK'
      : sleepTimerStatus.mode === 'minutes' && sleepTimerStatus.remainingSec != null
        ? formatTime(sleepTimerStatus.remainingSec)
        : 'OFF';

  return (
    <aside
      className={`editorial-rail ${openMobile ? 'is-mobile-open' : ''}`}
      aria-label={
        studioMode
          ? 'Queue, lyrics, and audio signal controls'
          : 'Queue, lyrics, and sound controls'
      }
    >
      <div className="rail-tabs">
        {(['queue', 'lyrics', 'signal'] as RailTab[]).map((tab) => (
          <button
            key={tab}
            type="button"
            className={`rail-tab ${activeTab === tab ? 'is-active' : ''}`}
            onClick={() => onChangeTab(tab)}
          >
            {tab === 'signal' ? (studioMode ? 'Signal' : 'Sound') : tab}
          </button>
        ))}
      </div>

      {openMobile && (
        <div style={{ display: 'flex', justifyContent: 'flex-end', padding: '8px 14px 0' }}>
          <button type="button" className="hardware-pill" onClick={onCloseMobile}>
            <X size={11} />
            <span>Close</span>
          </button>
        </div>
      )}

      <div className="rail-content">
        {activeTab === 'queue' && (
          <div>
            <div className="signal-label-row" style={{ marginBottom: 10 }}>
              <span>Up Next ({queue.length})</span>
              <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <span>{formatTime(totalQueueSec)}</span>
                {queue.length > 1 && (
                  <button
                    type="button"
                    className="hardware-pill"
                    onClick={onClearQueue}
                    title="Clear upcoming songs"
                  >
                    Clear
                  </button>
                )}
                <button
                  type="button"
                  className="hardware-pill"
                  onClick={() => setSavingQueue((v) => !v)}
                  title="Save queue as playlist"
                >
                  <BookmarkPlus size={11} />
                  <span>Save</span>
                </button>
              </div>
            </div>

            {savingQueue && (
              <div
                style={{
                  display: 'flex',
                  gap: 6,
                  marginBottom: 12,
                  paddingBottom: 10,
                  borderBottom: '1px solid var(--border-hairline)',
                }}
              >
                <input
                  type="text"
                  value={playlistName}
                  onChange={(e) => setPlaylistName(e.target.value)}
                  placeholder="Playlist title..."
                  style={{
                    flex: 1,
                    height: 28,
                    padding: '0 8px',
                    border: '1px solid var(--border-strong)',
                    background: 'var(--bg-elevated)',
                    fontSize: 12,
                  }}
                />
                <button
                  type="button"
                  className="hardware-pill is-active"
                  disabled={!playlistName.trim()}
                  onClick={() => {
                    const name = playlistName.trim();
                    if (!name) return;
                    void onSaveQueuePlaylist(name).then(() => {
                      setPlaylistName('');
                      setSavingQueue(false);
                    });
                  }}
                >
                  Create
                </button>
              </div>
            )}

            {queue.map((item, index) => {
              const isCurrent = item.id === currentTrack.id;
              return (
                <div
                  key={`${item.id}-${index}`}
                  className={`queue-row ${isCurrent ? 'is-current' : ''}`}
                >
                  <span
                    className="font-mono"
                    style={{
                      fontSize: 11,
                      color: isCurrent ? 'var(--accent)' : 'var(--text-tertiary)',
                    }}
                  >
                    {String(index + 1).padStart(2, '0')}
                  </span>

                  <button
                    type="button"
                    onClick={() => onSelectTrack(item.id)}
                    style={{ textAlign: 'left', minWidth: 0 }}
                  >
                    <div
                      style={{
                        fontSize: 13,
                        fontWeight: isCurrent ? 600 : 400,
                        whiteSpace: 'nowrap',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                      }}
                    >
                      {item.title}
                    </div>
                    <div
                      className="font-mono"
                      style={{ fontSize: 10, color: 'var(--text-secondary)' }}
                    >
                      {item.artist} · {studioMode ? item.codec : formatTime(item.durationSec)}
                    </div>
                  </button>

                  <div style={{ display: 'flex', alignItems: 'center', gap: 2 }}>
                    <button
                      type="button"
                      className="win-btn"
                      onClick={() => onMoveQueueItem(index, -1)}
                      disabled={index === 0}
                      aria-label={`Move ${item.title} up`}
                    >
                      <ArrowUp size={11} />
                    </button>
                    <button
                      type="button"
                      className="win-btn"
                      onClick={() => onMoveQueueItem(index, 1)}
                      disabled={index === queue.length - 1}
                      aria-label={`Move ${item.title} down`}
                    >
                      <ArrowDown size={11} />
                    </button>
                    <button
                      type="button"
                      className="win-btn"
                      onClick={() => onRemoveQueueItem(index)}
                      aria-label={`Remove ${item.title} from queue`}
                    >
                      <X size={11} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {activeTab === 'lyrics' && (
          <div>
            <div className="signal-label-row" style={{ marginBottom: 12, gap: 6, flexWrap: 'wrap' }}>
              <span>
                {showLinerNotes
                  ? studioMode
                    ? 'Sleeve Notes'
                    : 'Notes'
                  : studioMode && lyrics?.source
                    ? `Lyrics (${lyrics.source})`
                    : studioMode
                      ? 'Synced .LRC'
                      : 'Lyrics'}
              </span>
              <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                {!showLinerNotes && canImportLyrics && onFetchLyricsOnline && (
                  <button
                    type="button"
                    className="hardware-pill"
                    disabled={fetchingLyrics}
                    onClick={onFetchLyricsOnline}
                  >
                    {fetchingLyrics ? 'Searching...' : studioMode ? 'Fetch Online' : 'Find Online'}
                  </button>
                )}
                {!showLinerNotes && canImportLyrics && onImportLyrics && (
                  <button
                    type="button"
                    className="hardware-pill"
                    onClick={onImportLyrics}
                  >
                    {studioMode ? 'Import .LRC' : 'Load .lrc'}
                  </button>
                )}
                <button
                  type="button"
                  className="hardware-pill"
                  onClick={() => setShowLinerNotes((v) => !v)}
                >
                  {showLinerNotes ? 'View Lyrics' : studioMode ? 'Liner Notes' : 'Notes'}
                </button>
              </div>
            </div>

            {!showLinerNotes && lyricsError && (
              <p
                className="font-mono"
                style={{ fontSize: 11, color: 'var(--accent)', margin: '0 0 10px' }}
              >
                {lyricsError}
              </p>
            )}

            {showLinerNotes ? (
              <p
                className="font-editorial"
                style={{
                  fontSize: 18,
                  lineHeight: 1.6,
                  color: 'var(--text-secondary)',
                  margin: 0,
                  whiteSpace: 'pre-wrap',
                }}
              >
                {lyrics?.comment || currentTrack.linerNotes}
              </p>
            ) : syncedLines.length > 0 ? (
              <div>
                {syncedLines.map((line, idx) => {
                  const isActive = idx === activeLyricIndex;
                  return (
                    <div
                      key={`${line.timeSec}-${idx}`}
                      ref={isActive ? activeLyricRef : undefined}
                      className={`lyric-line ${isActive ? 'is-active' : ''}`}
                      onClick={() => onSeek(line.timeSec)}
                      role="button"
                      tabIndex={0}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') onSeek(line.timeSec);
                      }}
                    >
                      <span
                        className="font-mono"
                        style={{
                          fontSize: 10,
                          marginRight: 10,
                          color: isActive ? 'var(--accent)' : 'var(--text-tertiary)',
                        }}
                      >
                        {formatTime(line.timeSec)}
                      </span>
                      {line.text || '···'}
                    </div>
                  );
                })}
              </div>
            ) : lyrics?.unsynced ? (
              <pre
                className="font-editorial"
                style={{
                  fontSize: 18,
                  lineHeight: 1.55,
                  color: 'var(--text-primary)',
                  margin: 0,
                  whiteSpace: 'pre-wrap',
                }}
              >
                {lyrics.unsynced}
              </pre>
            ) : fetchingLyrics ? (
              <p className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                {studioMode ? 'Searching LRCLIB for synced lyrics...' : 'Searching for lyrics...'}
              </p>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 10, alignItems: 'flex-start' }}>
                <p className="font-mono" style={{ fontSize: 11, color: 'var(--text-tertiary)', margin: 0 }}>
                  {studioMode
                    ? 'No sidecar .lrc or embedded lyrics found for this track.'
                    : 'No lyrics found for this song yet.'}
                </p>
                {canImportLyrics && (
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                    {onFetchLyricsOnline && (
                      <button
                        type="button"
                        className="hardware-pill is-active"
                        disabled={fetchingLyrics}
                        onClick={onFetchLyricsOnline}
                      >
                        {studioMode ? 'Fetch Online Lyrics' : 'Find Lyrics Online'}
                      </button>
                    )}
                    {onImportLyrics && (
                      <button type="button" className="hardware-pill" onClick={onImportLyrics}>
                        {studioMode ? 'Import .LRC File' : 'Load .lrc File'}
                      </button>
                    )}
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {activeTab === 'signal' && (
          <div>
            <div className="signal-card">
              <div className="signal-label-row">
                <span>{studioMode ? 'Biquad Equalizer' : 'Equalizer'}</span>
                <button type="button" className="hardware-pill is-active" onClick={onOpenEqRack}>
                  <Sliders size={11} />
                  <span>
                    {studioMode
                      ? eqConfig.enabled
                        ? 'Rack (On)'
                        : 'Open Rack'
                      : eqConfig.enabled
                        ? 'Customize (On)'
                        : 'Customize'}
                  </span>
                </button>
              </div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                {eqPresets.map((preset) => (
                  <button
                    key={preset.name}
                    type="button"
                    className={`hardware-pill ${activeEqPreset === preset.name && eqConfig.enabled ? 'is-active' : ''}`}
                    onClick={() => onSelectEqPreset(preset)}
                  >
                    {preset.name}
                  </button>
                ))}
              </div>
            </div>

            <div className="signal-card">
              <div className="signal-label-row">
                <span>{studioMode ? 'Gapless / Crossfade' : 'Crossfade'}</span>
                <span>
                  {crossfadeMs === 0
                    ? studioMode
                      ? 'GAPLESS 0s'
                      : 'OFF'
                    : `${(crossfadeMs / 1000).toFixed(0)}s`}
                </span>
              </div>
              <div className="segmented-toggle">
                {CROSSFADE_OPTIONS.map((opt) => (
                  <button
                    key={opt.label}
                    type="button"
                    className={`segmented-option ${crossfadeMs === opt.ms ? 'is-active' : ''}`}
                    onClick={() => onChangeCrossfadeMs(opt.ms)}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="signal-card">
              <div className="signal-label-row">
                <span>Sleep Timer</span>
                <span style={{ color: sleepBadge !== 'OFF' ? 'var(--accent)' : undefined }}>
                  {sleepBadge}
                </span>
              </div>
              <div className="segmented-toggle">
                {SLEEP_OPTIONS.map((opt) => {
                  const isSelected =
                    (opt.key === 'off' && sleepTimerStatus.mode === 'off') ||
                    (opt.key === 'end' && sleepTimerStatus.mode === 'end_of_track') ||
                    (sleepTimerStatus.mode === 'minutes' &&
                      activeSleepMinutes !== null &&
                      opt.key === String(activeSleepMinutes));
                  return (
                    <button
                      key={opt.label}
                      type="button"
                      className={`segmented-option ${isSelected ? 'is-active' : ''}`}
                      onClick={() => onChangeSleepTimer(opt.spec)}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>

            {!studioMode && (
              <div style={{ paddingTop: 12 }}>
                <button
                  type="button"
                  className="signal-label-row"
                  style={{ width: '100%', cursor: 'pointer', padding: '4px 0' }}
                  onClick={() => setAdvancedOpen((v) => !v)}
                  aria-expanded={showAdvanced}
                >
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                    {showAdvanced ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
                    <span>Advanced Audio</span>
                    {hasNonDefaultAdvanced && (
                      <span
                        className="hardware-led is-live"
                        style={{ width: 6, height: 6 }}
                        title="Custom speed or pitch active"
                      />
                    )}
                  </span>
                  <span style={{ color: 'var(--text-tertiary)' }}>
                    {showAdvanced ? 'Hide' : 'Speed, Pitch & Leveling'}
                  </span>
                </button>
              </div>
            )}

            {showAdvanced && (
              <>
                <div className="signal-card">
                  <div className="signal-label-row">
                    <span>{studioMode ? 'Speed / Pitch Coupling' : 'Speed & Pitch Mode'}</span>
                    <span style={{ color: 'var(--accent)' }}>
                      {speedPitchMode === 'varispeed'
                        ? studioMode
                          ? 'LINKED TAPE'
                          : 'LINKED'
                        : 'INDEPENDENT'}
                    </span>
                  </div>
                  <div className="segmented-toggle" role="radiogroup" aria-label="Speed and pitch mode">
                    <button
                      type="button"
                      className={`segmented-option ${speedPitchMode === 'varispeed' ? 'is-active' : ''}`}
                      onClick={() => onChangeSpeedPitchMode('varispeed')}
                    >
                      {studioMode ? 'Tape Varispeed' : 'Linked'}
                    </button>
                    <button
                      type="button"
                      className={`segmented-option ${speedPitchMode === 'independent' ? 'is-active' : ''}`}
                      onClick={() => onChangeSpeedPitchMode('independent')}
                    >
                      Independent
                    </button>
                  </div>
                </div>

                <div className="signal-card">
                  <PrecisionFader
                    label="Playback Speed"
                    value={speed}
                    min={0.5}
                    max={2.0}
                    step={0.05}
                    defaultValue={1.0}
                    ticks={['0.50×', '1.00×', '1.50×', '2.00×']}
                    formatValue={(v) => `${v.toFixed(2)}×`}
                    onChange={onChangeSpeed}
                  />
                  {speedPitchMode === 'independent' ? (
                    <PrecisionFader
                      label="Pitch Shift"
                      value={pitchSemitones}
                      min={-12}
                      max={12}
                      step={0.5}
                      defaultValue={0}
                      ticks={['-12 st', '0 st', '+12 st']}
                      formatValue={(v) => `${v > 0 ? '+' : ''}${v.toFixed(1)} st`}
                      onChange={onChangePitch}
                    />
                  ) : (
                    <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
                      {studioMode
                        ? `VARISPEED: ${(12 * Math.log2(speed)).toFixed(2)} st coupled pitch shift`
                        : `Linked pitch: ${(12 * Math.log2(speed)).toFixed(1)} semitones`}
                    </div>
                  )}
                </div>

                <div className="signal-card" style={{ borderBottom: 'none' }}>
                  <div className="signal-label-row">
                    <span>{studioMode ? 'ReplayGain Target' : 'Volume Normalization'}</span>
                    {studioMode && <span>{currentTrack.replayGainDb.toFixed(1)} dB</span>}
                  </div>
                  <div className="segmented-toggle">
                    {(['off', 'track', 'album'] as ReplayGainMode[]).map((mode) => (
                      <button
                        key={mode}
                        type="button"
                        className={`segmented-option ${replayGain === mode ? 'is-active' : ''}`}
                        onClick={() => onChangeReplayGain(mode)}
                      >
                        {mode}
                      </button>
                    ))}
                  </div>
                </div>
              </>
            )}
          </div>
        )}
      </div>
    </aside>
  );
}
