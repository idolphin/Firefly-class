import { useEffect, useState } from 'react';
import { Archive, CalendarClock, Edit3, Plus, RotateCcw, Star, Trash2 } from 'lucide-react';
import { api } from '../../api';
import type { Countdown } from '../../types';

interface Props {
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

function calcDaysLeft(ymd: string): number {
  const target = new Date(`${ymd}T00:00:00`);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  return Math.ceil((target.getTime() - today.getTime()) / (1000 * 60 * 60 * 24));
}

export function CountdownManager({ onRefresh, onToast }: Props) {
  const [items, setItems] = useState<Countdown[]>([]);
  const [editId, setEditId] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [targetDate, setTargetDate] = useState(() => {
    const d = new Date(Date.now() + 14 * 86400000);
    return d.toISOString().slice(0, 10);
  });
  const [color, setColor] = useState('#d97706');
  const [priority, setPriority] = useState(10);
  const [isFeatured, setIsFeatured] = useState(false);

  async function load() {
    const list = await api.getCountdowns();
    setItems(list);
  }

  useEffect(() => {
    load().catch(() => {});
  }, []);

  async function handleSave() {
    if (!title.trim() || !targetDate) {
      onToast('请填写倒数日名称与目标日期');
      return;
    }
    try {
      if (editId) {
        const existing = items.find((c) => c.id === editId);
        await api.updateCountdown(editId, {
          title: title.trim(),
          target_date: targetDate,
          color,
          priority,
          is_featured: isFeatured,
          archived: existing?.archived ?? false,
        });
        onToast('倒数日已更新并同步大屏');
        setEditId(null);
      } else {
        await api.createCountdown({
          title: title.trim(),
          target_date: targetDate,
          color,
          priority,
          is_featured: isFeatured,
        });
        onToast(`已新增倒数日「${title.trim()}」`);
      }
      setTitle('');
      setIsFeatured(false);
      await load();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存倒数日失败');
    }
  }

  function startEdit(c: Countdown) {
    setEditId(c.id);
    setTitle(c.title);
    setTargetDate(c.target_date);
    setColor(c.color);
    setPriority(c.priority);
    setIsFeatured(c.is_featured);
  }

  async function setFeatured(c: Countdown) {
    await api.updateCountdown(c.id, {
      ...c,
      is_featured: true,
      archived: false,
    });
    onToast(`已将「${c.title}」设为今日看板常驻主推倒数日`);
    await load();
    await onRefresh();
  }

  async function toggleArchive(c: Countdown) {
    await api.updateCountdown(c.id, {
      ...c,
      archived: !c.archived,
      is_featured: c.archived ? c.is_featured : false,
    });
    onToast(!c.archived ? `已归档倒数日「${c.title}」` : `已恢复倒数日「${c.title}」`);
    await load();
    await onRefresh();
  }

  const activeItems = items.filter((i) => !i.archived);
  const archivedItems = items.filter((i) => i.archived);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-2xl font-extrabold text-stone-900">多倒数日管理</h1>
        <p className="text-sm text-stone-500">
          支持多个倒数日、颜色与优先级排序；可指定 1 项在学生今日看板常驻展示；目标日期过期后系统将自动停止倒计时并归档。
        </p>
      </div>

      {/* Add / Edit Form */}
      <div className="firefly-card rounded-3xl p-5">
        <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
          <CalendarClock className="h-4 w-4 text-amber-600" />
          {editId ? '编辑倒数日' : '新增倒数日'}
        </h2>
        <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-12">
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="例如：春季亲子朗读展示会"
            className="rounded-xl border border-stone-300 px-3.5 py-2 text-sm md:col-span-4"
          />
          <input
            type="date"
            value={targetDate}
            onChange={(e) => setTargetDate(e.target.value)}
            className="rounded-xl border border-stone-300 px-3 py-2 text-sm md:col-span-2"
          />
          <div className="flex items-center gap-2 md:col-span-2">
            <input
              type="color"
              value={color}
              onChange={(e) => setColor(e.target.value)}
              className="h-9 w-12 rounded-lg border border-stone-300 p-0.5"
            />
            <input
              type="number"
              value={priority}
              onChange={(e) => setPriority(Number(e.target.value))}
              title="优先级（数值越高越靠前）"
              className="w-full rounded-xl border border-stone-300 px-2.5 py-2 text-xs"
              placeholder="优先级"
            />
          </div>
          <label className="flex items-center gap-1.5 text-xs font-semibold text-stone-700 md:col-span-2">
            <input
              type="checkbox"
              checked={isFeatured}
              onChange={(e) => setIsFeatured(e.target.checked)}
            />
            首页常驻主推
          </label>
          <button
            onClick={handleSave}
            className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-amber-600 px-4 py-2 text-sm font-bold text-white md:col-span-2"
          >
            <Plus className="h-4 w-4" />
            {editId ? '保存修改' : '添加'}
          </button>
        </div>
      </div>

      {/* Active Countdowns */}
      <div className="space-y-2.5">
        <h2 className="text-sm font-bold text-stone-700">进行中的倒数日（{activeItems.length}）</h2>
        {activeItems.length === 0 ? (
          <div className="firefly-card rounded-2xl p-6 text-center text-xs text-stone-500">
            当前无进行中的倒数日
          </div>
        ) : (
          activeItems.map((c) => {
            const left = calcDaysLeft(c.target_date);
            return (
              <div
                key={c.id}
                className="firefly-card flex flex-wrap items-center justify-between gap-4 rounded-2xl border-l-8 p-4"
                style={{ borderLeftColor: c.color }}
              >
                <div>
                  <div className="flex items-center gap-2">
                    {c.is_featured && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2.5 py-0.5 text-xs font-bold text-amber-900">
                        <Star className="h-3 w-3 fill-amber-500 text-amber-500" />
                        首页常驻
                      </span>
                    )}
                    <span className="text-base font-bold text-stone-900">{c.title}</span>
                  </div>
                  <div className="mt-1 text-xs text-stone-500">
                    目标日期：{c.target_date} · 优先级：{c.priority} · 剩余{' '}
                    <strong className="text-stone-900">{Math.max(0, left)}</strong> 天
                  </div>
                </div>
                <div className="flex flex-wrap gap-2">
                  {!c.is_featured && (
                    <button
                      onClick={() => setFeatured(c)}
                      className="rounded-xl bg-amber-50 px-3 py-1.5 text-xs font-bold text-amber-800 hover:bg-amber-100"
                    >
                      设为首页主推
                    </button>
                  )}
                  <button
                    onClick={() => startEdit(c)}
                    className="inline-flex items-center gap-1 rounded-xl border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold text-stone-700"
                  >
                    <Edit3 className="h-3.5 w-3.5" />
                    编辑
                  </button>
                  <button
                    onClick={() => toggleArchive(c)}
                    className="inline-flex items-center gap-1 rounded-xl border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold text-stone-600"
                  >
                    <Archive className="h-3.5 w-3.5" />
                    归档
                  </button>
                  <button
                    onClick={async () => {
                      await api.deleteCountdown(c.id);
                      onToast(`已删除倒数日「${c.title}」`);
                      await load();
                      await onRefresh();
                    }}
                    className="rounded-xl bg-rose-50 px-2.5 py-1.5 text-rose-700"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            );
          })
        )}
      </div>

      {/* Archived Countdowns */}
      {archivedItems.length > 0 && (
        <div className="space-y-2">
          <h2 className="text-sm font-bold text-stone-500">已结束 / 已归档（{archivedItems.length}）</h2>
          {archivedItems.map((c) => (
            <div
              key={c.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-stone-200 bg-stone-100/80 px-4 py-3 text-xs text-stone-600"
            >
              <div>
                <span className="font-bold text-stone-700">{c.title}</span>
                <span className="ml-2">目标日期：{c.target_date}（已归档停止倒计时）</span>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={() => toggleArchive(c)}
                  className="inline-flex items-center gap-1 rounded-lg bg-white px-2.5 py-1 font-semibold text-stone-700"
                >
                  <RotateCcw className="h-3 w-3" />
                  恢复
                </button>
                <button
                  onClick={async () => {
                    await api.deleteCountdown(c.id);
                    await load();
                  }}
                  className="rounded-lg bg-rose-50 px-2 py-1 text-rose-700"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
