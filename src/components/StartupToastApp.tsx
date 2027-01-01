import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  AlertTriangle,
  CheckCircle2,
  ExternalLink,
  Sparkles,
  Square,
  X,
  XCircle,
} from 'lucide-react';
import { api } from '../api';
import type { StartupToastState } from '../types';

const INITIAL_STATE: StartupToastState = {
  stage: 'idle',
  title: 'NetShield — Zapret',
  message: 'Проверка доступности…',
  failed_services: [],
  current_strategy: null,
  selected_strategy: null,
  progress_current: 0,
  progress_total: 0,
  progress_strategy: '',
  latency_ms: null,
};

export default function StartupToastApp() {
  const [toast, setToast] = useState<StartupToastState>(INITIAL_STATE);

  useEffect(() => {
    api
      .getAppData()
      .then((d) => {
        document.documentElement.setAttribute('data-theme', d.settings.theme || 'dark');
        document.documentElement.setAttribute('data-style', d.settings.ui_style || 'obsidian');
        document.documentElement.setAttribute(
          'data-animations',
          d.settings.animations_enabled === false ? 'off' : 'on',
        );
      })
      .catch(() => {
        document.documentElement.setAttribute('data-theme', 'dark');
        document.documentElement.setAttribute('data-style', 'obsidian');
        document.documentElement.setAttribute('data-animations', 'on');
      });

    api
      .getStartupToastState()
      .then((st) => {
        if (st && st.stage !== 'idle') setToast(st);
      })
      .catch(() => {});

    const unlisten = listen<StartupToastState>('zapret-startup-toast', (ev) => {
      setToast(ev.payload);
    });

    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (toast.stage !== 'done') return;
    const timer = window.setTimeout(() => {
      api.closeStartupToast().catch(() => {});
    }, 4500);
    return () => window.clearTimeout(timer);
  }, [toast.stage, toast.selected_strategy]);

  const pct =
    toast.progress_total > 0
      ? Math.round((toast.progress_current / toast.progress_total) * 100)
      : 0;

  return (
    <div className={`startup-toast stage-${toast.stage}`}>
      <div className="startup-toast-header">
        <div className="row" style={{ gap: 8, minWidth: 0 }}>
          {toast.stage === 'prompt' && (
            <AlertTriangle size={16} style={{ color: 'var(--amber)', flexShrink: 0 }} />
          )}
          {toast.stage === 'benchmarking' && (
            <Sparkles size={16} style={{ color: 'var(--brand-accent)', flexShrink: 0 }} />
          )}
          {toast.stage === 'done' && (
            <CheckCircle2 size={16} style={{ color: 'var(--green)', flexShrink: 0 }} />
          )}
          {toast.stage === 'error' && (
            <XCircle size={16} style={{ color: 'var(--red)', flexShrink: 0 }} />
          )}
          <span className="startup-toast-title">{toast.title}</span>
        </div>
        <button
          type="button"
          className="startup-toast-close"
          onClick={() => api.closeStartupToast()}
          aria-label="Закрыть"
        >
          <X size={14} />
        </button>
      </div>

      <div className="startup-toast-body">
        <div className="startup-toast-msg">{toast.message}</div>

        {toast.stage === 'prompt' && (
          <div className="row-wrap" style={{ gap: 6 }}>
            {toast.failed_services.map((svc) => (
              <span key={svc} className="badge red">
                {svc} недоступен
              </span>
            ))}
            {toast.current_strategy && (
              <span className="badge mono">{toast.current_strategy}</span>
            )}
          </div>
        )}

        {toast.stage === 'benchmarking' && (
          <div className="stack" style={{ gap: 6 }}>
            <div className="update-progress-track">
              <div
                className={`update-progress-fill ${
                  toast.progress_total > 0 ? '' : 'indeterminate'
                }`}
                style={
                  toast.progress_total > 0
                    ? { width: `${Math.max(4, pct)}%` }
                    : undefined
                }
              />
            </div>
            <div className="row" style={{ justifyContent: 'space-between', fontSize: 11.5 }}>
              <span className="dim mono" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {toast.progress_strategy || 'Подготовка…'}
              </span>
              {toast.progress_total > 0 && (
                <span className="mono dim">
                  {toast.progress_current}/{toast.progress_total}
                </span>
              )}
            </div>
          </div>
        )}

        {toast.stage === 'done' && (
          <div className="row-wrap" style={{ gap: 6 }}>
            {toast.selected_strategy && (
              <span className="badge green mono">{toast.selected_strategy}</span>
            )}
            {toast.latency_ms != null && (
              <span className="badge mono">{toast.latency_ms} мс</span>
            )}
          </div>
        )}
      </div>

      <div className="startup-toast-actions">
        {toast.stage === 'prompt' && (
          <>
            <button
              type="button"
              className="btn btn-sm btn-primary"
              style={{ flex: 1 }}
              onClick={() => api.startZapretFastAutopick()}
            >
              <Sparkles size={13} />
              <span>Автоподбор лучшего</span>
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => api.openMainWindowTab('zapret')}
            >
              <ExternalLink size={12} />
              <span>Открыть</span>
            </button>
          </>
        )}

        {toast.stage === 'benchmarking' && (
          <>
            <button
              type="button"
              className="btn btn-sm btn-danger"
              onClick={() => api.cancelZapretBenchmark()}
            >
              <Square size={11} />
              <span>Остановить</span>
            </button>
            <span className="spacer" />
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => api.openMainWindowTab('zapret')}
            >
              <ExternalLink size={12} />
              <span>Открыть</span>
            </button>
          </>
        )}

        {(toast.stage === 'done' || toast.stage === 'error') && (
          <>
            <span className="spacer" />
            <button
              type="button"
              className="btn btn-sm btn-primary"
              onClick={() => api.openMainWindowTab('zapret')}
            >
              <ExternalLink size={12} />
              <span>Открыть NetShield</span>
            </button>
          </>
        )}
      </div>
    </div>
  );
}
