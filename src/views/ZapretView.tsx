import { useEffect, useMemo, useState } from 'react';
import {
  Check,
  ChevronDown,
  ChevronUp,
  Download,
  FolderOpen,
  Play,
  Power,
  RefreshCw,
  Save,
  Server,
  Sparkles,
  Square,
  Trash2,
} from 'lucide-react';
import { open } from '@tauri-apps/plugin-dialog';
import { api } from '../api';
import type {
  AppData,
  ConnectivityTestResult,
  GameFilterMode,
  RuntimeStatus,
  StrategyBenchmarkItem,
  YoutubeWsMode,
  ZapretGameFilter,
  ZapretIpsetMode,
  ZapretUpdateInfo,
} from '../types';

interface Props {
  data: AppData;
  status: RuntimeStatus;
  strategies: string[];
  benchRunning: boolean;
  benchProgress: { current: number; total: number; strategy: string } | null;
  benchItems: StrategyBenchmarkItem[];
  onBenchReset: () => void;
  onBenchRunningChange: (v: boolean) => void;
  onDataChange: (d: AppData) => void;
  onStatusRefresh: () => Promise<void>;
  onError: (msg: string | null) => void;
}

const USER_LISTS = [
  {
    file: 'list-general-user.txt',
    label: 'Сайты для обхода',
    hint: 'Домены, которые нужно открывать через обход (по одному на строку, например youtube.com).',
  },
  {
    file: 'list-exclude-user.txt',
    label: 'Исключения (сайты)',
    hint: 'Сайты, которые Zapret не трогает — они всегда открываются напрямую.',
  },
  {
    file: 'ipset-exclude-user.txt',
    label: 'Исключения (IP)',
    hint: 'IP-адреса и подсети, которые Zapret пропускает напрямую (IP активного VPN добавляется сюда автоматически).',
  },
] as const;

const YT_WS_LABELS: Record<YoutubeWsMode, string> = {
  disabled: 'Выкл',
  'ws-disorder': 'Стандарт',
  'ws-disorder2': 'Усиленный',
  'ws-fake': 'Фейк-пакеты',
};

const BENCH_VISIBLE_LIMIT = 5;

const IPSET_LABELS: Record<ZapretIpsetMode, string> = {
  none: 'Выкл',
  loaded: 'По списку',
  any: 'Все IP',
};

