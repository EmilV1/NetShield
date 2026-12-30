import { useCallback, useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  Activity,
  GitBranch,
  Globe,
  Moon,
  Send,
  Settings,
  Shield,
  Sun,
  Terminal,
  Wifi,
  Zap,
} from 'lucide-react';
import { api } from './api';
import type { AppData, LogEntry, RuntimeStatus } from './types';
import OverviewView from './views/OverviewView';
import VpnView from './views/VpnView';
import RoutingView from './views/RoutingView';
import ZapretView from './views/ZapretView';
import TelegramView from './views/TelegramView';
import LogsView from './views/LogsView';
import SettingsView from './views/SettingsView';

type Tab = 'overview' | 'vpn' | 'routing' | 'zapret' | 'telegram' | 'logs' | 'settings';

export default function App() {
  const [tab, setTab] = useState<Tab>('overview');
  const [data, setData] = useState<AppData | null>(null);
  const [status, setStatus] = useState<RuntimeStatus | null>(null);
  const [strategies, setStrategies] = useState<string[]>([]);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [error, setError] = useState<string | null>(null);

  const applyVisualPrefs = (theme?: string, uiStyle?: string) => {
    document.documentElement.setAttribute('data-theme', theme || 'dark');
    document.documentElement.setAttribute('data-style', uiStyle || 'obsidian');
  };

  const refreshAll = useCallback(async () => {
    try {
      const [appData, rtStatus, strats, initialLogs] = await Promise.all([
        api.getAppData(),
        api.getRuntimeStatus(),
        api.listZapretStrategies(),
        api.getLogs(),
      ]);
      setData(appData);
      setStatus(rtStatus);
      setStrategies(strats);
      setLogs(initialLogs);
      applyVisualPrefs(appData.settings.theme, appData.settings.ui_style);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const refreshStatus = useCallback(async () => {
    try {
      const rt = await api.getRuntimeStatus();
      setStatus(rt);
    } catch {
      // ignore transient errors
    }
  }, []);

  useEffect(() => {
    refreshAll();
    const unlistenLog = listen<LogEntry>('app-log', (event) => {
      setLogs((prev) => {
        const next = [...prev, event.payload];
        return next.length > 500 ? next.slice(next.length - 500) : next;
      });
    });
    const unlistenStatus = listen('status-changed', () => {
      refreshStatus();
    });
    const timer = window.setInterval(refreshStatus, 4000);
    return () => {
      window.clearInterval(timer);
      unlistenLog.then((f) => f());
      unlistenStatus.then((f) => f());
    };
  }, [refreshAll, refreshStatus]);

  const toggleTheme = async () => {
    if (!data) return;
    const nextTheme = data.settings.theme === 'dark' ? 'light' : 'dark';
    const nextSettings = { ...data.settings, theme: nextTheme as 'dark' | 'light' };
    applyVisualPrefs(nextTheme, data.settings.ui_style);
    const updated = await api.saveSettings(nextSettings);
    setData(updated);
  };

  const mainNav: { id: Tab; label: string; icon: typeof Activity; activeDot?: boolean }[] = [
    { id: 'overview', label: 'Обзор', icon: Activity },
    { id: 'vpn', label: 'VPN', icon: Globe, activeDot: status?.vpn_running },
    { id: 'routing', label: 'Маршрутизация', icon: GitBranch },
    {
      id: 'zapret',
      label: 'Zapret',
      icon: Zap,
      activeDot: status?.zapret_running || status?.zapret_service_running,
    },
    {
      id: 'telegram',
      label: 'Telegram',
      icon: Send,
      activeDot: status?.tg_running,
    },
  ];

  const systemNav: { id: Tab; label: string; icon: typeof Activity }[] = [
    { id: 'logs', label: 'Логи', icon: Terminal },
    { id: 'settings', label: 'Настройки', icon: Settings },
  ];

  const anyActive = Boolean(
    status?.vpn_running ||
      status?.zapret_running ||
      status?.zapret_service_running ||
      status?.tg_running,
  );

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">
            <Shield size={16} strokeWidth={2.1} />
          </div>
          <div>
            <div className="brand-title">NetShield</div>
            <div className="brand-sub">VPN · Zapret · TG</div>
          </div>
        </div>

        <nav className="nav">
          <div className="nav-group">
            <div className="nav-group-label">Обход и сеть</div>
            {mainNav.map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  className={`nav-item ${tab === item.id ? 'active' : ''}`}
                  onClick={() => {
                    setError(null);
                    setTab(item.id);
                  }}
                >
                  <Icon size={15} strokeWidth={1.85} />
                  <span>{item.label}</span>
                  {item.activeDot && <span className="nav-dot" />}
                </button>
              );
            })}
          </div>

          <div className="nav-group">
            <div className="nav-group-label">Система</div>
            {systemNav.map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  className={`nav-item ${tab === item.id ? 'active' : ''}`}
                  onClick={() => {
                    setError(null);
                    setTab(item.id);
                  }}
                >
                  <Icon size={15} strokeWidth={1.85} />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </div>
        </nav>

        <div className="sidebar-footer">
          <button
            className="theme-switch"
            style={{ color: anyActive ? 'var(--text)' : 'var(--text-muted)' }}
            title="Отключить VPN, системный прокси, Zapret и Telegram-прокси"
            onClick={async () => {
              try {
                await api.cleanInternet();
                await refreshStatus();
              } catch (e) {
                setError(String(e));
              }
            }}
          >
            <span>Чистый интернет</span>
            <Wifi size={14} />
          </button>
          <button className="theme-switch" onClick={toggleTheme}>
            <span>{data?.settings.theme === 'light' ? 'Светлая тема' : 'Тёмная тема'}</span>
            {data?.settings.theme === 'light' ? <Sun size={14} /> : <Moon size={14} />}
          </button>
        </div>
      </aside>

      <main className="main-area">
        {error && (
          <div className="banner error">
            <span>{error}</span>
            <span className="spacer" />
            <button className="btn btn-sm" onClick={() => setError(null)}>
              Закрыть
            </button>
          </div>
        )}

        {!data || !status ? (
          <div className="muted">Загрузка NetShield…</div>
        ) : (
          <>
            {tab === 'overview' && (
              <OverviewView
                data={data}
                status={status}
                strategies={strategies}
                onDataChange={setData}
                onStatusRefresh={refreshStatus}
                onError={setError}
                onNavigate={setTab}
              />
            )}
            {tab === 'vpn' && (
              <VpnView
                data={data}
                status={status}
                onDataChange={setData}
                onStatusRefresh={refreshStatus}
                onError={setError}
              />
            )}
            {tab === 'routing' && (
              <RoutingView data={data} onDataChange={setData} onError={setError} />
            )}
            {tab === 'zapret' && (
              <ZapretView
                data={data}
                status={status}
                strategies={strategies}
                onDataChange={setData}
                onStatusRefresh={refreshStatus}
                onError={setError}
              />
            )}
            {tab === 'telegram' && (
              <TelegramView
                status={status}
                onStatusRefresh={refreshStatus}
                onError={setError}
              />
            )}
            {tab === 'logs' && (
              <LogsView
                logs={logs}
                onClear={async () => {
                  await api.clearLogs();
                  setLogs([]);
                }}
              />
            )}
            {tab === 'settings' && (
              <SettingsView
                data={data}
                status={status}
                onDataChange={setData}
                onError={setError}
              />
            )}
          </>
        )}
      </main>

      <footer className="status-bar">
        <span className="status-bar-item">
          <span className={`status-dot ${status?.vpn_running ? 'on' : ''}`} />
          <span>
            VPN: {status?.vpn_running ? (status.vpn_mode === 'tun' ? 'TUN' : 'Прокси') : 'Выкл'}
          </span>
        </span>
        <span className="status-bar-item">
          <span
            className={`status-dot ${
              status?.zapret_running || status?.zapret_service_running ? 'on' : ''
            }`}
          />
          <span>
            Zapret:{' '}
            {status?.zapret_service_running
              ? `В фоне (${status.zapret_version})`
              : status?.zapret_running
              ? `Активен (${status.zapret_version})`
              : 'Выкл'}
          </span>
        </span>
        <span className="status-bar-item">
          <span className={`status-dot ${status?.tg_running ? 'on' : ''}`} />
          <span className="mono">
            TG:{' '}
            {status?.tg_running
              ? status.tg_autostart
                ? `В фоне (:${status.tg_port})`
                : `:${status.tg_port}`
              : 'Выкл'}
          </span>
        </span>
        {status && (
          <span className="status-bar-item mono dim">
            SOCKS :{status.socks_port} · HTTP :{status.http_port}
          </span>
        )}
        <span className="status-spacer" />
        <span className="status-bar-item">
          <span className={`status-dot ${status?.is_admin ? 'on' : 'warn'}`} />
          <span>{status?.is_admin ? 'Администратор' : 'Без прав админа'}</span>
        </span>
      </footer>
    </div>
  );
}
