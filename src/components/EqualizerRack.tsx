import { Power, Save, Trash2, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { EqConfig, EqPreset } from '../lib/tauriBridge';

interface EqualizerRackProps {
  open: boolean;
  studioMode?: boolean;
  config: EqConfig;
  presets: EqPreset[];
  activePresetName: string;
  onClose: () => void;
  onChangeConfig: (next: EqConfig) => void;
  onSelectPreset: (preset: EqPreset) => void;
  onSavePreset: (name: string) => void;
  onDeletePreset: (name: string) => void;
}

function formatFreq(hz: number): string {
  return hz >= 1000 ? `${(hz / 1000).toFixed(hz % 1000 === 0 ? 0 : 1)}k` : `${Math.round(hz)}`;
}

export function EqualizerRack({
  open,
  studioMode = false,
  config,
  presets,
  activePresetName,
  onClose,
  onChangeConfig,
  onSelectPreset,
  onSavePreset,
  onDeletePreset,
}: EqualizerRackProps) {
  const [newPresetName, setNewPresetName] = useState('');

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  const currentPreset = presets.find((p) => p.name === activePresetName);

  const handleBandGain = (index: number, gainDb: number) => {
    const nextBands = config.bands.map((b, i) => (i === index ? { ...b, gainDb } : b));
    onChangeConfig({ ...config, bands: nextBands });
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="10-Band Biquad Equalizer"
      style={{
        position: 'fixed',
        inset: 0,
        zIndex: 60,
        background: 'rgba(15, 14, 12, 0.56)',
        display: 'grid',
        placeItems: 'center',
        padding: 20,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(780px, 100%)',
          background: 'var(--bg-canvas)',
          border: '1px solid var(--border-strong)',
          padding: 24,
          display: 'flex',
          flexDirection: 'column',
          gap: 18,
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            paddingBottom: 12,
            borderBottom: '1px solid var(--border-hairline)',
          }}
        >
          <div>
            {studioMode && (
              <div className="track-kicker">
                <span>BIQUAD DSP / 10-BAND GRAPHIC &amp; PARAMETRIC</span>
              </div>
            )}
            <h2 className="font-editorial" style={{ margin: studioMode ? '4px 0 0' : 0, fontSize: 28, fontWeight: 400 }}>
              {studioMode ? 'Equalizer Rack' : 'Equalizer'}
            </h2>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <button
              type="button"
              className={`mech-btn ${config.enabled ? 'is-engaged' : ''}`}
              onClick={() => onChangeConfig({ ...config, enabled: !config.enabled })}
            >
              <Power size={13} />
              <span>
                {studioMode
                  ? config.enabled
                    ? 'ACTIVE'
                    : 'BYPASS'
                  : config.enabled
                    ? 'ON'
                    : 'OFF'}
              </span>
            </button>
            <button type="button" className="win-btn" onClick={onClose} aria-label="Close equalizer">
              <X size={15} />
            </button>
          </div>
        </div>

        {/* Presets Bar */}
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, alignItems: 'center' }}>
          {presets.map((preset) => (
            <button
              key={preset.name}
              type="button"
              className={`hardware-pill ${activePresetName === preset.name ? 'is-active' : ''}`}
              onClick={() => onSelectPreset(preset)}
            >
              <span>{preset.name}</span>
            </button>
          ))}
          {currentPreset && !currentPreset.builtIn && (
            <button
              type="button"
              className="hardware-pill"
              onClick={() => onDeletePreset(currentPreset.name)}
              title="Delete custom preset"
            >
              <Trash2 size={11} />
              <span>Delete</span>
            </button>
          )}
        </div>

        {/* Preamp + 10 Bands */}
        <div
          style={{
            display: 'grid',
            gridTemplateColumns: '84px repeat(10, minmax(0, 1fr))',
            gap: 10,
            padding: '18px 14px',
            border: '1px solid var(--border-hairline)',
            background: 'var(--bg-recessed)',
          }}
        >
          {/* Preamp column */}
          <div
            style={{
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              gap: 8,
              borderRight: '1px solid var(--border-hairline)',
              paddingRight: 10,
            }}
          >
            <span className="font-mono" style={{ fontSize: 10, color: 'var(--accent)' }}>
              {config.preampDb > 0 ? '+' : ''}
              {config.preampDb.toFixed(1)}
            </span>
            <input
              type="range"
              min={-12}
              max={12}
              step={0.5}
              value={config.preampDb}
              onChange={(e) => onChangeConfig({ ...config, preampDb: Number(e.target.value) })}
              aria-label="Preamp dB"
              style={{
                writingMode: 'vertical-lr',
                direction: 'rtl',
                height: 150,
                accentColor: 'var(--accent)',
              }}
            />
            <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)' }}>
              PREAMP
            </span>
          </div>

          {config.bands.map((band, idx) => (
            <div
              key={band.freqHz}
              style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8 }}
            >
              <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-primary)' }}>
                {band.gainDb > 0 ? '+' : ''}
                {band.gainDb.toFixed(1)}
              </span>
              <input
                type="range"
                min={-12}
                max={12}
                step={0.5}
                value={band.gainDb}
                onChange={(e) => handleBandGain(idx, Number(e.target.value))}
                aria-label={`${formatFreq(band.freqHz)} Hz gain`}
                style={{
                  writingMode: 'vertical-lr',
                  direction: 'rtl',
                  height: 150,
                  accentColor: 'var(--accent)',
                }}
              />
              <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-secondary)' }}>
                {formatFreq(band.freqHz)}
              </span>
            </div>
          ))}
        </div>

        {/* Save Custom Preset */}
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
            <input
              type="text"
              value={newPresetName}
              onChange={(e) => setNewPresetName(e.target.value)}
              placeholder="New preset name..."
              style={{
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
              disabled={!newPresetName.trim()}
              onClick={() => {
                onSavePreset(newPresetName.trim());
                setNewPresetName('');
              }}
            >
              <Save size={11} />
              <span>Save Preset</span>
            </button>
          </div>

          <button
            type="button"
            className="hardware-pill"
            onClick={() =>
              onChangeConfig({
                ...config,
                preampDb: 0,
                bands: config.bands.map((b) => ({ ...b, gainDb: 0 })),
              })
            }
          >
            {studioMode ? 'Zero Bands' : 'Reset'}
          </button>
        </div>
      </div>
    </div>
  );
}
