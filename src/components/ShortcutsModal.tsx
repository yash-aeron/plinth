import { X } from 'lucide-react';
import { useEffect } from 'react';

interface ShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const SHORTCUTS: { keys: string; desc: string }[] = [
  { keys: 'Space', desc: 'Play or pause' },
  { keys: '← / →', desc: 'Seek backward / forward 5s' },
  { keys: 'Shift + ← / →', desc: 'Previous / next song (also P / N)' },
  { keys: '↑ / ↓', desc: 'Volume up / down' },
  { keys: 'M', desc: 'Mute / unmute' },
  { keys: 'L', desc: 'Like / unlike current song' },
  { keys: 'T', desc: 'Toggle Light / Dark theme' },
  { keys: '/  or  Ctrl+K', desc: 'Search library' },
  { keys: '1 – 4', desc: 'Switch Now Playing / Library / Stats / Devices' },
  { keys: '?', desc: 'Show keyboard shortcuts' },
  { keys: 'Esc', desc: 'Close open dialog or menu' },
];

export function ShortcutsModal({ open, onClose }: ShortcutsModalProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Keyboard Shortcuts"
      style={{
        position: 'fixed',
        inset: 0,
        zIndex: 75,
        background: 'rgba(15, 14, 12, 0.56)',
        display: 'grid',
        placeItems: 'center',
        padding: 20,
      }}
      onClick={onClose}
    >
      <div
        style={{
          width: 'min(440px, 100%)',
          background: 'var(--bg-canvas)',
          border: '1px solid var(--border-strong)',
          padding: 22,
          display: 'flex',
          flexDirection: 'column',
          gap: 14,
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            paddingBottom: 10,
            borderBottom: '1px solid var(--border-hairline)',
          }}
        >
          <h2 className="font-editorial" style={{ margin: 0, fontSize: 24, fontWeight: 400 }}>
            Keyboard Shortcuts
          </h2>
          <button type="button" className="win-btn" onClick={onClose} aria-label="Close shortcuts">
            <X size={15} />
          </button>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          {SHORTCUTS.map((item) => (
            <div
              key={item.keys}
              style={{
                display: 'flex',
                justifyContent: 'space-between',
                alignItems: 'center',
                gap: 14,
                padding: '7px 0',
                borderBottom: '1px solid var(--border-hairline)',
              }}
            >
              <span style={{ fontSize: 13, color: 'var(--text-secondary)' }}>{item.desc}</span>
              <kbd
                className="font-mono"
                style={{
                  fontSize: 10,
                  padding: '2px 7px',
                  border: '1px solid var(--border-strong)',
                  background: 'var(--bg-recessed)',
                  whiteSpace: 'nowrap',
                }}
              >
                {item.keys}
              </kbd>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
