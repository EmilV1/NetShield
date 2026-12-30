import { useState } from 'react';
import { FolderOpen, Plus, Trash2 } from 'lucide-react';
import { open } from '@tauri-apps/plugin-dialog';
import { api } from '../api';
import type {
  AppData,
  RoutingRule,
  RuleAction,
  RuleMatchType,
  SplitTunnelMode,
} from '../types';

interface Props {
  data: AppData;
  onDataChange: (d: AppData) => void;
  onError: (msg: string | null) => void;
}

export default function RoutingView({ data, onDataChange, onError }: Props) {
  const [pattern, setPattern] = useState('');
  const [matchType, setMatchType] = useState<RuleMatchType>('domain');
  const [action, setAction] = useState<RuleAction>('direct');
  const [appInput, setAppInput] = useState('');

  const saveRouting = async (
    rules: RoutingRule[],
    bypassRu: boolean,
    bypassLan: boolean,
  ) => {
    try {
      const updated = await api.saveRouting(rules, bypassRu, bypassLan);
      onDataChange(updated);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleAddRule = async () => {
    const trimmed = pattern.trim();
    if (!trimmed) return;
    const rule: RoutingRule = {
      id: crypto.randomUUID(),
      pattern: trimmed,
      match_type: matchType,
      action,
      enabled: true,
    };
    await saveRouting(
      [...data.routing_rules, rule],
      data.settings.bypass_ru,
      data.settings.bypass_lan,
    );
    setPattern('');
  };

  const handleAddApp = async (name: string) => {
    const cleaned = name.trim();
    if (!cleaned || data.split_tunnel.apps.includes(cleaned)) return;
    const updated = await api.saveSplitTunnel({
      ...data.split_tunnel,
      apps: [...data.split_tunnel.apps, cleaned],
    });
    onDataChange(updated);
    setAppInput('');
  };

  const handleBrowseExe = async () => {
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: 'Программы', extensions: ['exe'] }],
      });
      if (typeof selected === 'string') {
        const parts = selected.split(/[/\\]/);
        const fileName = parts[parts.length - 1];
        if (fileName) await handleAddApp(fileName);
      }
    } catch (e) {
      onError(String(e));
    }
  };

  return (
    <div className="stack">
      <div className="page-header">
        <div>
          <h1 className="page-title">Маршрутизация</h1>
          <p className="page-subtitle">
            Обход РФ-сайтов, пользовательские правила Xray и раздельное туннелирование для TUN
          </p>
        </div>
      </div>

      {/* Base switches */}
      <section className="card">
        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Обход сайтов и IP России</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Направлять <span className="mono">geosite:category-ru</span> и{' '}
              <span className="mono">geoip:ru</span> напрямую без VPN
            </div>
          </div>
          <button
            className={`toggle ${data.settings.bypass_ru ? 'on' : ''}`}
            onClick={() =>
              saveRouting(
                data.routing_rules,
                !data.settings.bypass_ru,
                data.settings.bypass_lan,
              )
            }
          />
        </div>
        <div className="switch-row">
          <div>
            <div style={{ fontWeight: 500 }}>Обход локальной сети (LAN)</div>
            <div className="dim" style={{ fontSize: 12 }}>
              Направлять <span className="mono">geoip:private</span> напрямую
            </div>
          </div>
          <button
            className={`toggle ${data.settings.bypass_lan ? 'on' : ''}`}
            onClick={() =>
              saveRouting(
                data.routing_rules,
                data.settings.bypass_ru,
                !data.settings.bypass_lan,
              )
            }
          />
        </div>
      </section>

      {/* Custom rules */}
      <section className="card stack">
        <div>
          <h2 className="card-title">Пользовательские правила (Xray)</h2>
          <p className="card-desc">
            Домены (<span className="mono">domain:example.com</span>,{' '}
            <span className="mono">geosite:youtube</span>) или IP/CIDR
          </p>
        </div>

        <div className="row">
          <input
            className="input mono"
            style={{ flex: 2 }}
            placeholder="domain:example.com или 1.1.1.1/32"
            value={pattern}
            onChange={(e) => setPattern(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && handleAddRule()}
          />
          <select
            className="select"
            style={{ width: 120 }}
            value={matchType}
            onChange={(e) => setMatchType(e.target.value as RuleMatchType)}
          >
            <option value="domain">Домен</option>
            <option value="ip">IP / CIDR</option>
          </select>
          <select
            className="select"
            style={{ width: 130 }}
            value={action}
            onChange={(e) => setAction(e.target.value as RuleAction)}
          >
            <option value="proxy">Через VPN</option>
            <option value="direct">Напрямую</option>
            <option value="block">Блокировать</option>
          </select>
          <button className="btn btn-primary" onClick={handleAddRule}>
            <Plus size={13} />
            <span>Добавить</span>
          </button>
        </div>

        {data.routing_rules.length > 0 && (
          <table className="table">
            <thead>
              <tr>
                <th>Правило</th>
                <th>Тип</th>
                <th>Действие</th>
                <th style={{ width: 90 }}>Активно</th>
                <th style={{ width: 48 }} />
              </tr>
            </thead>
            <tbody>
              {data.routing_rules.map((r) => (
                <tr key={r.id}>
                  <td className="mono">{r.pattern}</td>
                  <td className="muted">{r.match_type === 'domain' ? 'Домен' : 'IP'}</td>
                  <td>
                    <span
                      className={`badge ${
                        r.action === 'proxy'
                          ? 'green'
                          : r.action === 'block'
                          ? 'red'
                          : ''
                      }`}
                    >
                      {r.action === 'proxy'
                        ? 'VPN'
                        : r.action === 'direct'
                        ? 'Напрямую'
                        : 'Блок'}
                    </span>
                  </td>
                  <td>
                    <button
                      className={`toggle ${r.enabled ? 'on' : ''}`}
                      onClick={() =>
                        saveRouting(
                          data.routing_rules.map((item) =>
                            item.id === r.id ? { ...item, enabled: !item.enabled } : item,
                          ),
                          data.settings.bypass_ru,
                          data.settings.bypass_lan,
                        )
                      }
                    />
                  </td>
                  <td>
                    <button
                      className="btn btn-sm btn-danger"
                      onClick={() =>
                        saveRouting(
                          data.routing_rules.filter((item) => item.id !== r.id),
                          data.settings.bypass_ru,
                          data.settings.bypass_lan,
                        )
                      }
                    >
                      <Trash2 size={12} />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      {/* Split Tunneling */}
      <section className="card stack">
        <div className="row" style={{ justifyContent: 'space-between' }}>
          <div>
            <h2 className="card-title">Раздельное туннелирование (TUN)</h2>
            <p className="card-desc">
              Управление трафиком отдельных программ (<span className="mono">.exe</span>) в режиме TUN
            </p>
          </div>
          <button
            className={`toggle ${data.split_tunnel.enabled ? 'on' : ''}`}
            onClick={async () => {
              const updated = await api.saveSplitTunnel({
                ...data.split_tunnel,
                enabled: !data.split_tunnel.enabled,
              });
              onDataChange(updated);
            }}
          />
        </div>

        <div className="row" style={{ justifyContent: 'space-between' }}>
          <span className="muted" style={{ fontSize: 12 }}>
            Режим списка
          </span>
          <div className="segmented">
            {(['exclude', 'include'] as SplitTunnelMode[]).map((m) => (
              <button
                key={m}
                className={data.split_tunnel.mode === m ? 'active' : ''}
                onClick={async () => {
                  const updated = await api.saveSplitTunnel({
                    ...data.split_tunnel,
                    mode: m,
                  });
                  onDataChange(updated);
                }}
              >
                {m === 'exclude' ? 'Исключить из VPN' : 'Только эти через VPN'}
              </button>
            ))}
          </div>
        </div>

        <div className="row">
          <input
            className="input mono"
            placeholder="Например: steam.exe или cs2.exe"
            value={appInput}
            onChange={(e) => setAppInput(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && handleAddApp(appInput)}
          />
          <button className="btn" onClick={handleBrowseExe}>
            <FolderOpen size={13} />
            <span>Выбрать .exe</span>
          </button>
          <button className="btn btn-primary" onClick={() => handleAddApp(appInput)}>
            <Plus size={13} />
            <span>Добавить</span>
          </button>
        </div>

        {data.split_tunnel.apps.length > 0 && (
          <div className="row-wrap">
            {data.split_tunnel.apps.map((app) => (
              <span key={app} className="badge mono" style={{ padding: '4px 8px' }}>
                <span>{app}</span>
                <button
                  style={{
                    background: 'none',
                    border: 'none',
                    padding: 0,
                    cursor: 'pointer',
                    color: 'var(--text-muted)',
                    display: 'inline-flex',
                  }}
                  onClick={async () => {
                    const updated = await api.saveSplitTunnel({
                      ...data.split_tunnel,
                      apps: data.split_tunnel.apps.filter((a) => a !== app),
                    });
                    onDataChange(updated);
                  }}
                >
                  <Trash2 size={11} />
                </button>
              </span>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
