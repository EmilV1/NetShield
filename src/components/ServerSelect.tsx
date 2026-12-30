import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown, Search, X } from 'lucide-react';
import type { ServerNode } from '../types';
import { CountryFlag, cleanServerName, detectCountryCode } from '../utils/countryFlag';

interface ServerSelectProps {
  servers: ServerNode[];
  selectedId: string | null;
  vpnRunning: boolean;
  disabled?: boolean;
  onSelect: (id: string) => void;
}

function getPingColor(ping: number | null): string {
  if (ping == null) return '';
  if (ping < 200) return 'green';
  if (ping < 500) return 'amber';
  return 'red';
}

function getProtocolLabel(node: ServerNode): string {
  if (node.protocol === 'xray_json') {
    return String(node.params?.display_protocol || 'xray').toUpperCase();
  }
  return node.protocol.toUpperCase();
}

export default function ServerSelect({
  servers,
  selectedId,
  vpnRunning,
  disabled,
  onSelect,
}: ServerSelectProps) {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [coords, setCoords] = useState<{
    top?: number;
    bottom?: number;
    left: number;
    width: number;
    flip: boolean;
  } | null>(null);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);

  const selected = useMemo(
    () => servers.find((s) => s.id === selectedId) || servers[0] || null,
    [servers, selectedId],
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return servers;
    return servers.filter((s) => {
      const code = detectCountryCode(s.name)?.toLowerCase() || '';
      return (
        s.name.toLowerCase().includes(q) ||
        s.address.toLowerCase().includes(q) ||
        s.protocol.toLowerCase().includes(q) ||
        code.includes(q)
      );
    });
  }, [servers, search]);

  const updatePosition = () => {
    const btn = triggerRef.current;
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    const menuWidth = Math.max(rect.width, 320);
    const left = Math.min(
      Math.max(8, rect.left),
      Math.max(8, window.innerWidth - menuWidth - 8),
    );
    const spaceBelow = window.innerHeight - rect.bottom - 10;
    const flip = spaceBelow < 240 && rect.top > spaceBelow;
    if (flip) {
      setCoords({
        bottom: window.innerHeight - rect.top + 6,
        left,
        width: menuWidth,
        flip: true,
      });
    } else {
      setCoords({
        top: rect.bottom + 6,
        left,
        width: menuWidth,
        flip: false,
      });
    }
  };

  useEffect(() => {
    if (!open) return;
    updatePosition();
    const focusTimer = window.setTimeout(() => {
      searchRef.current?.focus();
    }, 20);

    const onMouseDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (triggerRef.current?.contains(target) || menuRef.current?.contains(target)) {
        return;
      }
      setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpen(false);
      }
    };
    const onResize = () => setOpen(false);

    document.addEventListener('mousedown', onMouseDown);
    document.addEventListener('keydown', onKeyDown);
    window.addEventListener('resize', onResize);
    return () => {
      window.clearTimeout(focusTimer);
      document.removeEventListener('mousedown', onMouseDown);
      document.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('resize', onResize);
    };
  }, [open]);

  const handleToggle = () => {
    if (disabled || servers.length === 0) return;
    if (!open) {
      setSearch('');
      updatePosition();
    }
    setOpen((v) => !v);
  };

  const handlePick = (id: string) => {
    setOpen(false);
    onSelect(id);
  };

  const selectedCode = selected ? detectCountryCode(selected.name) : null;
  const selectedPingColor = selected ? getPingColor(selected.ping_ms) : '';

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className={`server-select-trigger ${open ? 'open' : ''}`}
        disabled={disabled || servers.length === 0}
        onClick={handleToggle}
        aria-haspopup="listbox"
        aria-expanded={open}
      >
        {selected ? (
          <>
            <span className={`status-dot ${vpnRunning ? 'on' : ''}`} />
            <CountryFlag code={selectedCode} />
            <span className="server-select-name">{cleanServerName(selected.name)}</span>
            <span className="server-option-proto mono">{getProtocolLabel(selected)}</span>
            {selected.ping_ms != null && (
              <span className={`server-option-ping mono ${selectedPingColor}`}>
                {selected.ping_ms} мс
              </span>
            )}
          </>
        ) : (
          <span className="dim" style={{ flex: 1, textAlign: 'left' }}>
            Нет серверов — добавьте в разделе VPN
          </span>
        )}
        <ChevronDown
          size={14}
          className={`server-select-chevron ${open ? 'open' : ''}`}
        />
      </button>

      {open &&
        coords &&
        createPortal(
          <div
            ref={menuRef}
            className={`server-select-menu ${coords.flip ? 'flip' : ''}`}
            style={{
              top: coords.top,
              bottom: coords.bottom,
              left: coords.left,
              width: coords.width,
            }}
            role="listbox"
          >
            {servers.length > 6 && (
              <div className="server-select-search">
                <Search size={13} className="dim" />
                <input
                  ref={searchRef}
                  type="text"
                  placeholder="Поиск страны или сервера…"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                />
                {search && (
                  <button
                    type="button"
                    className="server-select-clear"
                    onClick={() => setSearch('')}
                    aria-label="Очистить поиск"
                  >
                    <X size={12} />
                  </button>
                )}
              </div>
            )}

            <div className="server-select-list">
              {filtered.length === 0 ? (
                <div className="dim" style={{ padding: '16px 12px', textAlign: 'center', fontSize: 12 }}>
                  Ничего не найдено
                </div>
              ) : (
                filtered.map((s) => {
                  const isSel = s.id === (selected?.id ?? null);
                  const code = detectCountryCode(s.name);
                  const pColor = getPingColor(s.ping_ms);
                  return (
                    <button
                      key={s.id}
                      type="button"
                      role="option"
                      aria-selected={isSel}
                      className={`server-option ${isSel ? 'selected' : ''}`}
                      onClick={() => handlePick(s.id)}
                    >
                      <CountryFlag code={code} />
                      <span className="server-option-name">{cleanServerName(s.name)}</span>
                      <span className="server-option-proto mono">{getProtocolLabel(s)}</span>
                      <span className={`server-option-ping mono ${pColor}`}>
                        {s.ping_ms != null ? `${s.ping_ms} мс` : '—'}
                      </span>
                      <span className="server-option-check">
                        {isSel && <Check size={13} />}
                      </span>
                    </button>
                  );
                })
              )}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
