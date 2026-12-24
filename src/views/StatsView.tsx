import { useCallback, useEffect, useState } from 'react';
import { MOCK_STATS } from '../data/mockCatalog';
import {
  getListeningStats,
  onStatsUpdated,
  type ListeningRange,
  type ListeningStatsReport,
} from '../lib/tauriBridge';

interface StatsViewProps {
  isTauri: boolean;
  studioMode?: boolean;
  onPlayTrack?: (trackId: string) => void;
}

const RANGES: { id: ListeningRange; label: string; factor: number }[] = [
  { id: 'today', label: 'Today', factor: 0.04 },
  { id: 'days7', label: '7 Days', factor: 0.22 },
  { id: 'days30', label: '30 Days', factor: 1.0 },
  { id: 'year', label: 'Year', factor: 8.4 },
  { id: 'all_time', label: 'All Time', factor: 14.2 },
];

type RankTab = 'artists' | 'albums' | 'tracks' | 'genres';

function buildMockReport(range: ListeningRange): ListeningStatsReport {
  const factor = RANGES.find((r) => r.id === range)?.factor ?? 1.0;
  const totalMs = Math.round(MOCK_STATS.totalHours * factor * 3_600_000);
  const plays = Math.round(MOCK_STATS.tracksPlayed * factor);
  const heatmapDays = Array.from({ length: 84 }, (_, idx) => {
    const wave = Math.abs(Math.sin((idx + 5) * 0.63) + Math.cos(idx * 0.29)) * 0.5;
    const level = Math.min(4, Math.floor(wave * 5));
    return {
      dateLabel: `Day -${84 - idx}`,
      listenedMs: level * 1_200_000,
      plays: level * 4,
      level,
    };
  });

  return {
    range,
    totalListenedMs: totalMs,
    tracksPlayed: plays,
    completedPlays: Math.round(plays * 0.91),
    skippedPlays: Math.round(plays * 0.09),
    currentStreakDays: MOCK_STATS.streakDays,
    longestStreakDays: 41,
    activeWeeks: 18,
    peakHour: 22,
    hourlyClock: MOCK_STATS.hourlyClock,
    heatmapDays,
    topArtists: MOCK_STATS.topArtists.map((a) => ({
      name: a.name,
      plays: Math.round(a.plays * factor),
      listenedMs: Math.round(a.hours * factor * 3_600_000),
    })),
    topAlbums: [
      { title: 'The Köln Concert', artist: 'Keith Jarrett', plays: 94, listenedMs: 18_400_000 },
      { title: 'Apollo', artist: 'Brian Eno', plays: 82, listenedMs: 14_200_000 },
      { title: 'Playing the Piano', artist: 'Ryuichi Sakamoto', plays: 76, listenedMs: 12_800_000 },
    ],
    topTracks: [
      { trackId: 'trk-01', title: 'Köln Part I', artist: 'Keith Jarrett', album: 'The Köln Concert', plays: 48, listenedMs: 11_200_000 },
      { trackId: 'trk-02', title: 'An Ending (Ascent)', artist: 'Brian Eno', album: 'Apollo', plays: 44, listenedMs: 9_800_000 },
    ],
    topGenres: [
      { name: 'Jazz', plays: 184, listenedMs: 42_000_000 },
      { name: 'Ambient', plays: 132, listenedMs: 31_000_000 },
      { name: 'Modern Classical', plays: 118, listenedMs: 26_000_000 },
    ],
    libraryHealth: {
      totalTracks: 4,
      losslessTracks: 3,
      lossyTracks: 1,
      losslessRatioPct: MOCK_STATS.losslessRatio,
      codecBreakdown: [
        { label: 'FLAC', count: 1 },
        { label: 'ALAC', count: 1 },
        { label: 'WAV', count: 1 },
        { label: 'OPUS', count: 1 },
      ],
      sampleRateBreakdown: [
        { label: 'Hi-Res (88.2+ kHz)', count: 1 },
        { label: 'Studio (48 kHz)', count: 2 },
        { label: 'Red Book (<=44.1 kHz)', count: 1 },
      ],
      bitrateBreakdown: [
        { label: 'Master (>1400k)', count: 2 },
        { label: 'CD Lossless (700-1400k)', count: 1 },
        { label: 'Standard (<256k)', count: 1 },
      ],
    },
    recaps: [
      {
        periodLabel: 'November 2026',
        periodKind: 'month',
        totalHours: 48.4,
        tracksPlayed: 612,
        topArtist: 'Keith Jarrett',
        topAlbum: 'The Köln Concert',
        topTrack: 'Köln Part I',
        topGenre: 'Jazz',
        losslessPct: 86,
      },
      {
        periodLabel: '2026 Annual Ledger',
        periodKind: 'year',
        totalHours: 512.0,
        tracksPlayed: 6410,
        topArtist: 'Ryuichi Sakamoto',
        topAlbum: 'Playing the Piano 12122020',
        topTrack: 'Merry Christmas Mr. Lawrence',
        topGenre: 'Modern Classical',
        losslessPct: 84,
      },
    ],
  };
}

