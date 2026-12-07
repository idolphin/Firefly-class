import { useEffect, useState } from 'react';
import { LayoutGrid, Monitor, Palette, Save, Sliders } from 'lucide-react';
import { api } from '../../api';
import type { DisplayConfig, MonitorDescriptor } from '../../types';

interface Props {
  initialConfig: DisplayConfig;
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const MODULE_SWITCHES: { key: keyof DisplayConfig; label: string; desc: string }[] = [
  { key: 'show_announcements', label: '置顶与班级通知', desc: '展示生效中的置顶与常规通知' },
  { key: 'show_timetable', label: '今日课程表', desc: '按单双周与临时调课自动计算' },
  { key: 'show_current_next', label: '当前课程与下节提醒', desc: '含课前准备事项提示' },
  { key: 'show_assignments', label: '今日作业要求', desc: '仅展示作业内容，不公示未交学生名单' },
  { key: 'show_countdowns', label: '班级倒数日', desc: '展示常驻主推倒数日卡片' },
  { key: 'show_rewards', label: '近期表扬与小组红花', desc: '正向激励展示，不公示个人排名' },
  { key: 'show_motto', label: '班级寄语', desc: '显示于今日看板标题栏下方' },
];

export function DisplaySettingsManager({ initialConfig, onRefresh, onToast }: Props) {
  const [cfg, setCfg] = useState<DisplayConfig>(initialConfig);
  const [monitors, setMonitors] = useState<MonitorDescriptor[]>([]);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setCfg(initialConfig);
  }, [initialConfig]);

  useEffect(() => {
    api.listMonitors().then(setMonitors).catch(() => {});
  }, []);

  async function save(nextCfg: DisplayConfig) {
    setSaving(true);
    try {
      const res = await api.updateDisplayConfig(nextCfg);
      setCfg(res.config);
      onToast(`大屏配置已实时同步至学生大屏（${res.monitor_note}）`);
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存大屏配置失败');
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-stone-900">学生大屏外观、布局与显示器配置</h1>
          <p className="text-sm text-stone-500">
            优先保证教室后排远距离可读性；所有开关与主题保存后通过 WebSocket 秒级推送到学生大屏。
          </p>
        </div>
        <button
          disabled={saving}
          onClick={() => save(cfg)}
          className="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-4 py-2.5 text-sm font-bold text-white disabled:opacity-50"
        >
          <Save className="h-4 w-4" />
          {saving ? '同步中...' : '保存并立即应用到大屏'}
        </button>
      </div>

      {/* Theme & Layout Row */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="firefly-card rounded-3xl p-5">
          <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
            <Palette className="h-4 w-4 text-amber-600" />
            大屏配色主题
          </h2>
          <div className="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            {[
              {
                id: 'firefly_warm',
                name: '萤火暖纸',
                desc: '温暖米白底 + 琥珀暖金（默认）',
                swatch: 'bg-[#fbf8f1] border-amber-400 text-stone-900',
              },
              {
                id: 'classroom_high_contrast',
                name: '教室高对比亮色',
                desc: '纯白强反光可读增强',
                swatch: 'bg-white border-stone-900 text-black',
              },
              {
                id: 'evening_dark',
                name: '护眼深色模式',
                desc: '拉窗帘/阴天柔和低眩光',
                swatch: 'bg-[#171c1f] border-amber-500 text-amber-100',
              },
            ].map((t) => (
              <button
                key={t.id}
                onClick={() => setCfg({ ...cfg, theme: t.id })}
                className={`rounded-2xl border-2 p-3 text-left transition ${t.swatch} ${
                  cfg.theme === t.id ? 'ring-2 ring-amber-500 ring-offset-2' : 'opacity-80 hover:opacity-100'
                }`}
              >
                <div className="text-sm font-extrabold">{t.name}</div>
                <div className="mt-1 text-[11px] opacity-75">{t.desc}</div>
              </button>
            ))}
          </div>
        </div>

        <div className="firefly-card rounded-3xl p-5">
          <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
            <LayoutGrid className="h-4 w-4 text-teal-600" />
            屏幕布局模式（适配 1366×768 与 1920×1080）
          </h2>
          <div className="mt-3 grid grid-cols-2 gap-3">
            <button
              onClick={() => setCfg({ ...cfg, layout: 'standard' })}
              className={`rounded-2xl border-2 p-3.5 text-left ${
                cfg.layout === 'standard'
                  ? 'border-amber-500 bg-amber-50'
                  : 'border-stone-200 bg-white'
              }`}
            >
              <div className="text-sm font-bold text-stone-900">标准舒展布局</div>
              <div className="mt-1 text-xs text-stone-500">适合 1920×1080 高清大屏，留白更从容</div>
            </button>
            <button
              onClick={() => setCfg({ ...cfg, layout: 'compact' })}
              className={`rounded-2xl border-2 p-3.5 text-left ${
                cfg.layout === 'compact'
                  ? 'border-amber-500 bg-amber-50'
                  : 'border-stone-200 bg-white'
              }`}
            >
              <div className="text-sm font-bold text-stone-900">1366×768 一屏紧凑布局</div>
              <div className="mt-1 text-xs text-stone-500">无需滚动一屏完整展示课表、作业、通知与倒数日</div>
            </button>
          </div>
        </div>
      </div>

      {/* Font Scale & Target Monitor */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="firefly-card rounded-3xl p-5">
          <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
            <Sliders className="h-4 w-4 text-amber-600" />
            远距离字号缩放：{Math.round(cfg.font_scale * 100)}%
          </h2>
          <input
            type="range"
            min={0.85}
            max={1.35}
            step={0.05}
            value={cfg.font_scale}
            onChange={(e) => setCfg({ ...cfg, font_scale: Number(e.target.value) })}
            className="mt-3 w-full accent-amber-600"
          />
          <div className="mt-2 flex gap-2">
            {[0.9, 1.0, 1.15, 1.3].map((v) => (
              <button
                key={v}
                onClick={() => setCfg({ ...cfg, font_scale: v })}
                className={`rounded-lg px-3 py-1 text-xs font-bold ${
                  Math.abs(cfg.font_scale - v) < 0.02
                    ? 'bg-amber-600 text-white'
                    : 'bg-stone-100 text-stone-700'
                }`}
              >
                {Math.round(v * 100)}%
              </button>
            ))}
          </div>
        </div>

        <div className="firefly-card rounded-3xl p-5">
          <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
            <Monitor className="h-4 w-4 text-indigo-600" />
            目标显示器选择（扩展屏投影支持）
          </h2>
          <p className="mt-1 text-xs text-stone-500">
            在 Tauri 桌面客户端中，可将学生大屏窗口指定显示到教室扩展多媒体大屏。
          </p>
          <select
            value={cfg.target_display}
            onChange={(e) => setCfg({ ...cfg, target_display: e.target.value })}
            className="mt-3 w-full rounded-xl border border-stone-300 bg-white px-3.5 py-2.5 text-sm font-semibold"
          >
            {monitors.length === 0 ? (
              <option value="primary">主显示器（默认）</option>
            ) : (
              monitors.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.width}×{m.height}){m.is_primary ? ' [主屏]' : ''}
                </option>
              ))
            )}
          </select>
        </div>
      </div>

      {/* 7 Module Visibility Toggles */}
      <div className="firefly-card rounded-3xl p-5">
        <h2 className="text-sm font-bold text-stone-900">今日看板模块显示开关</h2>
        <div className="mt-3 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {MODULE_SWITCHES.map((m) => {
            const checked = Boolean(cfg[m.key]);
            return (
              <label
                key={m.key}
                className={`flex cursor-pointer items-start justify-between gap-3 rounded-2xl border p-3.5 transition ${
                  checked ? 'border-amber-300 bg-amber-50/40' : 'border-stone-200 bg-stone-50/60'
                }`}
              >
                <div>
                  <div className="text-sm font-bold text-stone-900">{m.label}</div>
                  <div className="mt-0.5 text-xs text-stone-500">{m.desc}</div>
                </div>
                <input
                  type="checkbox"
                  checked={checked}
                  onChange={(e) => setCfg({ ...cfg, [m.key]: e.target.checked })}
                  className="mt-1 h-4 w-4 accent-amber-600"
                />
              </label>
            );
          })}
        </div>
      </div>
    </div>
  );
}
