export interface LyricLine {
  timeSec: number;
  text: string;
}

export interface MockTrack {
  id: string;
  catalogNo: string;
  trackNumber: number;
  title: string;
  artist: string;
  album: string;
  year: number;
  genre: string;
  durationSec: number;
  codec: 'FLAC' | 'ALAC' | 'WAV' | 'OPUS';
  sampleRateHz: number;
  bitDepth: number | null;
  bitrateKbps: number;
  lossless: boolean;
  bpm: number;
  replayGainDb: number;
  sleeveTint: string;
  sleeveVariant: 'monolith' | 'concentric' | 'meridian' | 'grid';
  linerNotes: string;
  waveform: number[];
  lyrics: LyricLine[];
}

function buildWaveform(seed: number, length = 88): number[] {
  const peaks: number[] = [];
  for (let i = 0; i < length; i += 1) {
    const t = i / length;
    const envelope = Math.sin(t * Math.PI) * 0.45 + 0.42;
    const wave =
      Math.abs(Math.sin((i + seed * 3) * 0.37) * 0.42 + Math.cos((i + seed) * 0.81) * 0.28);
    const val = Math.min(0.98, Math.max(0.14, envelope * 0.65 + wave * 0.48));
    peaks.push(Number(val.toFixed(3)));
  }
  return peaks;
}

export const MOCK_TRACKS: MockTrack[] = [
  {
    id: 'trk-01',
    catalogNo: 'ECM 1064 / SIDE A',
    trackNumber: 1,
    title: 'Köln, January 24, 1975 — Part I',
    artist: 'Keith Jarrett',
    album: 'The Köln Concert',
    year: 1975,
    genre: 'Solo Piano / Jazz',
    durationSec: 274,
    codec: 'FLAC',
    sampleRateHz: 96000,
    bitDepth: 24,
    bitrateKbps: 2810,
    lossless: true,
    bpm: 74,
    replayGainDb: -3.2,
    sleeveTint: '#8e7d67',
    sleeveVariant: 'monolith',
    linerNotes:
      'Recorded live at the Opera House in Cologne on a Bösendorfer 290 Imperial. Unedited master transfer retaining natural hall decay and pedal resonance.',
    waveform: buildWaveform(11),
    lyrics: [
      { timeSec: 0, text: '[Instrumental — Opening ostinato in G]' },
      { timeSec: 18, text: 'Left-hand pulse settles into the upper hall air.' },
      { timeSec: 44, text: 'Sustained seventh chords bloom across the timber.' },
      { timeSec: 78, text: 'Harmonic shift toward E minor cadence.' },
      { timeSec: 120, text: 'Dynamic crest — percussive register ascent.' },
      { timeSec: 175, text: 'Quiet lyric theme returns before the coda.' },
    ],
  },
  {
    id: 'trk-02',
    catalogNo: 'WARP 042 / ARCHIVE',
    trackNumber: 2,
    title: 'An Ending (Ascent)',
    artist: 'Brian Eno',
    album: 'Apollo: Atmospheres & Soundtracks',
    year: 1983,
    genre: 'Ambient',
    durationSec: 264,
    codec: 'ALAC',
    sampleRateHz: 44100,
    bitDepth: 16,
    bitrateKbps: 842,
    lossless: true,
    bpm: 64,
    replayGainDb: -1.8,
    sleeveTint: '#5c6f7e',
    sleeveVariant: 'concentric',
    linerNotes:
      'Composed with Daniel Lanois and Roger Eno. Pedal steel treated through long tape-delay feedback loops.',
    waveform: buildWaveform(27),
    lyrics: [
      { timeSec: 0, text: '[Slow tape swell — DX7 & treated pedal steel]' },
      { timeSec: 32, text: 'Drifting harmonic horizon, zero percussion.' },
      { timeSec: 86, text: 'Overtones stack gently in fifths.' },
      { timeSec: 148, text: 'High steel glissando suspends above the pad.' },
      { timeSec: 210, text: 'Long reverb tail dissolves into silence.' },
    ],
  },
  {
    id: 'trk-03',
    catalogNo: 'RVR 019 / MASTER',
    trackNumber: 3,
    title: 'Daydreaming',
    artist: 'Radiohead',
    album: 'A Moon Shaped Pool',
    year: 2016,
    genre: 'Art Rock',
    durationSec: 384,
    codec: 'WAV',
    sampleRateHz: 48000,
    bitDepth: 24,
    bitrateKbps: 2304,
    lossless: true,
    bpm: 68,
    replayGainDb: -4.1,
    sleeveTint: '#8a6254',
    sleeveVariant: 'meridian',
    linerNotes:
      'Recorded at La Fabrique, Saint-Rémy-de-Provence. Orchestral arrangement by Jonny Greenwood for the London Contemporary Orchestra.',
    waveform: buildWaveform(43),
    lyrics: [
      { timeSec: 0, text: 'Dreamers, they never learn' },
      { timeSec: 24, text: 'They never learn' },
      { timeSec: 46, text: 'Beyond the point of no return' },
      { timeSec: 72, text: 'Of no return' },
      { timeSec: 102, text: 'And it’s too late, the damage is done' },
      { timeSec: 145, text: 'This goes beyond me, beyond you' },
      { timeSec: 212, text: 'The white room by a window where the sun comes through' },
    ],
  },
  {
    id: 'trk-04',
    catalogNo: 'KRANK 112 / SESSION',
    trackNumber: 4,
    title: 'Merry Christmas Mr. Lawrence',
    artist: 'Ryuichi Sakamoto',
    album: 'Playing the Piano 12122020',
    year: 2020,
    genre: 'Modern Classical',
    durationSec: 288,
    codec: 'OPUS',
    sampleRateHz: 48000,
    bitDepth: null,
    bitrateKbps: 192,
    lossless: false,
    bpm: 84,
    replayGainDb: -2.0,
    sleeveTint: '#6c7561',
    sleeveVariant: 'grid',
    linerNotes:
      'Intimate close-mic piano recording captured in Tokyo, December 2020. Minimal room reflection, audible hammer felt.',
    waveform: buildWaveform(61),
    lyrics: [
      { timeSec: 0, text: '[Close-miked felt piano — pentatonic motif]' },
      { timeSec: 28, text: 'Rubato phrasing breathes between measures.' },
      { timeSec: 74, text: 'Left-hand arpeggiation widens the stereo stage.' },
      { timeSec: 140, text: 'Theme modulation rises an octave.' },
      { timeSec: 224, text: 'Final chord decays naturally in the room.' },
    ],
  },
];

export const MOCK_STATS = {
  totalHours: 142.8,
  tracksPlayed: 1846,
  streakDays: 29,
  losslessRatio: 84,
  peakHourLabel: '22:00 — 23:00',
  topArtists: [
    { name: 'Keith Jarrett', plays: 184, hours: 21.4 },
    { name: 'Ryuichi Sakamoto', plays: 156, hours: 16.9 },
    { name: 'Brian Eno', plays: 132, hours: 14.2 },
    { name: 'Nils Frahm', plays: 98, hours: 11.8 },
  ],
  hourlyClock: [
    12, 8, 4, 2, 1, 3, 9, 18, 34, 42, 38, 29, 31, 36, 44, 41, 48, 56, 62, 74, 88, 96, 100, 52,
  ],
};
