import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Shield, Square, X } from 'lucide-react';

interface TitleBarProps {
  tabLabel: string;
  closeToTray?: boolean;
  isMaximized: boolean;
}

export default function TitleBar({ tabLabel, closeToTray, isMaximized }: TitleBarProps) {
  const win = getCurrentWindow();

  return (
    <header className="titlebar">
      <div className="titlebar-drag" data-tauri-drag-region>
        <div className="titlebar-brand">
          <div className="titlebar-icon">
            <Shield size={13} strokeWidth={2.2} />
          </div>
          <span className="titlebar-name">NetShield</span>
          <span className="titlebar-sep">·</span>
          <span className="titlebar-section">{tabLabel}</span>
        </div>
      </div>
      <div className="titlebar-controls">
        <button
          type="button"
          className="titlebar-btn"
          title="Свернуть"
          aria-label="Свернуть"
          onClick={() => win.minimize()}
        >
          <Minus size={14} strokeWidth={1.8} />
        </button>
        <button
          type="button"
          className="titlebar-btn"
          title={isMaximized ? 'Восстановить' : 'Развернуть'}
          aria-label={isMaximized ? 'Восстановить' : 'Развернуть'}
          onClick={() => win.toggleMaximize()}
        >
          {isMaximized ? (
            <svg
              width="12"
              height="12"
              viewBox="0 0 12 12"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.2"
              strokeLinecap="square"
              aria-hidden="true"
            >
              <rect x="2" y="4" width="6.5" height="6.5" />
              <path d="M4 4V2h6.5v6.5H8.5" />
            </svg>
          ) : (
            <Square size={11} strokeWidth={1.9} />
          )}
        </button>
        <button
          type="button"
          className="titlebar-btn titlebar-close"
          title={closeToTray ? 'Свернуть в трей' : 'Закрыть'}
          aria-label="Закрыть"
          onClick={() => win.close()}
        >
          <X size={14} strokeWidth={1.9} />
        </button>
      </div>
    </header>
  );
}
