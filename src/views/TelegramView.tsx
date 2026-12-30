import { useEffect, useState } from 'react';
import {
  Copy,
  Download,
  ExternalLink,
  Power,
  RefreshCw,
  Save,
  Send,
} from 'lucide-react';
import { api } from '../api';
import type { RuntimeStatus, TgProxyConfig, TgProxyUpdateInfo } from '../types';

interface Props {
  status: RuntimeStatus;
  onStatusRefresh: () => Promise<void>;
  onError: (msg: string | null) => void;
}

export default function TelegramView({ status, onStatusRefresh, onError }: Props) {
  const [cfg, setCfg] = useState<TgProxyConfig | null>(null);
  const [dcText, setDcText] = useState('');
  const [busy, setBusy] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [saved, setSaved] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<TgProxyUpdateInfo | null>(null);
  const [updateMsg, setUpdateMsg] = useState<string | null>(null);

  useEffect(() => {
    api
      .getTgConfig()
      .then((c) => {
        setCfg(c);
        setDcText((c.dc_ip || []).join('\n'));
      })
      .catch((e) => onError(String(e)));
  }, [onError]);

  const handleToggle = async () => {
    setBusy('toggle');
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
      setBusy(null);
    }
  };

  const handleSave = async () => {
    if (!cfg) return;
    setBusy('save');
    onError(null);
    try {
      const dc_ip = dcText
        .split('\n')
        .map((l) => l.trim())
        .filter((l) => l.length > 0);
      const updated = await api.saveTgConfig({ ...cfg, dc_ip }, true);
      setCfg(updated);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const handleCopyLink = async () => {
    await navigator.clipboard.writeText(status.tg_link);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const handleCheckUpdate = async () => {
    setBusy('upd-check');
    setUpdateMsg(null);
    onError(null);
    try {
      const info = await api.checkTgUpdate();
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

  const handleUpdate = async () => {
    setBusy('upd-run');
    setUpdateMsg(null);
    onError(null);
    try {
      const ver = await api.updateTgFromGithub();
      setUpdateInfo(null);
      setUpdateMsg(`TG WS Proxy успешно обновлён до v${ver}`);
      await onStatusRefresh();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">Telegram прокси v{status.tg_version}</h1>
          <p className="page-subtitle">
            Работает в фоне и запускается вместе с Windows — даже при закрытом приложении и после перезагрузки ПК, пока не выключишь здесь или через «Чистый интернет»
          </p>
        </div>
        <button
          className={`btn ${status.tg_running ? 'btn-danger' : 'btn-primary'}`}
          disabled={busy === 'toggle'}
          onClick={handleToggle}
        >
          <Power size={13} />
          <span>{status.tg_running ? 'Остановить' : 'Запустить (в фоне)'}</span>
        </button>
      </div>

      {/* Quick Connect & Stats */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">
              <Send size={14} />
              <span>Быстрое подключение в Telegram Desktop</span>
            </h2>
            <p className="card-desc">
              Нажми кнопку — Telegram сам откроет окно добавления локального прокси
            </p>
          </div>
          <div className="row">
            <button
              className="btn"
              onClick={handleCopyLink}
            >
              <Copy size={13} />
              <span>{copied ? 'Скопировано' : 'Копировать ссылку'}</span>
            </button>
            <button
              className="btn btn-primary"
              onClick={() => api.openTgInTelegram().catch((e) => onError(String(e)))}
            >
              <ExternalLink size={13} />
              <span>Подключить в Telegram</span>
            </button>
          </div>
        </div>

        <div className="code-block" style={{ padding: '8px 10px' }}>
          {status.tg_link}
        </div>

        <div className="grid-3">
          <div
            style={{
              background: 'var(--bg-input)',
              border: '1px solid var(--border)',
              borderRadius: 6,
              padding: '10px 12px',
            }}
          >
            <div className="dim" style={{ fontSize: 11.5 }}>
              Статус
            </div>
            <div className="mono" style={{ fontSize: 15, fontWeight: 600, marginTop: 2 }}>
              {status.tg_running
                ? status.tg_autostart
                  ? `В фоне (:${status.tg_port})`
                  : `Активен (:${status.tg_port})`
                : 'Остановлен'}
            </div>
          </div>
          <div
            style={{
              background: 'var(--bg-input)',
              border: '1px solid var(--border)',
              borderRadius: 6,
              padding: '10px 12px',
            }}
          >
            <div className="dim" style={{ fontSize: 11.5 }}>
              Активных сессий
            </div>
            <div className="mono" style={{ fontSize: 15, fontWeight: 600, marginTop: 2 }}>
              {status.tg_stats.active_sessions} / {status.tg_stats.total_sessions}
            </div>
          </div>
          <div
            style={{
              background: 'var(--bg-input)',
              border: '1px solid var(--border)',
              borderRadius: 6,
              padding: '10px 12px',
            }}
          >
            <div className="dim" style={{ fontSize: 11.5 }}>
              Трафик (↓ / ↑)
            </div>
            <div className="mono" style={{ fontSize: 15, fontWeight: 600, marginTop: 2 }}>
              {status.tg_stats.download || '0B'} / {status.tg_stats.upload || '0B'}
            </div>
          </div>
        </div>
      </section>

      {/* Settings */}
      {cfg && (
        <section className="card stack">
          <div className="row" style={{ justifyContent: 'space-between' }}>
            <div>
              <h2 className="card-title">Настройки прокси</h2>
              <p className="card-desc">
                Общий конфиг с TgWsProxy (<span className="mono">%APPDATA%\TgWsProxy\config.json</span>)
              </p>
            </div>
            <button
              className="btn btn-primary"
              disabled={busy === 'save'}
              onClick={handleSave}
            >
              <Save size={13} />
              <span>{saved ? 'Сохранено' : 'Сохранить и применить'}</span>
            </button>
          </div>

          <div>
            <div className="switch-row">
              <div>
                <div style={{ fontWeight: 500 }}>Автообход через Cloudflare</div>
                <div className="dim" style={{ fontSize: 12 }}>
                  Использует пул Cloudflare-доменов, если прямой WebSocket к Telegram заблокирован
                </div>
              </div>
              <button
                className={`toggle ${cfg.cfproxy ? 'on' : ''}`}
                onClick={() => setCfg({ ...cfg, cfproxy: !cfg.cfproxy })}
              />
            </div>

            <div className="switch-row">
              <div>
                <div style={{ fontWeight: 500 }}>Приоритет Cloudflare</div>
                <div className="dim" style={{ fontSize: 12 }}>
                  Сразу пробовать Cloudflare вместо ожидания таймаута прямого подключения
                </div>
              </div>
              <button
                className={`toggle ${cfg.cfproxy_priority ? 'on' : ''}`}
                onClick={() => setCfg({ ...cfg, cfproxy_priority: !cfg.cfproxy_priority })}
              />
            </div>

            <div className="switch-row">
              <div>
                <div style={{ fontWeight: 500 }}>Ускорение фото и видео (HTTP/2)</div>
                <div className="dim" style={{ fontSize: 12 }}>
                  Включает быструю загрузку медиафайлов через HTTP/2
                </div>
              </div>
              <button
                className={`toggle ${cfg.h2 ? 'on' : ''}`}
                onClick={() => setCfg({ ...cfg, h2: !cfg.h2 })}
              />
            </div>
          </div>

          <div className="grid-2">
            <div>
              <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                Локальный адрес
              </div>
              <input
                className="input mono"
                value={cfg.host}
                onChange={(e) => setCfg({ ...cfg, host: e.target.value })}
              />
            </div>
            <div>
              <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                Порт
              </div>
              <input
                className="input mono"
                type="number"
                value={cfg.port}
                onChange={(e) => setCfg({ ...cfg, port: Number(e.target.value) || 1443 })}
              />
            </div>
            <div>
              <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                Размер пула соединений
              </div>
              <input
                className="input mono"
                type="number"
                value={cfg.pool_size}
                onChange={(e) => setCfg({ ...cfg, pool_size: Number(e.target.value) || 4 })}
              />
            </div>
            <div>
              <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
                Размер буфера (КБ)
              </div>
              <input
                className="input mono"
                type="number"
                value={cfg.buf_kb}
                onChange={(e) => setCfg({ ...cfg, buf_kb: Number(e.target.value) || 256 })}
              />
            </div>
          </div>

          <div>
            <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
              Секретный ключ MTProto
            </div>
            <div className="row">
              <input
                className="input mono"
                value={cfg.secret}
                onChange={(e) => setCfg({ ...cfg, secret: e.target.value })}
              />
              <button
                className="btn"
                onClick={async () => {
                  const s = await api.generateTgSecret();
                  setCfg({ ...cfg, secret: s });
                }}
              >
                <RefreshCw size={13} />
                <span>Новый</span>
              </button>
            </div>
          </div>

          <div>
            <div className="switch-row" style={{ paddingTop: 4 }}>
              <div>
                <div style={{ fontWeight: 500 }}>Свой Cloudflare-домен</div>
                <div className="dim" style={{ fontSize: 12 }}>
                  Необязательно — если используешь свой домен для обхода
                </div>
              </div>
              <button
                className={`toggle ${cfg.cfproxy_user_domain_enabled ? 'on' : ''}`}
                onClick={() =>
                  setCfg({
                    ...cfg,
                    cfproxy_user_domain_enabled: !cfg.cfproxy_user_domain_enabled,
                  })
                }
              />
            </div>
            {cfg.cfproxy_user_domain_enabled && (
              <input
                className="input mono"
                style={{ marginTop: 6 }}
                placeholder="example.com"
                value={cfg.cfproxy_user_domain}
                onChange={(e) => setCfg({ ...cfg, cfproxy_user_domain: e.target.value })}
              />
            )}
          </div>

          <div>
            <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
              IP дата-центров Telegram (по одному на строку, формат <span className="mono">DC:IP</span>)
            </div>
            <textarea
              className="textarea"
              style={{ minHeight: 82 }}
              value={dcText}
              onChange={(e) => setDcText(e.target.value)}
              spellCheck={false}
            />
          </div>
        </section>
      )}

      {/* Updates */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">Обновление TG WS Proxy</h2>
            <p className="card-desc">
              Текущая версия: <span className="mono">v{status.tg_version}</span> · проверка релизов Flowseal/tg-ws-proxy на GitHub
            </p>
          </div>
          <div className="row">
            <button
              className="btn"
              disabled={busy !== null}
              onClick={handleCheckUpdate}
            >
              <RefreshCw size={13} />
              <span>{busy === 'upd-check' ? 'Проверка…' : 'Проверить обновления'}</span>
            </button>
            {updateInfo?.has_update && updateInfo.download_url && (
              <button
                className="btn btn-primary"
                disabled={busy !== null}
                onClick={handleUpdate}
              >
                <Download size={13} />
                <span>
                  {busy === 'upd-run'
                    ? 'Обновление…'
                    : `Обновить до v${updateInfo.latest_version}`}
                </span>
              </button>
            )}
          </div>
        </div>
        {updateMsg && (
          <div className={`banner ${updateInfo?.has_update ? 'warn' : 'ok'}`}>
            <span>{updateMsg}</span>
          </div>
        )}
      </section>
    </div>
  );
}
