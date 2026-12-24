import { Download, Laptop, Play, Radio, RefreshCw, Smartphone, Trash2, Wifi } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { formatTime } from '../components/WaveformScrubber';
import {
  browsePeerCatalog,
  getSyncNodeInfo,
  listLanPeers,
  mirrorRemoteTrack,
  onMirrorProgress,
  pairLanPeer,
  regeneratePairingPin,
  streamRemoteTrack,
  syncWithPeer,
  unpairLanPeer,
  type LanPeer,
  type MergeSummary,
  type MirrorProgressPayload,
  type RemoteTrackInfo,
  type SyncNodeInfo,
} from '../lib/tauriBridge';

interface SyncViewProps {
  isTauri: boolean;
  studioMode?: boolean;
  targetOs: string;
  onTrackMirrored?: () => void;
  onStreamStarted?: (track: RemoteTrackInfo) => void;
}

export function SyncView({
  isTauri,
  studioMode = false,
  targetOs,
  onTrackMirrored,
  onStreamStarted,
}: SyncViewProps) {
  const [nodeInfo, setNodeInfo] = useState<SyncNodeInfo | null>(null);
  const [peers, setPeers] = useState<LanPeer[]>([]);
  const [manualHost, setManualHost] = useState('');
  const [manualPort, setManualPort] = useState('48910');
  const [manualPin, setManualPin] = useState('');
  const [peerPins, setPeerPins] = useState<Record<string, string>>({});
  const [statusNote, setStatusNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [browsingPeer, setBrowsingPeer] = useState<LanPeer | null>(null);
  const [remoteTracks, setRemoteTracks] = useState<RemoteTrackInfo[]>([]);
  const [mirrorProgress, setMirrorProgress] = useState<MirrorProgressPayload | null>(null);

  const refreshAll = useCallback(async () => {
    if (!isTauri) return;
    const [info, discovered] = await Promise.all([getSyncNodeInfo(), listLanPeers()]);
    setNodeInfo(info);
    setPeers(discovered);
  }, [isTauri]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    if (!isTauri) return;
    const unsubPromise = onMirrorProgress(setMirrorProgress);
    return () => {
      void unsubPromise.then((u) => u());
    };
  }, [isTauri]);

  const handlePair = async (address: string, port: number, pin: string) => {
    if (!isTauri || !pin.trim()) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const peer = await pairLanPeer(address.trim(), port, pin.trim());
      setStatusNote(`Paired with ${peer.name} (${peer.address}:${peer.port})`);
      setManualPin('');
      await refreshAll();
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSyncPeer = async (peer: LanPeer) => {
    if (!isTauri) return;
    setBusy(true);
    try {
      const summary: MergeSummary = await syncWithPeer(peer.deviceId);
      setStatusNote(
        `Synced with ${peer.name}: ${summary.playlistsUpdated} playlists merged, ${summary.sessionsInserted} new sessions.`,
      );
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleBrowsePeer = async (peer: LanPeer) => {
    if (!isTauri) return;
    setBusy(true);
    setStatusNote(null);
    try {
      const cat = await browsePeerCatalog(peer.deviceId);
      setBrowsingPeer(peer);
      setRemoteTracks(cat);
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleMirrorTrack = async (track: RemoteTrackInfo) => {
    if (!isTauri || !browsingPeer) return;
    setBusy(true);
    try {
      await mirrorRemoteTrack(browsingPeer.deviceId, track.id);
      setStatusNote(`Mirrored "${track.title}" for offline playback.`);
      setMirrorProgress(null);
      onTrackMirrored?.();
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleStreamTrack = async (track: RemoteTrackInfo) => {
    if (!isTauri || !browsingPeer) return;
    setBusy(true);
    try {
      await streamRemoteTrack(browsingPeer.deviceId, track.id);
      setStatusNote(`Streaming "${track.title}" from ${browsingPeer.name} over LAN.`);
      onStreamStarted?.(track);
    } catch (err) {
      setStatusNote(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="editorial-page" aria-label="Local Network Sync">
      <div className="page-masthead">
        <div>
          <div className="track-kicker" style={{ marginBottom: 6 }}>
            <span>{studioMode ? 'MDNS-SD + AXUM / ZERO-CLOUD LAN SYNC' : 'WI-FI SYNC · NO CLOUD'}</span>
          </div>
          <h1 className="page-title">{studioMode ? 'Local Network Sync' : 'Sync Devices'}</h1>
        </div>

        <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
          <span className="hardware-pill is-active">
            <Radio size={11} />
            <span>{isTauri ? (studioMode ? 'mDNS + Axum Live' : 'Wi-Fi Ready') : 'Preview'}</span>
          </span>
          {isTauri && (
            <button type="button" className="hardware-pill" onClick={() => void refreshAll()}>
              <RefreshCw size={11} />
              <span>{studioMode ? 'Discover Peers' : 'Refresh'}</span>
            </button>
          )}
        </div>
      </div>

      {statusNote && (
        <div
          className="font-mono"
          style={{
            padding: '10px 14px',
            border: '1px solid var(--accent)',
            background: 'var(--accent-soft)',
            fontSize: 11,
          }}
        >
          {statusNote}
        </div>
      )}

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))', gap: 20 }}>
        {/* This Device Identity & QR Pairing */}
        <div
          style={{
            border: '1px solid var(--border-strong)',
            background: 'var(--bg-recessed)',
            padding: 22,
            display: 'flex',
            flexDirection: 'column',
            gap: 14,
          }}
        >
          <div className="signal-label-row">
            <span>{studioMode ? 'This Node' : 'This Device'}</span>
            <Laptop size={14} />
          </div>
          <div className="font-editorial" style={{ fontSize: 26 }}>
            {nodeInfo?.name ?? 'Plinth Workstation'}
          </div>
          <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
            {(nodeInfo?.platform ?? targetOs).toUpperCase()} ·{' '}
            {nodeInfo ? `${nodeInfo.address}:${nodeInfo.port}` : '127.0.0.1:48910'}
          </div>

          <div
            style={{
              padding: 14,
              border: '1px dashed var(--border-strong)',
              background: 'var(--bg-elevated)',
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              gap: 16,
            }}
          >
            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div>
                <div className="tech-spec-label">LAN PAIRING PIN</div>
                <div className="font-mono" style={{ fontSize: 24, letterSpacing: '0.18em' }}>
                  {nodeInfo?.pin ?? '482910'}
                </div>
              </div>
              {isTauri && (
                <button
                  type="button"
                  className="hardware-pill"
                  onClick={() => void regeneratePairingPin().then(setNodeInfo)}
                >
                  <RefreshCw size={10} />
                  <span>New PIN</span>
                </button>
              )}
            </div>

            {nodeInfo?.qrSvg ? (
              <div className="qr-frame">
                <img
                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(nodeInfo.qrSvg)}`}
                  alt="Pairing QR code"
                />
              </div>
            ) : (
              <span className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
                QR READY
              </span>
            )}
          </div>
        </div>

        {/* Manual Pair by IP/Port/PIN */}
        <div
          style={{
            border: '1px solid var(--border-hairline)',
            background: 'var(--bg-recessed)',
            padding: 22,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          <div className="signal-label-row">
            <span>{studioMode ? 'Direct LAN Pairing' : 'Pair Manually'}</span>
            <Wifi size={14} />
          </div>
          <div className="font-editorial" style={{ fontSize: 22 }}>
            {studioMode ? 'Connect to Windows or Android Node' : 'Connect Another Device'}
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 90px', gap: 8 }}>
            <input
              type="text"
              value={manualHost}
              onChange={(e) => setManualHost(e.target.value)}
              placeholder="Peer IP (e.g. 192.168.1.48)"
              style={{
                height: 32,
                padding: '0 10px',
                border: '1px solid var(--border-strong)',
                background: 'var(--bg-elevated)',
                fontSize: 12,
              }}
            />
            <input
              type="number"
              value={manualPort}
              onChange={(e) => setManualPort(e.target.value)}
              placeholder="48910"
              style={{
                height: 32,
                padding: '0 10px',
                border: '1px solid var(--border-strong)',
                background: 'var(--bg-elevated)',
                fontSize: 12,
              }}
            />
          </div>
          <div style={{ display: 'flex', gap: 8 }}>
            <input
              type="text"
              value={manualPin}
              onChange={(e) => setManualPin(e.target.value)}
              placeholder="6-digit PIN"
              maxLength={6}
              style={{
                flex: 1,
                height: 32,
                padding: '0 10px',
                border: '1px solid var(--border-strong)',
                background: 'var(--bg-elevated)',
                fontSize: 12,
                letterSpacing: '0.16em',
              }}
            />
            <button
              type="button"
              className="mech-btn is-primary"
              disabled={!isTauri || busy || !manualHost.trim() || !manualPin.trim()}
              onClick={() => void handlePair(manualHost, Number(manualPort) || 48910, manualPin)}
            >
              PAIR
            </button>
          </div>
          <div className="font-mono" style={{ fontSize: 10, color: 'var(--text-tertiary)' }}>
            {studioMode ? (
              <>
                Devices on the same Wi-Fi also appear automatically below via mDNS (<code>_plinth._tcp.local.</code>).
              </>
            ) : (
              'Devices on the same Wi-Fi appear automatically below.'
            )}
          </div>
        </div>
      </div>

      {/* Discovered & Paired Peers */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        <div className="signal-label-row">
          <span>Discovered &amp; Paired Devices ({peers.length})</span>
          {studioMode && <span>CONFLICT-FREE LWW SYNC</span>}
        </div>

        {peers.length === 0 ? (
          <div
            className="font-mono"
            style={{
              padding: 20,
              border: '1px dashed var(--border-hairline)',
              color: 'var(--text-tertiary)',
              fontSize: 11,
            }}
          >
            No peers discovered yet. Start Plinth on Windows and Android on the same Wi-Fi or pair manually above.
          </div>
        ) : (
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(300px, 1fr))', gap: 16 }}>
            {peers.map((peer) => (
              <div
                key={peer.deviceId}
                style={{
                  border: '1px solid var(--border-strong)',
                  background: 'var(--bg-recessed)',
                  padding: 18,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 10,
                }}
              >
                <div className="signal-label-row">
                  <span style={{ color: peer.online ? 'var(--accent)' : 'var(--text-tertiary)' }}>
                    {peer.paired ? 'PAIRED' : 'DISCOVERED'} · {peer.online ? 'ONLINE' : 'OFFLINE'}
                  </span>
                  <Smartphone size={14} />
                </div>
                <div className="font-editorial" style={{ fontSize: 22 }}>
                  {peer.name}
                </div>
                <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                  {peer.platform.toUpperCase()} · {peer.address}:{peer.port}
                </div>

                {peer.paired ? (
                  <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                    <button
                      type="button"
                      className="hardware-pill is-active"
                      disabled={busy}
                      onClick={() => void handleSyncPeer(peer)}
                    >
                      <RefreshCw size={11} />
                      <span>Sync Playlists &amp; Stats</span>
                    </button>
                    <button
                      type="button"
                      className="hardware-pill"
                      disabled={busy}
                      onClick={() => void handleBrowsePeer(peer)}
                    >
                      <span>Browse Library</span>
                    </button>
                    <button
                      type="button"
                      className="hardware-pill"
                      onClick={() => void unpairLanPeer(peer.deviceId).then(setPeers)}
                    >
                      <Trash2 size={11} />
                      <span>Unpair</span>
                    </button>
                  </div>
                ) : (
                  <div style={{ display: 'flex', gap: 8, marginTop: 4 }}>
                    <input
                      type="text"
                      value={peerPins[peer.deviceId] ?? ''}
                      onChange={(e) =>
                        setPeerPins((prev) => ({ ...prev, [peer.deviceId]: e.target.value }))
                      }
                      placeholder="Enter PIN"
                      maxLength={6}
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
                      disabled={busy}
                      onClick={() =>
                        void handlePair(peer.address, peer.port, peerPins[peer.deviceId] ?? '')
                      }
                    >
                      Pair
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Remote Peer Library Browser (Stream LAN or Mirror Offline) */}
      {browsingPeer && (
        <div
          style={{
            border: '1px solid var(--border-strong)',
            background: 'var(--bg-recessed)',
            padding: 20,
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          <div className="signal-label-row">
            <span>
              Remote Archive — {browsingPeer.name} ({remoteTracks.length} tracks)
            </span>
            {mirrorProgress && (
              <span style={{ color: 'var(--accent)' }}>
                TRANSFERRING {Math.round(mirrorProgress.downloadedBytes / 1024)} KB
                {mirrorProgress.totalBytes > 0
                  ? ` / ${Math.round(mirrorProgress.totalBytes / 1024)} KB`
                  : ''}
              </span>
            )}
          </div>

          <div style={{ overflowX: 'auto' }}>
            <table className="editorial-table">
              <thead>
                <tr>
                  <th>Title</th>
                  <th>Album</th>
                  <th>Format</th>
                  <th style={{ textAlign: 'right' }}>Time</th>
                  <th style={{ textAlign: 'right' }}>LAN Actions</th>
                </tr>
              </thead>
              <tbody>
                {remoteTracks.map((trk) => (
                  <tr key={trk.id}>
                    <td>
                      <div style={{ fontWeight: 500 }}>{trk.title}</div>
                      <div className="font-mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                        {trk.artist}
                      </div>
                    </td>
                    <td className="font-editorial" style={{ fontSize: 16 }}>
                      {trk.album}
                    </td>
                    <td className="font-mono" style={{ fontSize: 11 }}>
                      {trk.codec} · {(trk.sampleRateHz / 1000).toFixed(1)} kHz
                    </td>
                    <td className="font-mono" style={{ fontSize: 11, textAlign: 'right' }}>
                      {formatTime(trk.durationMs / 1000)}
                    </td>
                    <td style={{ textAlign: 'right' }}>
                      <div style={{ display: 'inline-flex', gap: 6 }}>
                        <button
                          type="button"
                          className="hardware-pill is-active"
                          disabled={busy}
                          onClick={() => void handleStreamTrack(trk)}
                        >
                          <Play size={10} />
                          <span>Stream</span>
                        </button>
                        <button
                          type="button"
                          className="hardware-pill"
                          disabled={busy}
                          onClick={() => void handleMirrorTrack(trk)}
                        >
                          <Download size={10} />
                          <span>{studioMode ? 'Mirror' : 'Download'}</span>
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </section>
  );
}
