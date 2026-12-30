import { useEffect, useMemo, useRef, useState } from 'react';
import { Copy, Trash2 } from 'lucide-react';
import type { LogEntry } from '../types';

interface Props {
  logs: LogEntry[];
  onClear: () => Promise<void>;
}

export default function LogsView({ logs, onClear }: Props) {
  const [filter, setFilter] = useState<'all' | 'vpn' | 'zapret' | 'tg' | 'system'>('all');
  const [copied, setCopied] = useState(false);
  const bottomRef = useRef<HTMLDivElement | null>(null);

  const filtered = useMemo(() => {
    if (filter === 'all') return logs;
    return logs.filter((l) => l.source === filter);
  }, [logs, filter]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: 'auto' });
  }, [filtered.length]);

  const handleCopy = async () => {
    const text = filtered
      .map((l) => `[${l.timestamp}] [${l.source.toUpperCase()}] ${l.message}`)
      .join('\n');
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="stack" style={{ height: '100%' }}>
      <div className="page-header">
        <div>
          <h1 className="page-title">Логи</h1>
          <p className="page-subtitle">
            События Xray, sing-box (TUN), winws.exe и системные сообщения
          </p>
        </div>
        <div className="row">
          <div className="segmented">
            {(['all', 'vpn', 'zapret', 'tg', 'system'] as const).map((f) => (
              <button
                key={f}
                className={filter === f ? 'active' : ''}
                onClick={() => setFilter(f)}
              >
                {f === 'all' ? 'Все' : f === 'system' ? 'Система' : f.toUpperCase()}
              </button>
            ))}
          </div>
          <button className="btn" onClick={handleCopy} disabled={filtered.length === 0}>
            <Copy size={13} />
            <span>{copied ? 'Скопировано' : 'Копировать'}</span>
          </button>
          <button className="btn btn-danger" onClick={onClear} disabled={logs.length === 0}>
            <Trash2 size={13} />
            <span>Очистить</span>
          </button>
        </div>
      </div>

      <div className="log-viewer">
        {filtered.length === 0 ? (
          <div className="dim">Записей пока нет.</div>
        ) : (
          filtered.map((l, idx) => (
            <div key={idx} className="log-line">
              <span className="log-ts">{l.timestamp}</span>
              <span className={`log-src ${l.source}`}>{l.source}</span>
              <span className={`log-msg ${l.level}`}>{l.message}</span>
            </div>
          ))
        )}
        <div ref={bottomRef} />
      </div>
    </div>
  );
}
