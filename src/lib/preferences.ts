import type { RailTab } from '../components/EditorialRail';
import type { ThemeMode } from '../components/Titlebar';
import type { RepeatMode, ReplayGainMode, SmartRule } from './tauriBridge';

const STORAGE_KEY = 'plinth.prefs.v1';

export interface UserPrefs {
  theme: ThemeMode;
  studioMode: boolean;
  volumeDb: number;
  muted: boolean;
  shuffle: boolean;
  repeatMode: RepeatMode;
  crossfadeMs: number;
  replayGain: ReplayGainMode;
  railTab: RailTab;
  previewLikedIds: string[];
}

export const DEFAULT_PREFS: UserPrefs = {
  theme: 'paper',
  studioMode: false,
  volumeDb: -6.0,
  muted: false,
  shuffle: false,
  repeatMode: 'off',
  crossfadeMs: 0,
  replayGain: 'track',
  railTab: 'queue',
  previewLikedIds: [],
};

export function loadPrefs(): UserPrefs {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    const parsed = JSON.parse(raw) as Partial<UserPrefs>;
    return {
      theme: parsed.theme === 'espresso' ? 'espresso' : 'paper',
      studioMode: Boolean(parsed.studioMode),
      volumeDb:
        typeof parsed.volumeDb === 'number' && Number.isFinite(parsed.volumeDb)
          ? Math.max(-48, Math.min(0, parsed.volumeDb))
          : DEFAULT_PREFS.volumeDb,
      muted: Boolean(parsed.muted),
      shuffle: Boolean(parsed.shuffle),
      repeatMode:
        parsed.repeatMode === 'all' || parsed.repeatMode === 'one'
          ? parsed.repeatMode
          : 'off',
      crossfadeMs:
        typeof parsed.crossfadeMs === 'number' && Number.isFinite(parsed.crossfadeMs)
          ? Math.max(0, Math.min(12000, parsed.crossfadeMs))
          : 0,
      replayGain:
        parsed.replayGain === 'off' || parsed.replayGain === 'album'
          ? parsed.replayGain
          : 'track',
      railTab:
        parsed.railTab === 'lyrics' || parsed.railTab === 'signal'
          ? parsed.railTab
          : 'queue',
      previewLikedIds: Array.isArray(parsed.previewLikedIds)
        ? parsed.previewLikedIds.filter((v): v is string => typeof v === 'string')
        : [],
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

export function savePrefs(partial: Partial<UserPrefs>): void {
  try {
    const next = { ...loadPrefs(), ...partial };
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Ignore storage errors in restricted webviews.
  }
}

export function dbToPercent(db: number): number {
  return Math.round(Math.max(0, Math.min(100, ((db + 48) / 48) * 100)));
}

export function percentToDb(pct: number): number {
  const clamped = Math.max(0, Math.min(100, pct));
  return Number(((clamped / 100) * 48 - 48).toFixed(1));
}

export function describeSmartRule(rule: SmartRule): string {
  const v = rule.value.trim();
  switch (rule.field) {
    case 'lossless': {
      const wantsLossless = ['true', '1', 'yes'].includes(v.toLowerCase());
      const inverted = rule.op === 'notEquals';
      return wantsLossless !== inverted ? 'Lossless audio' : 'Compressed audio';
    }
    case 'codec':
      return rule.op === 'notEquals' ? `Not ${v.toUpperCase()}` : `${v.toUpperCase()} format`;
    case 'sampleRateHz': {
      const khz = Number(v) / 1000;
      const label = Number.isFinite(khz) ? `${khz % 1 === 0 ? khz.toFixed(0) : khz.toFixed(1)} kHz` : `${v} Hz`;
      if (rule.op === 'atLeast' || rule.op === 'greaterThan') return `${label} or higher`;
      if (rule.op === 'atMost' || rule.op === 'lessThan') return `${label} or lower`;
      return `${label}`;
    }
    case 'bitrateKbps':
      if (rule.op === 'atLeast' || rule.op === 'greaterThan') return `${v}+ kbps`;
      if (rule.op === 'atMost' || rule.op === 'lessThan') return `Up to ${v} kbps`;
      return `${v} kbps`;
    case 'addedWithinDays':
      return `Added in last ${v} days`;
    case 'playCount':
      if (rule.op === 'atLeast' || rule.op === 'greaterThan') return `Played ${v}+ times`;
      if (rule.op === 'atMost' || rule.op === 'lessThan') return `Played ≤${v} times`;
      return `Played ${v} times`;
    case 'year':
      if (rule.op === 'atLeast' || rule.op === 'greaterThan') return `${v} or newer`;
      if (rule.op === 'atMost' || rule.op === 'lessThan') return `${v} or older`;
      return `From ${v}`;
    case 'genre':
      return rule.op === 'contains' ? `Genre includes "${v}"` : `Genre: ${v}`;
    case 'artist':
      return rule.op === 'contains' ? `Artist includes "${v}"` : `Artist: ${v}`;
    case 'album':
      return rule.op === 'contains' ? `Album includes "${v}"` : `Album: ${v}`;
    case 'title':
      return rule.op === 'contains' ? `Title includes "${v}"` : `Title: ${v}`;
    case 'folder':
      return `In folder "${v}"`;
    default:
      return `${rule.field} ${rule.op} ${v}`;
  }
}
