import { useState } from 'react';
import {
  AlertTriangle,
  Globe,
  Power,
  RefreshCw,
  Send,
  ShieldCheck,
  Wifi,
  Zap,
} from 'lucide-react';
import { api } from '../api';
import type { AppData, RuntimeStatus, VpnMode } from '../types';

interface Props {
  data: AppData;
  status: RuntimeStatus;
  strategies: string[];
  onDataChange: (d: AppData) => void;
  onStatusRefresh: () => Promise<void>;
  onError: (msg: string | null) => void;
  onNavigate: (tab: 'vpn' | 'zapret' | 'telegram' | 'routing' | 'logs' | 'settings') => void;
}

export default function OverviewView({
  data,
  status,
  strategies,
  onDataChange,
  onStatusRefresh,
  onError,
  onNavigate,
}: Props) {
  const [vpnBusy, setVpnBusy] = useState(false);
  const [zapretBusy, setZapretBusy] = useState(false);
  const [tgBusy, setTgBusy] = useState(false);
  const [pingBusy, setPingBusy] = useState(false);

  const selectedServer =
    data.servers.find((s) => s.id === data.selected_server_id) ||
    data.servers[0] ||
    null;

  const handleToggleVpn = async () => {
    setVpnBusy(true);
    onError(null);
    try {
      if (status.vpn_running) {
        await api.stopVpn();
      } else {
        await api.startVpn();
      }
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setVpnBusy(false);
    }
  };

  const handleModeChange = async (mode: VpnMode) => {
    try {
      const updated = await api.setVpnMode(mode);
      onDataChange(updated);
      if (status.vpn_running) {
        setVpnBusy(true);
        await api.startVpn();
        await onStatusRefresh();
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setVpnBusy(false);
    }
  };

  const handleToggleZapret = async () => {
    setZapretBusy(true);
    onError(null);
    try {
      if (status.zapret_running) {
        await api.stopZapret();
      } else {
        await api.startZapret(data.selected_zapret_strategy || undefined);
      }
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setZapretBusy(false);
    }
  };

  const handleQuickPing = async () => {
    if (!selectedServer) return;
    setPingBusy(true);
    try {
      const ms = await api.pingServer(selectedServer.id);
      const updatedServers = data.servers.map((s) =>
        s.id === selectedServer.id ? { ...s, ping_ms: ms } : s,
      );
      onDataChange({ ...data, servers: updatedServers });
    } catch (e) {
      onError(String(e));
    } finally {
      setPingBusy(false);
    }
  };

  const handleSelectStrategy = async (strategy: string) => {
    try {
      const updated = await api.selectZapretStrategy(strategy);
      onDataChange(updated);
      if (status.zapret_running) {
        setZapretBusy(true);
        await api.startZapret(strategy);
        await onStatusRefresh();
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setZapretBusy(false);
    }
  };

  const anyActive =
    status.vpn_running ||
    status.zapret_running ||
    status.zapret_service_running ||
    status.tg_running;

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">Обзор</h1>
          <p className="page-subtitle">
            Единый центр управления VPN, Zapret и Telegram-прокси
          </p>
        </div>
        <div className="row">
          <span className={`badge ${status.is_admin ? 'green' : 'amber'}`}>
            {status.is_admin ? 'Администратор' : 'Нет прав админа'}
          </span>
        </div>
      </div>

      {/* Hero Status Strip */}
      <div className="hero-strip">
        <span className={`stat-chip ${status.vpn_running ? 'active' : ''}`}>
          <span className={`status-dot ${status.vpn_running ? 'on' : ''}`} />
          <span>
            VPN: {status.vpn_running ? (status.vpn_mode === 'tun' ? 'TUN' : 'Прокси') : 'Выкл'}
          </span>
        </span>
        <span
          className={`stat-chip ${
            status.zapret_running || status.zapret_service_running ? 'active' : ''
          }`}
        >
          <span
            className={`status-dot ${
              status.zapret_running || status.zapret_service_running ? 'on' : ''
            }`}
          />
          <span>
            Zapret:{' '}
            {status.zapret_service_running
              ? 'В фоне'
              : status.zapret_running
              ? 'Активен'
              : 'Выкл'}
          </span>
        </span>
        <span className={`stat-chip ${status.tg_running ? 'active' : ''}`}>
          <span className={`status-dot ${status.tg_running ? 'on' : ''}`} />
          <span>Telegram: {status.tg_running ? 'В фоне' : 'Выкл'}</span>
        </span>
        <span className="spacer" />
        <button
          className="btn btn-sm"
          disabled={!anyActive}
          onClick={async () => {
            onError(null);
            try {
              await api.cleanInternet();
              await onStatusRefresh();
            } catch (e) {
              onError(String(e));
            }
          }}
        >
          <Wifi size={13} />
          <span>Чистый интернет</span>
        </button>
      </div>

      {status.warnings.map((w, idx) => (
        <div key={idx} className="banner warn">
          <AlertTriangle size={15} />
          <span>{w}</span>
        </div>
      ))}

      {status.vpn_running &&
        status.zapret_running &&
        status.excluded_vpn_ips.length > 0 && (
          <div className="banner ok">
            <ShieldCheck size={15} />
            <span>
              Умная защита активна: IP VPN-сервера{' '}
              <span className="mono">{status.excluded_vpn_ips.join(', ')}</span>{' '}
              исключён из обработки Zapret.
            </span>
          </div>
        )}

      <div className="grid-2">
        {/* VPN Card */}
        <section className="card card-interactive stack">
          <div className="card-header" style={{ marginBottom: 0 }}>
            <div className="row" style={{ gap: 12 }}>
              <span className={`icon-box ${status.vpn_running ? 'active' : ''}`}>
                <Globe size={17} />
              </span>
              <div>
                <h2 className="card-title">VPN (Xray / sing-box)</h2>
                <p className="card-desc">
                  {status.vpn_running
                    ? status.vpn_mode === 'tun'
                      ? 'Весь трафик через TUN-адаптер'
                      : `Системный прокси 127.0.0.1:${status.http_port}`
                    : 'Отключён'}
                </p>
              </div>
            </div>
            <span className={`badge ${status.vpn_running ? 'green' : ''}`}>
              {status.vpn_running ? 'Подключено' : 'Выкл'}
            </span>
          </div>

          <button
            className={`btn-power ${status.vpn_running ? 'active' : ''}`}
            disabled={vpnBusy || (!selectedServer && !status.vpn_running)}
            onClick={handleToggleVpn}
          >
            <Power size={15} />
            <span>
              {vpnBusy
                ? 'Применение…'
                : status.vpn_running
                ? 'Отключить VPN'
                : 'Подключить VPN'}
            </span>
          </button>

          <div className="stack" style={{ gap: 6 }}>
            <div className="row" style={{ justifyContent: 'space-between' }}>
              <span className="muted" style={{ fontSize: 12 }}>
                Активный сервер
              </span>
              <button
                className="btn btn-sm"
                onClick={() => onNavigate('vpn')}
              >
                Все серверы ({data.servers.length})
              </button>
            </div>
            <div className="row">
              <select
                className="select"
                value={data.selected_server_id || ''}
                disabled={vpnBusy}
                onChange={async (e) => {
                  const id = e.target.value;
                  if (!id) return;
                  setVpnBusy(true);
                  onError(null);
                  try {
                    const updated = await api.selectServer(id);
                    onDataChange(updated);
                    await api.startVpn();
                    await onStatusRefresh();
                  } catch (err) {
                    onError(String(err));
                  } finally {
                    setVpnBusy(false);
                  }
                }}
              >
                {data.servers.length === 0 && (
                  <option value="">Нет серверов — добавьте в разделе VPN</option>
                )}
                {data.servers.map((s) => (
                  <option key={s.id} value={s.id}>
                    [{s.protocol.toUpperCase()}] {s.name}
                    {s.ping_ms != null ? ` (${s.ping_ms} мс)` : ''}
                  </option>
                ))}
              </select>
              <button
                className="btn"
                title="Проверить реальную задержку через VPN"
                disabled={!selectedServer || pingBusy}
                onClick={handleQuickPing}
              >
                <RefreshCw size={13} />
              </button>
            </div>
          </div>

          <div className="row" style={{ justifyContent: 'space-between' }}>
            <span className="muted" style={{ fontSize: 12 }}>
              Режим работы
            </span>
            <div className="segmented">
              <button
                className={data.vpn_mode === 'system_proxy' ? 'active' : ''}
                onClick={() => handleModeChange('system_proxy')}
              >
                Системный прокси
              </button>
              <button
                className={data.vpn_mode === 'tun' ? 'active' : ''}
                onClick={() => handleModeChange('tun')}
              >
                TUN
              </button>
            </div>
          </div>

          <div className="kv-grid dim">
            <span>SOCKS5 / HTTP</span>
            <span className="mono">
              127.0.0.1:{data.settings.socks_port} / {data.settings.http_port}
            </span>
            <span>IP сервера</span>
            <span className="mono">
              {status.active_server_ip || selectedServer?.address || '—'}
            </span>
            <span>Реальная задержка</span>
            <span
              className="mono"
              style={{
                color:
                  selectedServer?.ping_ms == null
                    ? 'var(--text-muted)'
                    : selectedServer.ping_ms < 200
                    ? 'var(--green)'
                    : selectedServer.ping_ms < 500
                    ? 'var(--amber)'
                    : 'var(--red)',
              }}
            >
              {selectedServer?.ping_ms != null ? `${selectedServer.ping_ms} мс` : '—'}
            </span>
          </div>
        </section>

        {/* Zapret Card */}
        <section className="card card-interactive stack">
          <div className="card-header" style={{ marginBottom: 0 }}>
            <div className="row" style={{ gap: 12 }}>
              <span
                className={`icon-box ${
                  status.zapret_running || status.zapret_service_running ? 'active' : ''
                }`}
              >
                <Zap size={17} />
              </span>
              <div>
                <h2 className="card-title">Zapret v{status.zapret_version}</h2>
                <p className="card-desc">
                  {status.zapret_service_running
                    ? `В фоне (автозапуск): ${status.active_zapret_strategy || status.zapret_service_strategy || '—'}`
                    : status.zapret_running
                    ? `Активен: ${status.active_zapret_strategy || '—'}`
                    : 'Отключён'}
                </p>
              </div>
            </div>
            <span
              className={`badge ${
                status.zapret_running || status.zapret_service_running ? 'green' : ''
              }`}
            >
              {status.zapret_service_running
                ? 'В фоне'
                : status.zapret_running
                ? 'Активен'
                : 'Выкл'}
            </span>
          </div>

          <button
            className={`btn-power ${status.zapret_running ? 'active' : ''}`}
            disabled={zapretBusy}
            onClick={handleToggleZapret}
          >
            <Power size={15} />
            <span>
              {zapretBusy
                ? 'Применение…'
                : status.zapret_running
                ? 'Остановить Zapret'
                : 'Запустить Zapret (в фоне)'}
            </span>
          </button>

          <div className="stack" style={{ gap: 6 }}>
            <div className="row" style={{ justifyContent: 'space-between' }}>
              <span className="muted" style={{ fontSize: 12 }}>
                Стратегия (.bat)
              </span>
              <button
                className="btn btn-sm"
                onClick={() => onNavigate('zapret')}
              >
                Настройки и тест
              </button>
            </div>
            <select
              className="select mono"
              value={data.selected_zapret_strategy || ''}
              onChange={(e) => handleSelectStrategy(e.target.value)}
            >
              {strategies.map((st) => (
                <option key={st} value={st}>
                  {st}
                </option>
              ))}
            </select>
          </div>

          <div className="kv-grid dim">
            <span>Доступно .bat</span>
            <span className="mono">{strategies.length}</span>
            <span>Служба Windows</span>
            <span>
              {status.zapret_service_installed
                ? status.zapret_service_running
                  ? 'Установлена и работает'
                  : 'Установлена (остановлена)'
                : 'Не установлена'}
            </span>
          </div>
        </section>
      </div>

      {/* Telegram WS Proxy Compact Card */}
      <section className="card card-interactive">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 12 }}>
          <div className="row" style={{ gap: 12 }}>
            <span className={`icon-box ${status.tg_running ? 'active' : ''}`}>
              <Send size={17} />
            </span>
            <div>
              <div className="row" style={{ gap: 8 }}>
                <span style={{ fontWeight: 600, fontSize: 14 }}>
                  Telegram WS-прокси v{status.tg_version}
                </span>
                <span className={`badge ${status.tg_running ? 'green' : ''}`}>
                  {status.tg_running ? (status.tg_autostart ? 'В фоне' : 'Работает') : 'Выкл'}
                </span>
              </div>
              <div className="dim mono" style={{ fontSize: 12 }}>
                127.0.0.1:{status.tg_port}
                {status.tg_running
                  ? ` · сессий: ${status.tg_stats.active_sessions} · скачано: ${status.tg_stats.download || '0B'}`
                  : ' · ускорение и обход блокировок для Telegram Desktop'}
              </div>
            </div>
          </div>
          <div className="row">
            <button
              className="btn"
              onClick={() => api.openTgInTelegram().catch((e) => onError(String(e)))}
            >
              <Send size={13} />
              <span>Открыть в TG</span>
            </button>
            <button className="btn" onClick={() => onNavigate('telegram')}>
              Настроить
            </button>
            <button
              className={`btn ${status.tg_running ? 'btn-danger' : 'btn-primary'}`}
              disabled={tgBusy}
              onClick={async () => {
                setTgBusy(true);
                onError(null);
                try {
                  if (status.tg_running) {
                    await api.stopTgProxy();
                  } else {
                    await api.startTgProxy();
                  }
                  await onStatusRefresh();
                } catch (e) {
                  onError(String(e));
                } finally {
                  setTgBusy(false);
                }
              }}
            >
              <Power size={13} />
              <span>
                {tgBusy ? '…' : status.tg_running ? 'Остановить' : 'Запустить (в фоне)'}
              </span>
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