export function StatsView({ isTauri, studioMode = false, onPlayTrack }: StatsViewProps) {
  const [range, setRange] = useState<ListeningRange>('days30');
  const [rankTab, setRankTab] = useState<RankTab>('artists');
  const [showFormatDetails, setShowFormatDetails] = useState(false);
  const [report, setReport] = useState<ListeningStatsReport>(() => buildMockReport('days30'));

  const loadStats = useCallback(async () => {
    if (!isTauri) {
      setReport(buildMockReport(range));
      return;
    }
    const tzOffsetSecs = -new Date().getTimezoneOffset() * 60;
    const data = await getListeningStats(range, tzOffsetSecs);
    setReport(data);
  }, [isTauri, range]);

  useEffect(() => {
    void loadStats();
  }, [loadStats]);

  useEffect(() => {
    if (!isTauri) return;
    const unsubPromise = onStatsUpdated(() => {
      void loadStats();
    });
    return () => {
      void unsubPromise.then((u) => u());
    };
  }, [isTauri, loadStats]);

  const hoursText = (report.totalListenedMs / 3_600_000).toFixed(1);
  const maxClock = Math.max(1, ...report.hourlyClock);
  const peakLabel = `${String(report.peakHour).padStart(2, '0')}:00 — ${String(
    (report.peakHour + 1) % 24,
  ).padStart(2, '0')}:00`;

  const rankingRows: { key: string; primary: string; secondary?: string; plays: number; ms: number }[] =
    rankTab === 'artists'
      ? report.topArtists.map((a) => ({ key: a.name, primary: a.name, plays: a.plays, ms: a.listenedMs }))
      : rankTab === 'albums'
        ? report.topAlbums.map((a) => ({
            key: `${a.artist}-${a.title}`,
            primary: a.title,
            secondary: a.artist,
            plays: a.plays,
            ms: a.listenedMs,
          }))
        : rankTab === 'tracks'
          ? report.topTracks.map((t) => ({
              key: t.trackId,
              primary: t.title,
              secondary: `${t.artist} · ${t.album}`,
              plays: t.plays,
              ms: t.listenedMs,
            }))
          : report.topGenres.map((g) => ({ key: g.name, primary: g.name, plays: g.plays, ms: g.listenedMs }));

  const maxRankMs = Math.max(1, ...rankingRows.map((r) => r.ms));

  return (
    <section className="editorial-page" aria-label="Local Listening Statistics">
      <div className="page-masthead">
        <div>
          <div className="track-kicker" style={{ marginBottom: 6 }}>
            <span>
              {isTauri
                ? studioMode
                  ? 'LISTENING LEDGER / 100% LOCAL SQLITE ANALYTICS'
                  : 'PRIVATE & OFFLINE'
                : 'LISTENING INSIGHTS / PREVIEW'}
            </span>
          </div>
          <h1 className="page-title">{studioMode ? 'Listening Report' : 'Listening Insights'}</h1>
        </div>

        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
          {RANGES.map((r) => (
            <button
              key={r.id}
              type="button"
              className={`hardware-pill ${range === r.id ? 'is-active' : ''}`}
              onClick={() => setRange(r.id)}
            >
              {r.label}
            </button>
          ))}
        </div>
      </div>

      {/* Hero Editorial Ledger */}
      <div
        style={{
          display: 'grid',
          gridTemplateColumns: 'repeat(auto-fit, minmax(175px, 1fr))',
          borderTop: '1px solid var(--border-hairline)',
          borderBottom: '1px solid var(--border-hairline)',
        }}
      >
        {[
          { label: 'Total Listening Time', value: `${hoursText} hrs` },
          {
            label: 'Plays (Completed / Skipped)',
            value: `${report.completedPlays} / ${report.skippedPlays}`,
          },
          {
            label: 'Daily Streak (Now / Best)',
            value: `${report.currentStreakDays}d / ${report.longestStreakDays}d`,
          },
          { label: 'Active Weeks', value: `${report.activeWeeks}` },
          { label: 'Peak Listening Hour', value: peakLabel },
        ].map((stat, idx) => (
          <div
            key={stat.label}
            style={{
              padding: '18px 16px',
              borderRight: idx < 4 ? '1px solid var(--border-hairline)' : 'none',
            }}
          >
            <div className="tech-spec-label">{stat.label}</div>
            <div className="font-editorial" style={{ fontSize: 30, lineHeight: 1.1, marginTop: 8 }}>
              {stat.value}
            </div>
          </div>
        ))}
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(310px, 1fr))', gap: 24 }}>
        {/* 24-Hour Listening Clock + 12-Week Heatmap */}
        <div
          style={{
            border: '1px solid var(--border-hairline)',
            padding: 20,
            background: 'var(--bg-recessed)',
            display: 'flex',
            flexDirection: 'column',
            gap: 18,
          }}
        >
          <div>
            <div className="signal-label-row" style={{ marginBottom: 14 }}>
              <span>24-Hour Listening Clock</span>
              <span>PEAK {String(report.peakHour).padStart(2, '0')}:00</span>
            </div>
            <div style={{ display: 'flex', alignItems: 'flex-end', gap: 4, height: 108 }}>
              {report.hourlyClock.map((val, hour) => {
                const pct = val === 0 ? 4 : Math.max(8, Math.round((val / maxClock) * 100));
                const isPeak = hour === report.peakHour && val > 0;
                return (
                  <div
                    key={hour}
                    title={`${String(hour).padStart(2, '0')}:00 · ${Math.round(val / 60)} min`}
                    style={{
                      flex: 1,
                      height: `${pct}%`,
                      background: isPeak ? 'var(--accent)' : 'var(--text-primary)',
                      opacity: val === 0 ? 0.14 : isPeak ? 1 : 0.62,
                    }}
                  />
                );
              })}
            </div>
            <div className="fader-ticks" style={{ marginTop: 8 }}>
              <span>00:00</span>
              <span>06:00</span>
              <span>12:00</span>
              <span>18:00</span>
              <span>23:00</span>
            </div>
          </div>

          <div style={{ borderTop: '1px solid var(--border-hairline)', paddingTop: 14 }}>
            <div className="signal-label-row" style={{ marginBottom: 10 }}>
              <span>12-Week Activity Heatmap</span>
              <span>84 DAYS</span>
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(14, 1fr)', gap: 4 }}>
              {report.heatmapDays.map((day) => (
                <div
                  key={day.dateLabel}
                  title={`${day.dateLabel}: ${day.plays} plays (${Math.round(day.listenedMs / 60_000)} min)`}
                  style={{
                    aspectRatio: '1 / 1',
                    background:
                      day.level === 0
                        ? 'var(--bg-elevated)'
                        : day.level === 4
                          ? 'var(--accent)'
                          : 'var(--text-primary)',
                    opacity: day.level === 0 ? 1 : day.level === 4 ? 0.94 : 0.18 + day.level * 0.18,
                    border: '1px solid var(--border-hairline)',
                  }}
                />
              ))}
            </div>
          </div>
        </div>

        {/* Top Rankings */}
        <div
          style={{
            border: '1px solid var(--border-hairline)',
            padding: 20,
            background: 'var(--bg-recessed)',
            display: 'flex',
            flexDirection: 'column',
            gap: 14,
          }}
        >
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 8 }}>
            <div style={{ display: 'flex', gap: 6 }}>
              {(['artists', 'albums', 'tracks', 'genres'] as RankTab[]).map((t) => (
                <button
                  key={t}
                  type="button"
                  className={`hardware-pill ${rankTab === t ? 'is-active' : ''}`}
                  onClick={() => setRankTab(t)}
                >
                  {t}
                </button>
              ))}
            </div>
            <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
              PLAYS / HRS
            </span>
          </div>

          {rankingRows.length === 0 ? (
            <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-tertiary)', padding: '16px 0' }}>
              Play tracks for at least 5 seconds to populate local listening rankings.
            </div>
          ) : (
            rankingRows.map((row, i) => {
              const playableId = rankTab === 'tracks' && onPlayTrack ? row.key : null;
              return (
                <div
                  key={row.key}
                  onClick={playableId ? () => onPlayTrack?.(playableId) : undefined}
                  role={playableId ? 'button' : undefined}
                  tabIndex={playableId ? 0 : undefined}
                  onKeyDown={
                    playableId
                      ? (e) => {
                          if (e.key === 'Enter' || e.key === ' ') onPlayTrack?.(playableId);
                        }
                      : undefined
                  }
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    gap: 5,
                    paddingBottom: 8,
                    borderBottom: '1px solid var(--border-hairline)',
                    cursor: playableId ? 'pointer' : undefined,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', gap: 10 }}>
                    <span className="font-editorial" style={{ fontSize: 18 }}>
                      <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)', marginRight: 8 }}>
                        {String(i + 1).padStart(2, '0')}
                      </span>
                      {row.primary}
                      {row.secondary && (
                        <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)', marginLeft: 8 }}>
                          {row.secondary}
                        </span>
                      )}
                    </span>
                    <span className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)', whiteSpace: 'nowrap' }}>
                      {row.plays} · {(row.ms / 3_600_000).toFixed(1)}h
                    </span>
                  </div>
                  <div style={{ height: 2, background: 'var(--border-hairline)' }}>
                    <div
                      style={{
                        height: '100%',
                        width: `${Math.max(4, Math.round((row.ms / maxRankMs) * 100))}%`,
                        background: i === 0 ? 'var(--accent)' : 'var(--text-primary)',
                      }}
                    />
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* Library Health & Format Breakdown */}
      <div
        style={{
          border: '1px solid var(--border-hairline)',
          padding: 20,
          background: 'var(--bg-recessed)',
          display: 'flex',
          flexDirection: 'column',
          gap: 16,
        }}
      >
        <div className="signal-label-row">
          <span>{studioMode ? 'Library Health & Signal Format Integrity' : 'Audio Quality'}</span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span>
              {report.libraryHealth.losslessTracks}/{report.libraryHealth.totalTracks} LOSSLESS (
              {report.libraryHealth.losslessRatioPct.toFixed(0)}%)
            </span>
            {!studioMode && (
              <button
                type="button"
                className="hardware-pill"
                onClick={() => setShowFormatDetails((v) => !v)}
              >
                {showFormatDetails ? 'Hide Details' : 'Format Details'}
              </button>
            )}
          </div>
        </div>
        <div style={{ height: 8, background: 'var(--border-hairline)', display: 'flex' }}>
          <div
            style={{
              width: `${report.libraryHealth.losslessRatioPct}%`,
              background: 'var(--text-primary)',
            }}
          />
          <div style={{ flex: 1, background: 'var(--accent-amber)' }} />
        </div>

        {(studioMode || showFormatDetails) && (
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 18 }}>
            {[
              { title: 'Codecs', items: report.libraryHealth.codecBreakdown },
              { title: 'Sample Rates', items: report.libraryHealth.sampleRateBreakdown },
              { title: 'Bitrate Tiers', items: report.libraryHealth.bitrateBreakdown },
            ].map((group) => (
              <div key={group.title} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <span className="tech-spec-label">{group.title}</span>
                {group.items.map((item) => (
                  <div
                    key={item.label}
                    className="font-mono"
                    style={{
                      display: 'flex',
                      justifyContent: 'space-between',
                      fontSize: 11,
                      color: 'var(--text-secondary)',
                      borderBottom: '1px solid var(--border-hairline)',
                      paddingBottom: 4,
                    }}
                  >
                    <span>{item.label}</span>
                    <span>{item.count}</span>
                  </div>
                ))}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Local Editorial Recap Cards */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(290px, 1fr))', gap: 20 }}>
        {report.recaps.map((recap) => (
          <article
            key={recap.periodLabel}
            style={{
              border: '1px solid var(--border-strong)',
              background: 'var(--bg-elevated)',
              padding: 22,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div className="signal-label-row">
              <span>{recap.periodKind === 'month' ? 'MONTHLY EDITION' : 'YEARLY EDITION'}</span>
              <span style={{ color: 'var(--accent)' }}>{recap.losslessPct.toFixed(0)}% LOSSLESS</span>
            </div>
            <h2 className="font-editorial" style={{ margin: 0, fontSize: 28, fontWeight: 400 }}>
              {recap.periodLabel}
            </h2>
            <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
              {recap.totalHours.toFixed(1)} HRS · {recap.tracksPlayed} PLAYS
            </div>
            <div
              style={{
                display: 'grid',
                gridTemplateColumns: '1fr 1fr',
                gap: 10,
                paddingTop: 10,
                borderTop: '1px solid var(--border-hairline)',
              }}
            >
              <div>
                <span className="tech-spec-label">Top Artist</span>
                <span className="font-editorial" style={{ fontSize: 16 }}>
                  {recap.topArtist ?? '—'}
                </span>
              </div>
              <div>
                <span className="tech-spec-label">Top Album</span>
                <span className="font-editorial" style={{ fontSize: 16 }}>
                  {recap.topAlbum ?? '—'}
                </span>
              </div>
              <div>
                <span className="tech-spec-label">Top Track</span>
                <span className="font-editorial" style={{ fontSize: 16 }}>
                  {recap.topTrack ?? '—'}
                </span>
              </div>
              <div>
                <span className="tech-spec-label">Top Genre</span>
                <span className="font-editorial" style={{ fontSize: 16 }}>
                  {recap.topGenre ?? '—'}
                </span>
              </div>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
