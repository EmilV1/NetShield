import { useEffect, useState } from 'react';
import { Download, Keyboard, RefreshCw, RotateCcw, X } from 'lucide-react';
import { api } from '../api';
import type {
  AppData,
  AppSettings,
  AppUpdateInfo,
  AppUpdateProgress,
  HotkeyConfig,
  RuntimeStatus,
  UiStyle,
  ZapretStartupMode,
} from '../types';

interface Props {
  data: AppData;
  status: RuntimeStatus;
  appUpdate: AppUpdateInfo | null;
  updatingApp: boolean;
  updateProgress: AppUpdateProgress | null;
  onInstallAppUpdate: () => Promise<void>;
  onAppUpdateChange: (info: AppUpdateInfo | null) => void;
  onDataChange: (d: AppData) => void;
  onError: (msg: string | null) => void;
}

const DEFAULT_HOTKEYS: HotkeyConfig = {
  enabled: true,
  toggle_vpn: 'Ctrl+Alt+V',
  toggle_zapret: 'Ctrl+Alt+Z',
  toggle_tg: 'Ctrl+Alt+T',
  clean_internet: 'Ctrl+Alt+C',
  toggle_window: '',
};

type HotkeyField =
  | 'toggle_vpn'
  | 'toggle_zapret'
  | 'toggle_tg'
  | 'clean_internet'
  | 'toggle_window';

const HOTKEY_ROWS: { field: HotkeyField; label: string; desc: string }[] = [
  { field: 'toggle_vpn', label: 'Переключить VPN', desc: 'Включить или выключить VPN' },
  { field: 'toggle_zapret', label: 'Переключить Zapret', desc: 'Включить или остановить службу Zapret' },
  { field: 'toggle_tg', label: 'Переключить Telegram', desc: 'Включить или остановить Telegram WS-прокси' },
  { field: 'clean_internet', label: 'Чистый интернет', desc: 'Выключить сразу все обходы' },
  { field: 'toggle_window', label: 'Показать / скрыть окно', desc: 'Развернуть или спрятать NetShield в трей' },
];

