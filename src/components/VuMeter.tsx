interface VuMeterProps {
  leftDb: number;
  rightDb: number;
  leftPeakDb: number;
  rightPeakDb: number;
}

const SEGMENTS = 20;
const MIN_DB = -36;
const MAX_DB = 3;

function dbToSegmentIndex(db: number): number {
  const norm = (db - MIN_DB) / (MAX_DB - MIN_DB);
  return Math.max(0, Math.min(SEGMENTS, Math.round(norm * SEGMENTS)));
}

function formatDb(db: number): string {
  if (db <= MIN_DB + 1) return '-∞';
  return `${db > 0 ? '+' : ''}${db.toFixed(0)}dB`;
}

function VuChannel({ label, db, peakDb }: { label: string; db: number; peakDb: number }) {
  const litCount = dbToSegmentIndex(db);
  const holdIdx = dbToSegmentIndex(peakDb) - 1;

  return (
    <div className="vu-row">
      <span className="vu-ch">{label}</span>
      <div className="vu-segments" aria-label={`${label} channel level ${formatDb(db)}`}>
        {Array.from({ length: SEGMENTS }, (_, idx) => {
          const isLit = idx < litCount;
          const isWarm = idx >= 13 && idx < 17;
          const isPeak = idx >= 17;
          const isHold = idx === holdIdx && holdIdx > 0;
          return (
            <span
              key={idx}
              className={`vu-seg ${isLit ? 'is-lit' : ''} ${isWarm ? 'is-warm' : ''} ${
                isPeak ? 'is-peak' : ''
              } ${isHold ? 'is-hold' : ''}`}
            />
          );
        })}
      </div>
      <span className="vu-db">{formatDb(db)}</span>
    </div>
  );
}

export function VuMeter({ leftDb, rightDb, leftPeakDb, rightPeakDb }: VuMeterProps) {
  return (
    <div className="vu-unit" aria-label="Stereo output VU meter">
      <VuChannel label="L" db={leftDb} peakDb={leftPeakDb} />
      <VuChannel label="R" db={rightDb} peakDb={rightPeakDb} />
      <div className="vu-row" aria-hidden="true">
        <span />
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            fontFamily: 'var(--font-mono)',
            fontSize: 8,
            color: 'var(--text-tertiary)',
            letterSpacing: '0.04em',
          }}
        >
          <span>-36</span>
          <span>-24</span>
          <span>-12</span>
          <span>-6</span>
          <span>0</span>
          <span>+3</span>
        </div>
        <span />
      </div>
    </div>
  );
}
