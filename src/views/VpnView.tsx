import { useMemo, useState } from 'react';
import {
  ClipboardPaste,
  Code2,
  Copy,
  Gauge,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  X,
  Zap,
} from 'lucide-react';
import { api } from '../api';
import type { AppData, GeneratedConfigs, RuntimeStatus, ServerNode } from '../types';
import { CountryFlag, cleanServerName, detectCountryCode } from '../utils/countryFlag';

interface Props {
  data: AppData;
  status: RuntimeStatus;
  onDataChange: (d: AppData) => void;
  onStatusRefresh: () => Promise<void>;
  onError: (msg: string | null) => void;
}

function formatBytes(bytes: number | null): string {
  if (bytes == null || bytes === 0) return '0 Б';
  const units = ['Б', 'КБ', 'МБ', 'ГБ', 'ТБ'];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(val >= 10 || idx === 0 ? 0 : 1)} ${units[idx]}`;
}

function formatExpire(ts: number | null): string {
  if (!ts || ts <= 0) return 'Без лимита';
  return new Date(ts * 1000).toLocaleDateString('ru-RU');
}

export default function VpnView({
  data,
  status,
  onDataChange,
  onStatusRefresh,
  onError,
}: Props) {
  const [subUrl, setSubUrl] = useState('');
  const [subName, setSubName] = useState('');
  const [rawInput, setRawInput] = useState('');
  const [search, setSearch] = useState('');
  const [busy, setBusy] = useState<string | null>(null);
  const [pingingId, setPingingId] = useState<string | null>(null);
  const [configModal, setConfigModal] = useState<GeneratedConfigs | null>(null);
  const [configTab, setConfigTab] = useState<'xray' | 'singbox'>('xray');
  const [copied, setCopied] = useState(false);

  const filteredServers = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return data.servers;
    return data.servers.filter((s) => {
      const code = detectCountryCode(s.name)?.toLowerCase() || '';
      return (
        s.name.toLowerCase().includes(q) ||
        s.address.toLowerCase().includes(q) ||
        s.protocol.toLowerCase().includes(q) ||
        code.includes(q)
      );
    });
  }, [data.servers, search]);

  const handleAddSub = async () => {
    if (!subUrl.trim()) return;
    setBusy('add-sub');
    onError(null);
    try {
      const updated = await api.addSubscription(subUrl.trim(), subName.trim() || undefined);
      onDataChange(updated);
      setSubUrl('');
      setSubName('');
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleRefreshSub = async (id: string) => {
    setBusy(`sub-${id}`);
    onError(null);
    try {
      const updated = await api.refreshSubscription(id);
      onDataChange(updated);
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleDeleteSub = async (id: string) => {
    try {
      const updated = await api.deleteSubscription(id);
      onDataChange(updated);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleAddRaw = async (textOverride?: string) => {
    const text = (textOverride ?? rawInput).trim();
    if (!text) return;
    setBusy('add-raw');
    onError(null);
    try {
      const updated = await api.addServersFromText(text);
      onDataChange(updated);
      setRawInput('');
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handlePasteClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (!text.trim()) {
        onError('Буфер обмена пуст');
        return;
      }
      const trimmed = text.trim();
      const lower = trimmed.toLowerCase();
      if (
        lower.startsWith('http://') ||
        lower.startsWith('https://') ||
        lower.startsWith('happ://') ||
        lower.startsWith('v2raytun://') ||
        lower.startsWith('hiddify://') ||
        lower.startsWith('v2box://')
      ) {
        setSubUrl(trimmed);
      } else {
        await handleAddRaw(trimmed);
      }
    } catch {
      onError('Не удалось прочитать буфер обмена');
    }
  };

  const handlePingAll = async () => {
    setBusy('ping-all');
    try {
      const servers = await api.pingAllServers();
      onDataChange({ ...data, servers });
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handlePickFastest = async () => {
    const reachable = data.servers.filter((s) => s.ping_ms != null && s.ping_ms > 0);
    if (reachable.length === 0) {
      onError('Сначала выполните пинг серверов');
      return;
    }
    const fastest = reachable.reduce((a, b) => (a.ping_ms! <= b.ping_ms! ? a : b));
    setBusy('connect-' + fastest.id);
    onError(null);
    try {
      const updated = await api.selectServer(fastest.id);
      onDataChange(updated);
      await api.startVpn();
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleSelectServer = async (node: ServerNode) => {
    setBusy('connect-' + node.id);
    onError(null);
    try {
      const updated = await api.selectServer(node.id);
      onDataChange(updated);
      await api.startVpn();
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleShowConfig = async () => {
    try {
      const cfg = await api.getGeneratedConfigs();
      setConfigModal(cfg);
      setConfigTab('xray');
    } catch (e) {
      onError(String(e));
    }
  };

  const handleCopyConfig = async () => {
    if (!configModal) return;
    const text = JSON.stringify(
      configTab === 'xray' ? configModal.xray : configModal.singbox,
      null,
      2,
    );
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">VPN и подписки</h1>
          <p className="page-subtitle">
            Поддержка VLESS (Reality), VMess, Trojan и Shadowsocks — как в Happ
          </p>
        </div>
        <div className="row">
          <button className="btn" onClick={handlePasteClipboard}>
            <ClipboardPaste size={13} />
            <span>Из буфера</span>
          </button>
          <button
            className="btn"
            disabled={!data.selected_server_id}
            onClick={handleShowConfig}
          >
            <Code2 size={13} />
            <span>JSON конфиг</span>
          </button>
        </div>
      </div>

      {/* Add forms */}
      <div className="grid-2">
        <div className="card stack" style={{ gap: 8 }}>
          <div className="card-title">Добавить подписку</div>
          <input
            className="input"
            placeholder="https://... или happ://add/https://..."
            value={subUrl}
            onChange={(e) => setSubUrl(e.target.value)}
          />
          <div className="row">
            <input
              className="input"
              placeholder="Название (необязательно)"
              value={subName}
              onChange={(e) => setSubName(e.target.value)}
            />
            <button
              className="btn btn-primary"
              disabled={busy === 'add-sub' || !subUrl.trim()}
              onClick={handleAddSub}
            >
              <Plus size={13} />
              <span>{busy === 'add-sub' ? 'Загрузка…' : 'Добавить'}</span>
            </button>
          </div>
        </div>

        <div className="card stack" style={{ gap: 8 }}>
          <div className="card-title">Добавить сервер по ссылке</div>
          <input
            className="input mono"
            placeholder="vless://... или vmess://... или trojan://... или ss://..."
            value={rawInput}
            onChange={(e) => setRawInput(e.target.value)}
          />
          <div className="row">
            <span className="dim" style={{ fontSize: 11.5 }}>
              Можно вставить сразу несколько ссылок
            </span>
            <span className="spacer" />
            <button
              className="btn btn-primary"
              disabled={busy === 'add-raw' || !rawInput.trim()}
              onClick={() => handleAddRaw()}
            >
              <Plus size={13} />
              <span>Импорт</span>
            </button>
          </div>
        </div>
      </div>

      {/* Subscriptions */}
      {data.subscriptions.length > 0 && (
        <div className="stack" style={{ gap: 8 }}>
          <div className="muted" style={{ fontSize: 12, fontWeight: 500 }}>
            Подписки ({data.subscriptions.length})
          </div>
          <div className="grid-2">
            {data.subscriptions.map((sub) => {
              const used = (sub.upload || 0) + (sub.download || 0);
              const total = sub.total || 0;
              const pct = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : null;
              return (
                <div key={sub.id} className="card stack" style={{ gap: 8 }}>
                  <div className="row" style={{ justifyContent: 'space-between' }}>
                    <span style={{ fontWeight: 600 }}>{sub.name}</span>
                    <div className="row">
                      <button
                        className="btn btn-sm"
                        title="Обновить подписку"
                        disabled={busy === `sub-${sub.id}`}
                        onClick={() => handleRefreshSub(sub.id)}
                      >
                        <RefreshCw size={12} />
                      </button>
                      <button
                        className="btn btn-sm btn-danger"
                        title="Удалить подписку"
                        onClick={() => handleDeleteSub(sub.id)}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                  <div className="row dim" style={{ fontSize: 11.5, justifyContent: 'space-between' }}>
                    <span className="mono">
                      {total > 0
                        ? `${formatBytes(used)} / ${formatBytes(total)} (${pct}%)`
                        : 'Трафик: без лимита'}
                    </span>
                    <span>До: {formatExpire(sub.expire)}</span>
                  </div>
                  {pct != null && (
                    <div
                      style={{
                        height: 4,
                        borderRadius: 2,
                        background: 'var(--bg-input)',
                        overflow: 'hidden',
                      }}
                    >
                      <div
                        style={{
                          width: `${pct}%`,
                          height: '100%',
                          background: pct > 85 ? 'var(--amber)' : 'var(--green)',
                        }}
                      />
                    </div>
                  )}
                  <div className="dim" style={{ fontSize: 11 }}>
                    Обновлено: {sub.updated_at || '—'}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Server toolbar */}
      <div className="row">
        <div style={{ position: 'relative', flex: 1, maxWidth: 320 }}>
          <Search
            size={13}
            style={{
              position: 'absolute',
              left: 10,
              top: '50%',
              transform: 'translateY(-50%)',
              color: 'var(--text-muted)',
            }}
          />
          <input
            className="input"
            style={{ paddingLeft: 30 }}
            placeholder="Поиск сервера…"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <span className="spacer" />
        <button
          className="btn"
          disabled={busy === 'ping-all' || data.servers.length === 0}
          onClick={handlePingAll}
        >
          <Gauge size={13} />
          <span>{busy === 'ping-all' ? 'Замер задержки…' : 'Пинг всех'}</span>
        </button>
        <button
          className="btn"
          disabled={data.servers.length === 0}
          onClick={handlePickFastest}
        >
          <Zap size={13} />
          <span>Самый быстрый</span>
        </button>
      </div>

      {/* Server list */}
      <div className="list">
        {filteredServers.length === 0 ? (
          <div className="list-row muted" style={{ justifyContent: 'center', padding: 28 }}>
            Нет серверов. Добавьте подписку по URL или вставьте ссылку из буфера обмена.
          </div>
        ) : (
          filteredServers.map((node) => {
            const isSelected = node.id === data.selected_server_id;
            const pingColor =
              node.ping_ms == null
                ? ''
                : node.ping_ms < 200
                ? 'green'
                : node.ping_ms < 500
                ? 'amber'
                : 'red';
            return (
              <div
                key={node.id}
                className={`list-row selectable ${isSelected ? 'selected' : ''}`}
                onClick={() => handleSelectServer(node)}
              >
                <span
                  className={`status-dot ${
                    busy === 'connect-' + node.id
                      ? 'warn'
                      : isSelected && status.vpn_running
                      ? 'on'
                      : ''
                  }`}
                  title={isSelected ? 'Выбран' : ''}
                />
                <CountryFlag code={detectCountryCode(node.name)} />
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div
                    style={{
                      fontWeight: isSelected ? 600 : 500,
                      whiteSpace: 'nowrap',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                    }}
                  >
                    {cleanServerName(node.name)}
                  </div>
                  <div className="dim mono" style={{ fontSize: 11.5 }}>
                    {node.address}:{node.port}
                  </div>
                </div>
                <span className="badge mono" style={{ textTransform: 'uppercase' }}>
                  {node.protocol === 'xray_json'
                    ? String(node.params?.display_protocol || 'xray')
                    : node.protocol}
                </span>
                <span
                  className={`badge mono ${pingColor}`}
                  style={{ minWidth: 64, justifyContent: 'center' }}
                  title="Реальная задержка через VPN-туннель"
                >
                  {node.ping_ms != null ? `${node.ping_ms} мс` : '—'}
                </span>
                <button
                  className="btn btn-sm"
                  title="Проверить реальную задержку через VPN"
                  disabled={pingingId === node.id || busy === 'ping-all'}
                  onClick={async (e) => {
                    e.stopPropagation();
                    setPingingId(node.id);
                    try {
                      const ms = await api.pingServer(node.id);
                      onDataChange({
                        ...data,
                        servers: data.servers.map((s) =>
                          s.id === node.id ? { ...s, ping_ms: ms } : s,
                        ),
                      });
                    } catch (err) {
                      onError(String(err));
                    } finally {
                      setPingingId(null);
                    }
                  }}
                >
                  <RefreshCw size={11} />
                </button>
                <button
                  className="btn btn-sm btn-danger"
                  onClick={async (e) => {
                    e.stopPropagation();
                    const updated = await api.deleteServer(node.id);
                    onDataChange(updated);
                  }}
                >
                  <Trash2 size={11} />
                </button>
              </div>
            );
          })
        )}
      </div>

      {/* JSON Config Modal */}
      {configModal && (
        <div className="modal-backdrop" onClick={() => setConfigModal(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <div className="segmented">
                <button
                  className={configTab === 'xray' ? 'active' : ''}
                  onClick={() => setConfigTab('xray')}
                >
                  Xray (xray.json)
                </button>
                <button
                  className={configTab === 'singbox' ? 'active' : ''}
                  onClick={() => setConfigTab('singbox')}
                >
                  TUN (sing-box.json)
                </button>
              </div>
              <div className="row">
                <button className="btn btn-sm" onClick={handleCopyConfig}>
                  <Copy size={12} />
                  <span>{copied ? 'Скопировано' : 'Копировать'}</span>
                </button>
                <button className="btn btn-sm" onClick={() => setConfigModal(null)}>
                  <X size={13} />
                </button>
              </div>
            </div>
            <div className="modal-body">
              <pre className="code-block">
                {JSON.stringify(
                  configTab === 'xray' ? configModal.xray : configModal.singbox,
                  null,
                  2,
                )}
              </pre>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