export default function ZapretView({
  data,
  status,
  strategies,
  benchRunning,
  benchProgress,
  benchItems,
  onBenchReset,
  onBenchRunningChange,
  onDataChange,
  onStatusRefresh,
  onError,
}: Props) {
  const [gameFilter, setGameFilter] = useState<ZapretGameFilter>({
    mode: 'disabled',
    tcp_range: '1024-65535',
    udp_range: '1024-65535',
  });
  const [ipsetMode, setIpsetMode] = useState<ZapretIpsetMode>('none');
  const [youtubeWs, setYoutubeWs] = useState<YoutubeWsMode>('ws-disorder');
  const [activeList, setActiveList] = useState<string>(USER_LISTS[0].file);
  const [listContent, setListContent] = useState('');
  const [listSaved, setListSaved] = useState(false);
  const [testResults, setTestResults] = useState<ConnectivityTestResult[] | null>(null);
  const [updateInfo, setUpdateInfo] = useState<ZapretUpdateInfo | null>(null);
  const [updateMsg, setUpdateMsg] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [benchExpanded, setBenchExpanded] = useState(false);

  useEffect(() => {
    Promise.all([
      api.getZapretGameFilter(),
      api.getZapretIpsetMode(),
      api.getZapretYoutubeWs(),
    ])
      .then(([gf, ip, ytws]) => {
        setGameFilter(gf);
        setIpsetMode(ip);
        setYoutubeWs(ytws);
      })
      .catch((e) => onError(String(e)));
  }, [onError]);

  useEffect(() => {
    api
      .readZapretUserList(activeList)
      .then(setListContent)
      .catch((e) => onError(String(e)));
  }, [activeList, onError]);

  const sortedBench = useMemo(() => {
    return [...benchItems].sort((a, b) => {
      const aBoth = a.discord_ok && a.youtube_ok ? 1 : 0;
      const bBoth = b.discord_ok && b.youtube_ok ? 1 : 0;
      if (aBoth !== bBoth) return bBoth - aBoth;
      if (a.passed !== b.passed) return b.passed - a.passed;
      if (a.avg_latency_ms === 0 && b.avg_latency_ms > 0) return 1;
      if (b.avg_latency_ms === 0 && a.avg_latency_ms > 0) return -1;
      return a.avg_latency_ms - b.avg_latency_ms;
    });
  }, [benchItems]);

  const visibleBench = benchExpanded
    ? sortedBench
    : sortedBench.slice(0, BENCH_VISIBLE_LIMIT);
  const hiddenBenchCount = Math.max(0, sortedBench.length - BENCH_VISIBLE_LIMIT);

  const handleToggle = async () => {
    setBusy('toggle');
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
      setBusy(null);
    }
  };

  const handleSaveGameFilter = async (next: ZapretGameFilter) => {
    setGameFilter(next);
    try {
      await api.setZapretGameFilter(next);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleYoutubeWsChange = async (mode: YoutubeWsMode) => {
    setYoutubeWs(mode);
    try {
      await api.setZapretYoutubeWs(mode);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleIpsetChange = async (mode: ZapretIpsetMode) => {
    setBusy('ipset');
    onError(null);
    try {
      await api.setZapretIpsetMode(mode);
      setIpsetMode(mode);
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleSaveList = async () => {
    try {
      await api.writeZapretUserList(activeList, listContent);
      setListSaved(true);
      setTimeout(() => setListSaved(false), 1500);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleRunTest = async () => {
    setBusy('test');
    setTestResults(null);
    try {
      const res = await api.testZapretConnectivity();
      setTestResults(res);
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleStartBenchmark = async () => {
    setBenchExpanded(false);
    onBenchReset();
    setTestResults(null);
    onError(null);
    try {
      await api.startZapretBenchmark();
    } catch (e) {
      onBenchRunningChange(false);
      onError(String(e));
    }
  };

  const handleCancelBenchmark = async () => {
    try {
      await api.cancelZapretBenchmark();
    } catch (e) {
      onError(String(e));
    }
  };

  const handleApplyStrategy = async (strategy: string) => {
    setBusy('apply-' + strategy);
    onError(null);
    try {
      const updated = await api.selectZapretStrategy(strategy);
      onDataChange(updated);
      await api.startZapret(strategy);
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleCheckUpdate = async () => {
    setBusy('upd-check');
    setUpdateMsg(null);
    onError(null);
    try {
      const info = await api.checkZapretUpdate();
      setUpdateInfo(info);
      setUpdateMsg(
        info.has_update
          ? `Доступна новая версия v${info.latest_version}`
          : `Установлена актуальная версия v${info.current_version}`,
      );
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleUpdateGithub = async () => {
    setBusy('upd-gh');
    setUpdateMsg(null);
    onError(null);
    try {
      const newVer = await api.updateZapretFromGithub();
      setUpdateInfo(null);
      setUpdateMsg(`Zapret успешно обновлён до v${newVer}`);
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleUpdateFolder = async () => {
    setUpdateMsg(null);
    onError(null);
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === 'string') {
        setBusy('upd-dir');
        const newVer = await api.updateZapretFromFolder(selected);
        setUpdateInfo(null);
        setUpdateMsg(`Zapret обновлён из папки до v${newVer}`);
        await onStatusRefresh();
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const activeListMeta = USER_LISTS.find((l) => l.file === activeList) || USER_LISTS[0];

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">Zapret v{status.zapret_version}</h1>
          <p className="page-subtitle">
            Работает в фоне как служба Windows — даже при закрытом приложении и после перезагрузки
          </p>
        </div>
        <button
          className={`btn ${status.zapret_running ? 'btn-danger' : 'btn-primary'}`}
          disabled={busy === 'toggle' || benchRunning}
          onClick={handleToggle}
        >
          <Power size={13} />
          <span>{status.zapret_running ? 'Остановить' : 'Запустить (в фоне)'}</span>
        </button>
      </div>

      {/* Strategy & Status */}
      <div className="grid-2">
        <section className="card stack">
          <div>
            <h2 className="card-title">Активная стратегия (батник)</h2>
            <p className="card-desc">
              При смене стратегии служба автоматически перезапустится
            </p>
          </div>
          <select
            className="select mono"
            value={data.selected_zapret_strategy || ''}
            disabled={benchRunning}
            onChange={async (e) => {
              const st = e.target.value;
              const updated = await api.selectZapretStrategy(st);
              onDataChange(updated);
              if (status.zapret_running) {
                try {
                  await api.startZapret(st);
                  await onStatusRefresh();
                } catch (err) {
                  onError(String(err));
                }
              }
            }}
          >
            {strategies.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
          <div className="row" style={{ flexWrap: 'wrap' }}>
            <span className="dim" style={{ fontSize: 12 }}>
              Фильтр IP:
            </span>
            <div className="segmented">
              {(['none', 'loaded', 'any'] as ZapretIpsetMode[]).map((m) => (
                <button
                  key={m}
                  className={ipsetMode === m ? 'active' : ''}
                  disabled={busy === 'ipset'}
                  onClick={() => handleIpsetChange(m)}
                >
                  {IPSET_LABELS[m]}
                </button>
              ))}
            </div>
          </div>
        </section>

        <section className="card stack">
          <div className="row" style={{ justifyContent: 'space-between' }}>
            <div>
              <h2 className="card-title">
                <Server size={14} />
                <span>Фоновая работа</span>
              </h2>
              <p className="card-desc">
                {status.zapret_service_running
                  ? `Включена (${status.zapret_service_strategy || 'zapret'}) · автозапуск с Windows`
                  : status.zapret_service_installed
                  ? 'Установлена (остановлена)'
                  : 'Отключена'}
              </p>
            </div>
            <span className={`badge ${status.zapret_service_running ? 'green' : ''}`}>
              {status.zapret_service_running ? 'В фоне' : 'Выкл'}
            </span>
          </div>
          <div className="row">
            <button
              className="btn btn-primary"
              disabled={busy === 'toggle' || benchRunning || !data.selected_zapret_strategy}
              onClick={async () => {
                if (!data.selected_zapret_strategy) return;
                setBusy('toggle');
                onError(null);
                try {
                  await api.startZapret(data.selected_zapret_strategy);
                  await onStatusRefresh();
                } catch (e) {
                  onError(String(e));
                } finally {
                  setBusy(null);
                }
              }}
            >
              <span>{status.zapret_service_running ? 'Перезапустить' : 'Включить в фоне'}</span>
            </button>
            <button
              className="btn btn-danger"
              disabled={busy === 'toggle' || !status.zapret_service_installed}
              onClick={async () => {
                setBusy('toggle');
                onError(null);
                try {
                  await api.removeZapretService();
                  await onStatusRefresh();
                } catch (e) {
                  onError(String(e));
                } finally {
                  setBusy(null);
                }
              }}
            >
              <Trash2 size={13} />
              <span>Выключить</span>
            </button>
          </div>
        </section>
      </div>

      {/* Auto-benchmark & Connectivity Test */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">Автоподбор лучшего батника и проверка</h2>
            <p className="card-desc">
              Приложение само переберёт все {strategies.length} стратегии в фоне (без чёрных окон консоли) и покажет, где работают и Discord, и YouTube
            </p>
          </div>
          <div className="row">
            {benchRunning ? (
              <button className="btn btn-danger" onClick={handleCancelBenchmark}>
                <Square size={12} />
                <span>Остановить подбор</span>
              </button>
            ) : (
              <button
                className="btn btn-primary"
                disabled={busy !== null}
                onClick={handleStartBenchmark}
              >
                <Sparkles size={13} />
                <span>Автоподбор батника</span>
              </button>
            )}
            <button
              className="btn"
              disabled={busy === 'test' || benchRunning}
              onClick={handleRunTest}
            >
              <Play size={13} />
              <span>{busy === 'test' ? 'Проверка…' : 'Проверить текущий'}</span>
            </button>
          </div>
        </div>

        {benchRunning && benchProgress && (
          <div className="stack" style={{ gap: 6 }}>
            <div className="row" style={{ justifyContent: 'space-between', fontSize: 12 }}>
              <span className="muted">
                Проверяю <span className="mono">{benchProgress.strategy}</span>…
              </span>
              <span className="mono dim">
                {benchProgress.current} / {benchProgress.total}
              </span>
            </div>
            <div
              style={{
                height: 5,
                borderRadius: 3,
                background: 'var(--bg-input)',
                overflow: 'hidden',
              }}
            >
              <div
                style={{
                  width: `${Math.round((benchProgress.current / Math.max(1, benchProgress.total)) * 100)}%`,
                  height: '100%',
                  background: 'var(--green)',
                  transition: 'width 0.2s ease',
                }}
              />
            </div>
          </div>
        )}

        {sortedBench.length > 0 && (
          <div className="stack" style={{ gap: 8 }}>
            <table className="table">
              <thead>
                <tr>
                  <th>Батник (стратегия)</th>
                  <th>Discord</th>
                  <th>YouTube</th>
                  <th>Задержка</th>
                  <th style={{ width: 170 }} />
                </tr>
              </thead>
              <tbody>
                {visibleBench.map((item, idx) => {
                  const isBest = idx === 0 && item.discord_ok && item.youtube_ok;
                  const isCurrent = data.selected_zapret_strategy === item.strategy;
                  return (
                    <tr key={item.strategy}>
                      <td className="mono">
                        <div className="row" style={{ gap: 8 }}>
                          <span>{item.strategy}</span>
                          {isBest && <span className="badge green">Лучший выбор</span>}
                        </div>
                      </td>
                      <td>
                        <span className={`badge ${item.discord_ok ? 'green' : 'red'}`}>
                          {item.discord_ok ? 'Работает' : 'Недоступен'}
                        </span>
                      </td>
                      <td>
                        <span className={`badge ${item.youtube_ok ? 'green' : 'red'}`}>
                          {item.youtube_ok ? 'Работает' : 'Недоступен'}
                        </span>
                      </td>
                      <td className="mono">
                        {item.avg_latency_ms > 0 ? `${item.avg_latency_ms} мс` : '—'}
                      </td>
                      <td style={{ textAlign: 'right' }}>
                        <button
                          className={`btn btn-sm ${isBest ? 'btn-primary' : ''}`}
                          disabled={busy === 'apply-' + item.strategy}
                          onClick={() => handleApplyStrategy(item.strategy)}
                        >
                          {isCurrent && status.zapret_running && <Check size={12} />}
                          <span>
                            {isCurrent && status.zapret_running ? 'Активен' : 'Выбрать и включить'}
                          </span>
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            {hiddenBenchCount > 0 && (
              <div style={{ display: 'flex', justifyContent: 'center' }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setBenchExpanded((v) => !v)}
                >
                  {benchExpanded ? (
                    <>
                      <ChevronUp size={13} />
                      <span>Скрыть остальные (показаны все {sortedBench.length})</span>
                    </>
                  ) : (
                    <>
                      <ChevronDown size={13} />
                      <span>Показать остальные ({hiddenBenchCount})</span>
                    </>
                  )}
                </button>
              </div>
            )}
          </div>
        )}

        {testResults && (
          <table className="table">
            <thead>
              <tr>
                <th>Сервис</th>
                <th>Статус</th>
                <th>Ответ</th>
                <th>Задержка</th>
              </tr>
            </thead>
            <tbody>
              {testResults.map((r) => (
                <tr key={r.name}>
                  <td>{r.name}</td>
                  <td>
                    <span className={`badge ${r.ok ? 'green' : 'red'}`}>
                      {r.ok ? 'Работает' : 'Недоступен'}
                    </span>
                  </td>
                  <td className="mono">{r.status_code ?? '—'}</td>
                  <td className="mono">{r.latency_ms} мс</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      {/* YouTube & Games */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">Режим обхода YouTube</h2>
            <p className="card-desc">
              Если YouTube не открывается или тормозит, попробуйте переключить на «Усиленный» или «Фейк-пакеты» и перезапустить Zapret
            </p>
          </div>
          <div className="segmented">
            {(['disabled', 'ws-disorder', 'ws-disorder2', 'ws-fake'] as YoutubeWsMode[]).map((m) => (
              <button
                key={m}
                className={youtubeWs === m ? 'active' : ''}
                onClick={() => handleYoutubeWsChange(m)}
              >
                {YT_WS_LABELS[m]}
              </button>
            ))}
          </div>
        </div>

        <div style={{ borderTop: '1px solid var(--border)', paddingTop: 12 }}>
          <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
            <div>
              <h2 className="card-title">Обход для игр (Game Filter)</h2>
              <p className="card-desc">
                Включает обход блокировок на игровых портах
              </p>
            </div>
            <div className="segmented">
              {(['disabled', 'all', 'tcp', 'udp'] as GameFilterMode[]).map((m) => (
                <button
                  key={m}
                  className={gameFilter.mode === m ? 'active' : ''}
                  onClick={() => handleSaveGameFilter({ ...gameFilter, mode: m })}
                >
                  {m === 'disabled' ? 'Выкл' : m === 'all' ? 'TCP + UDP' : m.toUpperCase()}
                </button>
              ))}
            </div>
          </div>
          {gameFilter.mode !== 'disabled' && (
            <div className="grid-2" style={{ marginTop: 10 }}>
              <div>
                <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                  Диапазон TCP портов
                </div>
                <input
                  className="input mono"
                  value={gameFilter.tcp_range}
                  onChange={(e) => setGameFilter({ ...gameFilter, tcp_range: e.target.value })}
                  onBlur={() => handleSaveGameFilter(gameFilter)}
                />
              </div>
              <div>
                <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                  Диапазон UDP портов
                </div>
                <input
                  className="input mono"
                  value={gameFilter.udp_range}
                  onChange={(e) => setGameFilter({ ...gameFilter, udp_range: e.target.value })}
                  onBlur={() => handleSaveGameFilter(gameFilter)}
                />
              </div>
            </div>
          )}
        </div>
      </section>

      {/* Updates */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">Обновление Zapret</h2>
            <p className="card-desc">
              Установлена версия <span className="mono">v{status.zapret_version}</span> ·
              ваши списки сайтов и настройки сохраняются
            </p>
          </div>
          <div className="row">
            <button
              className="btn"
              disabled={busy !== null || benchRunning}
              onClick={handleCheckUpdate}
            >
              <RefreshCw size={13} />
              <span>{busy === 'upd-check' ? 'Проверка…' : 'Проверить обновления'}</span>
            </button>
            {updateInfo?.has_update && updateInfo.download_url && (
              <button
                className="btn btn-primary"
                disabled={busy !== null || benchRunning}
                onClick={handleUpdateGithub}
              >
                <Download size={13} />
                <span>
                  {busy === 'upd-gh'
                    ? 'Обновление…'
                    : `Обновить до v${updateInfo.latest_version}`}
                </span>
              </button>
            )}
            <button
              className="btn"
              disabled={busy !== null || benchRunning}
              onClick={handleUpdateFolder}
            >
              <FolderOpen size={13} />
              <span>{busy === 'upd-dir' ? 'Копирование…' : 'Из папки'}</span>
            </button>
          </div>
        </div>
        {updateMsg && (
          <div className={`banner ${updateInfo?.has_update ? 'warn' : 'ok'}`}>
            <span>{updateMsg}</span>
            {updateInfo?.has_update && !updateInfo.download_url && (
              <>
                <span className="spacer" />
                <a
                  href={updateInfo.release_url}
                  target="_blank"
                  rel="noreferrer"
                  className="btn btn-sm"
                  style={{ textDecoration: 'none' }}
                >
                  Открыть релиз GitHub
                </a>
              </>
            )}
          </div>
        )}
      </section>

      {/* User Lists Editor (human-readable) */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div className="segmented">
            {USER_LISTS.map((item) => (
              <button
                key={item.file}
                className={activeList === item.file ? 'active' : ''}
                onClick={() => setActiveList(item.file)}
              >
                {item.label}
              </button>
            ))}
          </div>
          <button className="btn btn-primary" onClick={handleSaveList}>
            <Save size={13} />
            <span>{listSaved ? 'Сохранено' : 'Сохранить'}</span>
          </button>
        </div>
        <div className="dim" style={{ fontSize: 12 }}>
          {activeListMeta.hint}
        </div>
        <textarea
          className="textarea"
          value={listContent}
          onChange={(e) => setListContent(e.target.value)}
          spellCheck={false}
        />
      </section>
    </div>
  );
}
