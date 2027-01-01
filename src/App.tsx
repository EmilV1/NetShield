import { useCallback, useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  Activity,
  Download,
  GitBranch,
  Globe,
  Moon,
  Send,
  Settings,
  Square,
  Sun,
  Terminal,
  Wifi,
  Zap,
} from 'lucide-react';
import { api } from './api';
import TitleBar from './components/TitleBar';
import { attachProximityEffect } from './utils/proximity';
import type {
  AppData,
  AppUpdateInfo,
  AppUpdateProgress,
  BenchmarkProgress,
  LogEntry,
  RuntimeStatus,
  StrategyBenchmarkItem,
} from './types';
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
  const [notice, setNotice] = useState<string | null>(null);

  // Lifted Zapret auto-benchmark state (persists across tab switches)
  const [benchRunning, setBenchRunning] = useState(false);
  const [benchProgress, setBenchProgress] = useState<{
    current: number;
    total: number;
    strategy: string;
  } | null>(null);
  const [benchItems, setBenchItems] = useState<StrategyBenchmarkItem[]>([]);

  // App self-update banner state
  const [appUpdate, setAppUpdate] = useState<AppUpdateInfo | null>(null);
  const [updatingApp, setUpdatingApp] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<AppUpdateProgress | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);

  // Window maximized state
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
    const unlistenResize = win.onResized(() => {
      win.isMaximized().then(setIsMaximized).catch(() => {});
    });
    return () => {
      unlistenResize.then((f) => f());
    };
  }, []);

  const applyVisualPrefs = (theme?: string, uiStyle?: string, animationsEnabled?: boolean) => {
    document.documentElement.setAttribute('data-theme', theme || 'dark');
    document.documentElement.setAttribute('data-style', uiStyle || 'obsidian');
    document.documentElement.setAttribute(
      'data-animations',
      animationsEnabled === false ? 'off' : 'on',
    );
  };

  const refreshStatus = useCallback(async () => {
    try {
      const rt = await api.getRuntimeStatus();
      setStatus(rt);
    } catch {
      // ignore transient errors
    }
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [appData, rtStatus, strats, initialLogs, benchSnap] = await Promise.all([
        api.getAppData(),
        api.getRuntimeStatus(),
        api.listZapretStrategies(),
        api.getLogs(),
        api.getZapretBenchmarkState(),
      ]);
      setData(appData);
      setStatus(rtStatus);
      setStrategies(strats);
      setLogs(initialLogs);
      setBenchRunning(benchSnap.running);
      setBenchItems(benchSnap.items);
      if (benchSnap.running && benchSnap.progress && !benchSnap.progress.done) {
        setBenchProgress({
          current: benchSnap.progress.current,
          total: benchSnap.progress.total,
          strategy: benchSnap.progress.current_strategy,
        });
      }
      applyVisualPrefs(
        appData.settings.theme,
        appData.settings.ui_style,
        appData.settings.animations_enabled,
      );
    } catch (e) {
      setError(String(e));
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
    const unlistenBench = listen<BenchmarkProgress>('zapret-benchmark-progress', (ev) => {
      const p = ev.payload;
      if (p.done) {
        setBenchRunning(false);
        setBenchProgress(null);
        refreshStatus();
        return;
      }
      setBenchRunning(true);
      setBenchProgress({
        current: p.current,
        total: p.total,
        strategy: p.current_strategy,
      });
      if (p.item) {
        const item = p.item;
        setBenchItems((prev) => {
          const next = prev.filter((x) => x.strategy !== item.strategy);
          next.push(item);
          return next;
        });
      }
    });
    const unlistenDeepLink = listen<{ ok: boolean; message: string; data?: AppData }>(
      'deep-link-imported',
      (ev) => {
        const payload = ev.payload;
        if (payload.ok && payload.data) {
          setData(payload.data);
          setNotice(payload.message);
          setError(null);
          setTab('vpn');
        } else {
          setError(payload.message);
        }
      },
    );

    const unlistenPing = listen<{ id: string; ping_ms: number | null }>(
      'server-ping-update',
      (ev) => {
        const { id, ping_ms } = ev.payload;
        setData((prev) =>
          prev
            ? {
                ...prev,
                servers: prev.servers.map((s) => (s.id === id ? { ...s, ping_ms } : s)),
              }
            : prev,
        );
      },
    );

    const unlistenUpdateProg = listen<AppUpdateProgress>('app-update-progress', (ev) => {
      const p = ev.payload;
      setUpdateProgress(p);
      if (p.stage === 'error') {
        setUpdatingApp(false);
      } else {
        setUpdatingApp(true);
      }
    });

    const unlistenNavTab = listen<string>('navigate-tab', (ev) => {
      const target = ev.payload as Tab;
      if (target) setTab(target);
    });

    // Check for app updates immediately on launch
    api
      .checkAppUpdate()
      .then((info) => {
        if (info.has_update) {
          setAppUpdate(info);
          setUpdateBannerDismissed(false);
        }
      })
      .catch(() => {
        // silently ignore offline/rate-limit
      });

    const timer = window.setInterval(refreshStatus, 4000);
    return () => {
      window.clearInterval(timer);
      unlistenLog.then((f) => f());
      unlistenStatus.then((f) => f());
      unlistenBench.then((f) => f());
      unlistenDeepLink.then((f) => f());
      unlistenPing.then((f) => f());
      unlistenUpdateProg.then((f) => f());
      unlistenNavTab.then((f) => f());
    };
  }, [refreshAll, refreshStatus]);

  useEffect(() => {
    const enabled = data?.settings.animations_enabled !== false;
    document.documentElement.setAttribute('data-animations', enabled ? 'on' : 'off');
    if (enabled) {
      return attachProximityEffect();
    }
  }, [data?.settings.animations_enabled]);

  const toggleTheme = async () => {
    if (!data) return;
    const nextTheme = data.settings.theme === 'dark' ? 'light' : 'dark';
    const nextSettings = { ...data.settings, theme: nextTheme as 'dark' | 'light' };
    applyVisualPrefs(nextTheme, data.settings.ui_style, data.settings.animations_enabled);
    const updated = await api.saveSettings(nextSettings);
    setData(updated);
  };

  const handleInstallAppUpdate = async () => {
    setUpdateBannerDismissed(false);
    setUpdatingApp(true);
    setUpdateProgress({
      stage: 'checking',
      downloaded_bytes: 0,
      total_bytes: 0,
      percent: 0,
      message: 'Подготовка обновления…',
    });
    setError(null);
    try {
      await api.installAppUpdate();
    } catch (e) {
      setError(String(e));
      setUpdatingApp(false);
      setUpdateProgress(null);
    }
  };

  const getUpdateButtonLabel = (fallback: string) => {
    if (!updatingApp || !updateProgress) return fallback;
    if (updateProgress.stage === 'downloading') {
      return updateProgress.total_bytes > 0
        ? `Скачивание ${updateProgress.percent}%`
        : 'Скачивание…';
    }
    if (updateProgress.stage === 'extracting') return 'Распаковка…';
    if (updateProgress.stage === 'installing') return 'Перезапуск…';
    return 'Подготовка…';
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

  const activeTabLabel =
    [...mainNav, ...systemNav].find((item) => item.id === tab)?.label ?? 'Обзор';

  return (
    <div className={`app-shell ${isMaximized ? 'maximized' : ''}`}>
      <TitleBar
        tabLabel={activeTabLabel}
        closeToTray={data?.settings.close_to_tray}
        isMaximized={isMaximized}
      />
      <aside className="sidebar">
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
          {appUpdate?.has_update && (
            <button
              className="theme-switch"
              disabled={updatingApp}
              style={{
                borderColor: 'var(--brand-accent)',
                background: 'var(--brand-accent-soft)',
                color: 'var(--text)',
              }}
              onClick={handleInstallAppUpdate}
            >
              <span>
                {getUpdateButtonLabel(`Обновить v${appUpdate.latest_version}`)}
              </span>
              <Download size={14} />
            </button>
          )}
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
        {((updatingApp && updateProgress) ||
          (appUpdate?.has_update && !updateBannerDismissed)) && (
          <div className="update-progress-banner">
            {updatingApp && updateProgress ? (
              <>
                <div className="row" style={{ justifyContent: 'space-between', gap: 10 }}>
                  <div className="row" style={{ gap: 8 }}>
                    <Download size={15} style={{ color: 'var(--brand-accent)' }} />
                    <span style={{ fontWeight: 600 }}>
                      Обновление NetShield
                      {appUpdate?.latest_version ? ` v${appUpdate.latest_version}` : ''}
                    </span>
                    <span className="dim" style={{ fontSize: 12 }}>
                      {updateProgress.message}
                    </span>
                  </div>
                  <span className="badge mono" style={{ color: 'var(--brand-accent)' }}>
                    {updateProgress.stage === 'downloading' && updateProgress.total_bytes > 0
                      ? `${updateProgress.percent}%`
                      : updateProgress.stage === 'extracting'
                      ? 'Распаковка'
                      : updateProgress.stage === 'installing'
                      ? 'Установка'
                      : 'Подготовка'}
                  </span>
                </div>
                <div className="update-progress-track">
                  <div
                    className={`update-progress-fill ${
                      updateProgress.stage === 'downloading' && updateProgress.total_bytes > 0
                        ? ''
                        : 'indeterminate'
                    }`}
                    style={
                      updateProgress.stage === 'downloading' && updateProgress.total_bytes > 0
                        ? { width: `${Math.max(2, updateProgress.percent)}%` }
                        : undefined
                    }
                  />
                </div>
              </>
            ) : appUpdate?.has_update ? (
              <div className="row" style={{ justifyContent: 'space-between', gap: 10, flexWrap: 'wrap' }}>
                <div className="row" style={{ gap: 8, flexWrap: 'wrap' }}>
                  <Download size={15} style={{ color: 'var(--brand-accent)' }} />
                  <span style={{ fontWeight: 600 }}>
                    Доступно обновление NetShield v{appUpdate.latest_version}
                  </span>
                  <span className="badge mono">
                    v{appUpdate.current_version} → v{appUpdate.latest_version}
                  </span>
                </div>
                <div className="row" style={{ gap: 8 }}>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={handleInstallAppUpdate}
                  >
                    <Download size={12} />
                    <span>Обновить сейчас</span>
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() => setUpdateBannerDismissed(true)}
                  >
                    Позже
                  </button>
                </div>
              </div>
            ) : null}
          </div>
        )}
        {notice && (
          <div className="banner ok">
            <span>{notice}</span>
            <span className="spacer" />
            <button className="btn btn-sm" onClick={() => setNotice(null)}>
              Закрыть
            </button>
          </div>
        )}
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
          <div key={tab} className="view-stage">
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
                benchRunning={benchRunning}
                benchProgress={benchProgress}
                benchItems={benchItems}
                onBenchReset={() => {
                  setBenchItems([]);
                  setBenchRunning(true);
                }}
                onBenchRunningChange={setBenchRunning}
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
                appUpdate={appUpdate}
                updatingApp={updatingApp}
                updateProgress={updateProgress}
                onInstallAppUpdate={handleInstallAppUpdate}
                onAppUpdateChange={setAppUpdate}
                onDataChange={setData}
                onError={setError}
              />
            )}
          </div>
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
        {benchRunning && benchProgress && (
          <span className="status-bar-item" style={{ color: 'var(--amber)' }}>
            <span className="mono">
              Подбор: {benchProgress.current}/{benchProgress.total}
            </span>
            <button
              className="btn btn-sm"
              style={{ padding: '1px 6px', fontSize: 10.5 }}
              onClick={() => api.cancelZapretBenchmark()}
            >
              <Square size={9} />
              <span>Стоп</span>
            </button>
          </span>
        )}
        <span className="status-spacer" />
        {appUpdate?.has_update && (
          <button
            className="btn btn-sm btn-primary"
            style={{ padding: '2px 8px', fontSize: 11, gap: 6 }}
            disabled={updatingApp}
            onClick={handleInstallAppUpdate}
          >
            <Download size={11} />
            <span>{getUpdateButtonLabel(`Доступно v${appUpdate.latest_version}`)}</span>
            {updatingApp && updateProgress && (
              <span className="status-progress-mini">
                <span
                  className={`update-progress-fill ${
                    updateProgress.stage === 'downloading' && updateProgress.total_bytes > 0
                      ? ''
                      : 'indeterminate'
                  }`}
                  style={
                    updateProgress.stage === 'downloading' && updateProgress.total_bytes > 0
                      ? { width: `${Math.max(4, updateProgress.percent)}%` }
                      : undefined
                  }
                />
              </span>
            )}
          </button>
        )}
        <span className="status-bar-item">
          <span className={`status-dot ${status?.is_admin ? 'on' : 'warn'}`} />
          <span>{status?.is_admin ? 'Администратор' : 'Без прав админа'}</span>
        </span>
      </footer>
    </div>
  );
}