function keyEventToShortcut(e: KeyboardEvent): string | null {
  const ignore = new Set(['Control', 'Alt', 'Shift', 'Meta', 'OS']);
  if (ignore.has(e.key)) return null;

  const mods: string[] = [];
  if (e.ctrlKey) mods.push('Ctrl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  if (e.metaKey) mods.push('Super');

  let key = '';
  const code = e.code;
  if (code.startsWith('Key') && code.length === 4) {
    key = code.slice(3).toUpperCase();
  } else if (code.startsWith('Digit') && code.length === 6) {
    key = code.slice(5);
  } else if (/^F([1-9]|1[0-2])$/.test(code)) {
    key = code;
  } else if (code.startsWith('Numpad')) {
    key = code;
  } else if (
    ['Pause', 'ScrollLock', 'Insert', 'Home', 'End', 'PageUp', 'PageDown', 'Space', 'Delete'].includes(
      code,
    )
  ) {
    key = code;
  } else if (e.key.length === 1 && /[a-zA-Z0-9]/.test(e.key)) {
    key = e.key.toUpperCase();
  } else {
    key = e.key;
  }

  return [...mods, key].join('+');
}

const STYLE_OPTIONS: {
  id: UiStyle;
  name: string;
  desc: string;
  dark: { bg: string; card: string; accent: string };
  light: { bg: string; card: string; accent: string };
}[] = [
  {
    id: 'obsidian',
    name: 'Obsidian',
    desc: 'Графит и кобальт',
    dark: { bg: '#090B0F', card: '#121620', accent: '#3B82F6' },
    light: { bg: '#F3F5F9', card: '#FFFFFF', accent: '#2563EB' },
  },
  {
    id: 'emerald',
    name: 'Nordic Emerald',
    desc: 'Хвойный и изумруд',
    dark: { bg: '#080E0C', card: '#111B17', accent: '#10B981' },
    light: { bg: '#F2F7F5', card: '#FFFFFF', accent: '#059669' },
  },
  {
    id: 'amber',
    name: 'Amber Studio',
    desc: 'Антрацит и янтарь',
    dark: { bg: '#0E0C0A', card: '#1A1612', accent: '#F59E0B' },
    light: { bg: '#F8F5F0', card: '#FFFFFF', accent: '#D97706' },
  },
  {
    id: 'mono',
    name: 'Linear Mono',
    desc: 'Строгий монохром',
    dark: { bg: '#0D0F12', card: '#15181F', accent: '#ECEEF2' },
    light: { bg: '#F6F7F9', card: '#FFFFFF', accent: '#14171D' },
  },
];

export default function SettingsView({
  data,
  status,
  appUpdate,
  updatingApp,
  updateProgress,
  onInstallAppUpdate,
  onAppUpdateChange,
  onDataChange,
  onError,
}: Props) {
  const [socksPort, setSocksPort] = useState(String(data.settings.socks_port));
  const [httpPort, setHttpPort] = useState(String(data.settings.http_port));
  const [saved, setSaved] = useState(false);
  const [checkingUpd, setCheckingUpd] = useState(false);
  const [updMsg, setUpdMsg] = useState<string | null>(null);
  const [recordingField, setRecordingField] = useState<HotkeyField | null>(null);

  const hotkeys: HotkeyConfig = data.settings.hotkeys || DEFAULT_HOTKEYS;

  const updateSettings = async (patch: Partial<AppSettings>) => {
    const next: AppSettings = { ...data.settings, ...patch };
    if (patch.theme) {
      document.documentElement.setAttribute('data-theme', patch.theme);
    }
    if (patch.ui_style) {
      document.documentElement.setAttribute('data-style', patch.ui_style);
    }
    if (patch.animations_enabled !== undefined) {
      document.documentElement.setAttribute(
        'data-animations',
        patch.animations_enabled ? 'on' : 'off',
      );
    }
    try {
      const updated = await api.saveSettings(next);
      onDataChange(updated);
    } catch (e) {
      onError(String(e));
    }
  };

  useEffect(() => {
    if (!recordingField) return;
    api.setHotkeysPaused(true).catch(() => {});

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setRecordingField(null);
        api.setHotkeysPaused(false).catch(() => {});
        return;
      }
      const combo = keyEventToShortcut(e);
      if (!combo) return;
      const nextHotkeys: HotkeyConfig = { ...hotkeys, [recordingField]: combo };
      setRecordingField(null);
      updateSettings({ hotkeys: nextHotkeys });
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
    };
  }, [recordingField]); // eslint-disable-line react-hooks/exhaustive-deps

  const handleSavePorts = async () => {
    const s = parseInt(socksPort, 10);
    const h = parseInt(httpPort, 10);
    if (isNaN(s) || s < 1024 || s > 65535 || isNaN(h) || h < 1024 || h > 65535 || s === h) {
      onError('Укажите корректные разные порты в диапазоне 1024–65535');
      return;
    }
    await updateSettings({ socks_port: s, http_port: h });
    setSaved(true);
    setTimeout(() => setSaved(false), 1500);
  };

  const currentStyle: UiStyle = data.settings.ui_style || 'obsidian';

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">Настройки</h1>
          <p className="page-subtitle">Оформление, горячие клавиши, поведение обходов и параметры Windows</p>
        </div>
      </div>

      {/* Appearance & Style Picker */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">Оформление и стиль</h2>
            <p className="card-desc">
              Выберите тему и цветовую палитру интерфейса
            </p>
          </div>
          <div className="segmented">
            <button
              className={data.settings.theme === 'dark' ? 'active' : ''}
              onClick={() => updateSettings({ theme: 'dark' })}
            >
              Тёмная
            </button>
            <button
              className={data.settings.theme === 'light' ? 'active' : ''}
              onClick={() => updateSettings({ theme: 'light' })}
            >
              Светлая
            </button>
          </div>
        </div>

        <div className="style-grid">
          {STYLE_OPTIONS.map((opt) => {
            const palette = data.settings.theme === 'light' ? opt.light : opt.dark;
            const active = currentStyle === opt.id;
            return (
              <button
                key={opt.id}
                className={`style-card ${active ? 'active' : ''}`}
                onClick={() => updateSettings({ ui_style: opt.id })}
              >
                <div className="style-preview" style={{ background: palette.bg }}>
                  <div className="style-preview-card" style={{ background: palette.card }}>
                    <div className="style-preview-bar" style={{ background: palette.accent }} />
                    <div
                      className="style-preview-bar"
                      style={{
                        width: '40%',
                        background:
                          data.settings.theme === 'light'
                            ? 'rgba(0,0,0,0.16)'
                            : 'rgba(255,255,255,0.18)',
                      }}
                    />
                  </div>
                </div>
                <div>
                  <div className="style-name">{opt.name}</div>
                  <div className="style-sub">{opt.desc}</div>
                </div>
              </button>
            );
          })}
        </div>

        <div
          className="switch-row"
          style={{ borderTop: '1px solid var(--border)', paddingTop: 12, paddingBottom: 0 }}
        >
          <div>
            <div style={{ fontWeight: 500 }}>Анимации и подсветка курсора</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Плавные переходы вкладок, отклик кнопок и мягкая подсветка границ при приближении мышки
            </div>
          </div>
          <button
            className={`toggle ${data.settings.animations_enabled !== false ? 'on' : ''}`}
            onClick={() =>
              updateSettings({
                animations_enabled: data.settings.animations_enabled === false,
              })
            }
          />
        </div>
      </section>

      {/* Global Hotkeys */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div>
            <h2 className="card-title">
              <Keyboard size={15} />
              <span>Горячие клавиши</span>
            </h2>
            <p className="card-desc">
              Работают глобально в системе — даже когда окно свёрнуто в трей или открыта игра. Можно назначать одиночные клавиши (например <span className="mono">F9</span>) или комбинации (<span className="mono">Ctrl+Alt+V</span>).
            </p>
          </div>
          <div className="row">
            <button
              className="btn btn-sm"
              onClick={() => {
                setRecordingField(null);
                updateSettings({ hotkeys: { ...DEFAULT_HOTKEYS, enabled: hotkeys.enabled } });
              }}
            >
              <RotateCcw size={12} />
              <span>По умолчанию</span>
            </button>
            <button
              className={`toggle ${hotkeys.enabled ? 'on' : ''}`}
              onClick={() => updateSettings({ hotkeys: { ...hotkeys, enabled: !hotkeys.enabled } })}
            />
          </div>
        </div>

        <div style={{ opacity: hotkeys.enabled ? 1 : 0.5 }}>
          {HOTKEY_ROWS.map((row) => {
            const val = hotkeys[row.field];
            const isRec = recordingField === row.field;
            return (
              <div key={row.field} className="switch-row">
                <div>
                  <div style={{ fontWeight: 500 }}>{row.label}</div>
                  <div className="dim" style={{ fontSize: 12 }}>
                    {row.desc}
                  </div>
                </div>
                <div className="row">
                  <button
                    className={`btn btn-sm mono ${isRec ? 'btn-primary' : ''}`}
                    style={{ minWidth: 150 }}
                    disabled={!hotkeys.enabled}
                    onClick={() => {
                      if (isRec) {
                        setRecordingField(null);
                        api.setHotkeysPaused(false).catch(() => {});
                      } else {
                        setRecordingField(row.field);
                      }
                    }}
                  >
                    {isRec
                      ? 'Нажмите клавишу… (Esc)'
                      : val || 'Не назначена'}
                  </button>
                  {val && !isRec && (
                    <button
                      className="btn btn-sm"
                      title="Очистить клавишу"
                      disabled={!hotkeys.enabled}
                      onClick={() => updateSettings({ hotkeys: { ...hotkeys, [row.field]: '' } })}
                    >
                      <X size={12} />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Behavior */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div style={{ flex: 1, minWidth: 220 }}>
            <div style={{ fontWeight: 600 }}>Запуск Zapret при включении ПК</div>
            <div className="dim" style={{ fontSize: 12, marginTop: 2 }}>
              {(data.settings.zapret_startup_mode || 'off') === 'off'
                ? 'Выкл — работает только выбранный вручную батник.'
                : data.settings.zapret_startup_mode === 'notify'
                ? 'При входе в Windows проверит текущий батник. Если YouTube или Discord не работают — всплывёт уведомление с кнопками «Автоподбор лучшего» и «Открыть».'
                : 'При входе в Windows проверит текущий батник и, если нужно, сразу запустит быстрый автоподбор — включит первый рабочий вариант и покажет уведомление с прогрессом.'}
            </div>
          </div>
          <div className="row" style={{ flexWrap: 'wrap' }}>
            <div className="segmented">
              {(
                [
                  { id: 'off', label: 'Выкл' },
                  { id: 'notify', label: 'Уведомлять' },
                  { id: 'auto', label: 'Автоматически' },
                ] as { id: ZapretStartupMode; label: string }[]
              ).map((m) => (
                <button
                  key={m.id}
                  className={(data.settings.zapret_startup_mode || 'off') === m.id ? 'active' : ''}
                  onClick={() => updateSettings({ zapret_startup_mode: m.id })}
                >
                  {m.label}
                </button>
              ))}
            </div>
            <button
              className="btn btn-sm"
              disabled={(data.settings.zapret_startup_mode || 'off') === 'off'}
              onClick={() => api.triggerZapretStartupCheck().catch((e) => onError(String(e)))}
            >
              Проверить сейчас
            </button>
          </div>
        </div>
      </section>

      <section className="card">
        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Перехватывать ссылки happ://</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Ссылки добавления подписки для Happ из браузера и Telegram будут сразу открываться и добавляться в NetShield
            </div>
          </div>
          <button
            className={`toggle ${data.settings.intercept_happ_links ? 'on' : ''}`}
            onClick={() =>
              updateSettings({ intercept_happ_links: !data.settings.intercept_happ_links })
            }
          />
        </div>

        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Только один обход одновременно</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Запрещает одновременную работу VPN и Zapret — включение одного автоматически выключит другой
            </div>
          </div>
          <button
            className={`toggle ${data.settings.exclusive_mode ? 'on' : ''}`}
            onClick={() => updateSettings({ exclusive_mode: !data.settings.exclusive_mode })}
          />
        </div>

        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Умная защита VPN + Zapret</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Автоматически добавлять IP активного VPN-сервера в{' '}
              <span className="mono">ipset-exclude-user.txt</span>
            </div>
          </div>
          <button
            className={`toggle ${data.settings.smart_coexistence ? 'on' : ''}`}
            onClick={() =>
              updateSettings({ smart_coexistence: !data.settings.smart_coexistence })
            }
          />
        </div>

        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Сворачивать в трей при закрытии</div>
            <div className="dim" style={{ fontSize: 12 }}>
              VPN и Zapret продолжат работать в фоне
            </div>
          </div>
          <button
            className={`toggle ${data.settings.close_to_tray ? 'on' : ''}`}
            onClick={() => updateSettings({ close_to_tray: !data.settings.close_to_tray })}
          />
        </div>

        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Оставлять Telegram-прокси в фоне при выходе</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Telegram продолжит работать через прокси даже после закрытия NetShield
            </div>
          </div>
          <button
            className={`toggle ${data.settings.keep_tg_on_exit ? 'on' : ''}`}
            onClick={() => updateSettings({ keep_tg_on_exit: !data.settings.keep_tg_on_exit })}
          />
        </div>

        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Автозапуск NetShield с Windows</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Добавляет запись в автозагрузку текущего пользователя
            </div>
          </div>
          <button
            className={`toggle ${data.settings.autostart ? 'on' : ''}`}
            onClick={() => updateSettings({ autostart: !data.settings.autostart })}
          />
        </div>
      </section>

      <section className="card stack">
        <div>
          <h2 className="card-title">Локальные порты Xray</h2>
          <p className="card-desc">Применяются при следующем подключении VPN</p>
        </div>
        <div className="row">
          <div style={{ width: 140 }}>
            <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
              SOCKS5 порт
            </div>
            <input
              className="input mono"
              value={socksPort}
              onChange={(e) => setSocksPort(e.target.value)}
            />
          </div>
          <div style={{ width: 140 }}>
            <div className="dim" style={{ fontSize: 11.5, marginBottom: 4 }}>
              HTTP порт
            </div>
            <input
              className="input mono"
              value={httpPort}
              onChange={(e) => setHttpPort(e.target.value)}
            />
          </div>
          <div style={{ alignSelf: 'flex-end' }}>
            <button className="btn btn-primary" onClick={handleSavePorts}>
              {saved ? 'Сохранено' : 'Сохранить'}
            </button>
          </div>
        </div>
      </section>

      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
          <div className="kv-grid" style={{ flex: 1 }}>
            <span className="dim">Версия</span>
            <span className="mono">NetShield 1.6.0</span>
            <span className="dim">Права процесса</span>
            <span>
              {status.is_admin ? 'Администратор (WinDivert/TUN доступны)' : 'Обычный пользователь'}
            </span>
            <span className="dim">Ядра</span>
            <span className="mono">
              Xray 26.7.28 · sing-box 1.12.12 · zapret {status.zapret_version} · tg-ws-proxy {status.tg_version}
            </span>
          </div>
          <div className="row">
            <button
              className="btn"
              disabled={checkingUpd}
              onClick={async () => {
                setCheckingUpd(true);
                setUpdMsg(null);
                onError(null);
                try {
                  const info = await api.checkAppUpdate();
                  onAppUpdateChange(info);
                  setUpdMsg(
                    info.has_update
                      ? `Доступна новая версия v${info.latest_version}`
                      : `Установлена актуальная версия v${info.current_version}`,
                  );
                } catch (e) {
                  onError(String(e));
                } finally {
                  setCheckingUpd(false);
                }
              }}
            >
              <RefreshCw size={13} />
              <span>{checkingUpd ? 'Проверка…' : 'Проверить обновления'}</span>
            </button>
            {appUpdate?.has_update && (
              <button
                className="btn btn-primary"
                disabled={updatingApp}
                onClick={onInstallAppUpdate}
              >
                <Download size={13} />
                <span>
                  {updatingApp && updateProgress
                    ? updateProgress.stage === 'downloading'
                      ? updateProgress.total_bytes > 0
                        ? `Скачивание ${updateProgress.percent}%`
                        : 'Скачивание…'
                      : updateProgress.stage === 'extracting'
                      ? 'Распаковка…'
                      : updateProgress.stage === 'installing'
                      ? 'Перезапуск…'
                      : 'Подготовка…'
                    : `Обновить до v${appUpdate.latest_version}`}
                </span>
              </button>
            )}
          </div>
        </div>
        {updMsg && (
          <div className={`banner ${appUpdate?.has_update ? 'warn' : 'ok'}`}>
            <span>{updMsg}</span>
          </div>
        )}
      </section>
    </div>
  );
}
