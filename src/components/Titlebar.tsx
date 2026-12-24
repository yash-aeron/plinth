import { Keyboard, Minus, Square, X, Minimize2, Maximize2, SlidersHorizontal, Sun, Moon } from 'lucide-react';
import {
  closeWindow,
  isTauriRuntime,
  minimizeWindow,
  toggleMaximizeWindow,
} from '../lib/tauriBridge';

export type NavSection = 'now-playing' | 'library' | 'stats' | 'sync';
export type ThemeMode = 'paper' | 'espresso';

interface TitlebarProps {
  activeSection: NavSection;
  onSelectSection: (section: NavSection) => void;
  theme: ThemeMode;
  onToggleTheme: () => void;
  studioMode: boolean;
  onToggleStudioMode: () => void;
  onOpenShortcuts?: () => void;
  isPlaying: boolean;
  miniMode: boolean;
  onToggleMiniMode: () => void;
}

const NAV_ITEMS: { id: NavSection; num: string; label: string }[] = [
  { id: 'now-playing', num: '01', label: 'Now Playing' },
  { id: 'library', num: '02', label: 'Library' },
  { id: 'stats', num: '03', label: 'Stats' },
  { id: 'sync', num: '04', label: 'Devices' },
];

export function Titlebar({
  activeSection,
  onSelectSection,
  theme,
  onToggleTheme,
  studioMode,
  onToggleStudioMode,
  onOpenShortcuts,
  isPlaying,
  miniMode,
  onToggleMiniMode,
}: TitlebarProps) {
  const showWindowButtons = isTauriRuntime() || true;

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <span className={`hardware-led ${isPlaying ? 'is-live' : ''}`} aria-hidden="true" />
        <span className="brand-wordmark" data-tauri-drag-region>
          PLINTH
        </span>
        {!miniMode && studioMode && (
          <span className="brand-rev" data-tauri-drag-region>
            HI-FI DECK / MK.I
          </span>
        )}
      </div>

      {!miniMode && (
        <nav className="masthead-nav" aria-label="Primary sections">
          {NAV_ITEMS.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`masthead-tab ${activeSection === item.id ? 'is-active' : ''}`}
              onClick={() => onSelectSection(item.id)}
            >
              {studioMode && <span className="masthead-num">{item.num}</span>}
              <span>{item.label}</span>
            </button>
          ))}
        </nav>
      )}

      <div className="titlebar-actions">
        {!miniMode && (
          <button
            type="button"
            className={`hardware-pill ${studioMode ? 'is-active' : ''}`}
            onClick={onToggleStudioMode}
            title="Toggle Studio Mode (VU meter, dB scale, audio specs, A-B loop)"
            aria-pressed={studioMode}
          >
            <SlidersHorizontal size={11} />
            <span>Studio</span>
          </button>
        )}

        {!miniMode && onOpenShortcuts && (
          <button
            type="button"
            className="win-btn"
            onClick={onOpenShortcuts}
            title="Keyboard shortcuts (?)"
            aria-label="Keyboard shortcuts"
          >
            <Keyboard size={13} />
          </button>
        )}

        <button
          type="button"
          className="hardware-pill"
          onClick={onToggleTheme}
          title="Toggle theme (T)"
          aria-label={`Switch to ${theme === 'paper' ? 'Dark' : 'Light'} theme`}
        >
          {theme === 'paper' ? <Moon size={11} /> : <Sun size={11} />}
          <span>
            {studioMode
              ? theme === 'paper'
                ? 'Paper'
                : 'Espresso'
              : theme === 'paper'
                ? 'Light'
                : 'Dark'}
          </span>
        </button>

        <button
          type="button"
          className={`hardware-pill ${miniMode ? 'is-active' : ''}`}
          onClick={onToggleMiniMode}
          title={miniMode ? 'Expand player' : 'Mini-player mode'}
          aria-label={miniMode ? 'Expand to full window' : 'Switch to mini-player'}
        >
          {miniMode ? <Maximize2 size={11} /> : <Minimize2 size={11} />}
          <span>{miniMode ? 'Full' : 'Mini'}</span>
        </button>

        {showWindowButtons && (
          <div className="win-controls">
            <button
              type="button"
              className="win-btn"
              onClick={() => void minimizeWindow()}
              aria-label="Minimize window"
            >
              <Minus size={12} />
            </button>
            <button
              type="button"
              className="win-btn"
              onClick={() => void toggleMaximizeWindow()}
              aria-label="Maximize window"
            >
              <Square size={10} />
            </button>
            <button
              type="button"
              className="win-btn is-close"
              onClick={() => void closeWindow()}
              aria-label="Close window"
            >
              <X size={12} />
            </button>
          </div>
        )}
      </div>
    </header>
  );
}
