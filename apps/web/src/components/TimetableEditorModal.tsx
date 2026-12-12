import { useEffect, useState } from "react";
import { Plus, Trash2, X } from "lucide-react";
import {
  CARD_COLOR_LIST,
  WEEKDAY_TABS,
  type BoardCard,
  type CardColor,
  type TimetablePeriod,
} from "../types";

interface TimetableEditorModalProps {
  card: BoardCard;
  initialPeriods: TimetablePeriod[];
  defaultWeekday: number;
  onSave: (
    periods: TimetablePeriod[],
    cardStyle: { title: string; color: CardColor; column_index: number },
  ) => Promise<void>;
  onClose: () => void;
}

export function TimetableEditorModal({
  card,
  initialPeriods,
  defaultWeekday,
  onSave,
  onClose,
}: TimetableEditorModalProps) {
  const [activeWeekday, setActiveWeekday] = useState<number>(
    defaultWeekday >= 1 && defaultWeekday <= 5 ? defaultWeekday : 1,
  );
  const [periods, setPeriods] = useState<TimetablePeriod[]>(() =>
    initialPeriods.map((p) => ({ ...p })),
  );
  const [title, setTitle] = useState(card.title);
  const [color, setColor] = useState<CardColor>(card.color);
  const [columnIndex, setColumnIndex] = useState<number>(card.column_index);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const dayPeriods = periods
    .filter((p) => p.weekday === activeWeekday)
    .sort((a, b) => a.period_index - b.period_index);

  const updatePeriodField = (
    periodIndex: number,
    field: "label" | "subject" | "section",
    value: string,
  ) => {
    setPeriods((prev) =>
      prev.map((p) =>
        p.weekday === activeWeekday && p.period_index === periodIndex
          ? { ...p, [field]: value }
          : p,
      ),
    );
  };

  const addPeriod = (section: "morning" | "afternoon") => {
    const used = dayPeriods.map((p) => p.period_index);
    const nextIdx = used.length > 0 ? Math.max(...used) + 1 : 1;
    if (nextIdx > 12) return;
    setPeriods((prev) => [
      ...prev,
      {
        weekday: activeWeekday,
        period_index: nextIdx,
        section,
        label: `第${nextIdx}节`,
        subject: "",
      },
    ]);
  };

  const removePeriod = (periodIndex: number) => {
    setPeriods((prev) =>
      prev.filter((p) => !(p.weekday === activeWeekday && p.period_index === periodIndex)),
    );
  };

  const handleSubmit = async () => {
    setSaving(true);
    setError(null);
    try {
      const cleaned = periods
        .filter((p) => p.subject.trim().length > 0)
        .map((p) => ({
          ...p,
          label: p.label.trim() || `第${p.period_index}节`,
          subject: p.subject.trim(),
        }));
      await onSave(cleaned, {
        title: title.trim() || "今日课表",
        color,
        column_index: columnIndex,
      });
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "保存课表失败");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/35 p-4 backdrop-blur-[2px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="编辑周课表"
        className="flex max-h-[88vh] w-full max-w-xl flex-col rounded-3xl bg-white p-6 shadow-2xl"
      >
        <div className="mb-3 flex items-center justify-between">
          <div>
            <h3 className="text-lg font-bold text-slate-800">编辑周课表</h3>
            <p className="text-xs text-slate-500">配置一次周一至周五课表，每天按星期自动切换显示</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-full p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            aria-label="关闭"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Weekday tabs */}
        <div className="mb-4 flex gap-1.5 overflow-x-auto pb-1">
          {WEEKDAY_TABS.map((tab) => (
            <button
              key={tab.weekday}
              type="button"
              onClick={() => setActiveWeekday(tab.weekday)}
              className={[
                "shrink-0 rounded-xl px-3.5 py-1.5 text-sm font-semibold transition",
                activeWeekday === tab.weekday
                  ? "bg-amber-400 text-slate-900 shadow-sm"
                  : "bg-slate-100 text-slate-600 hover:bg-slate-200",
              ].join(" ")}
            >
              {tab.short}
            </button>
          ))}
        </div>

        {/* Period list */}
        <div className="flex-1 space-y-2.5 overflow-y-auto pr-1">
          {dayPeriods.length === 0 ? (
            <div className="rounded-2xl border border-dashed border-slate-200 py-8 text-center text-sm text-slate-400">
              当天暂无课程，点击下方按钮添加节次
            </div>
          ) : (
            dayPeriods.map((period) => (
              <div
                key={`${period.weekday}-${period.period_index}`}
                className="flex items-center gap-2 rounded-xl bg-slate-50 p-2"
              >
                <select
                  value={period.section}
                  onChange={(e) =>
                    updatePeriodField(period.period_index, "section", e.target.value)
                  }
                  className="rounded-lg border border-slate-200 bg-white px-2 py-1.5 text-xs font-medium text-slate-700 outline-none"
                >
                  <option value="morning">上午</option>
                  <option value="afternoon">下午</option>
                </select>
                <input
                  type="text"
                  value={period.label}
                  onChange={(e) =>
                    updatePeriodField(period.period_index, "label", e.target.value)
                  }
                  className="w-20 rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-sm text-slate-700 outline-none focus:border-amber-400"
                />
                <input
                  type="text"
                  value={period.subject}
                  onChange={(e) =>
                    updatePeriodField(period.period_index, "subject", e.target.value)
                  }
                  placeholder="学科名称"
                  className="flex-1 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-sm font-semibold text-slate-800 outline-none focus:border-amber-400"
                />
                <button
                  type="button"
                  onClick={() => removePeriod(period.period_index)}
                  className="rounded-lg p-1.5 text-slate-400 hover:bg-rose-50 hover:text-rose-600"
                  aria-label="删除节次"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            ))
          )}

          <div className="flex gap-2 pt-1">
            <button
              type="button"
              onClick={() => addPeriod("morning")}
              className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-3 py-1.5 text-xs font-semibold text-slate-600 hover:bg-slate-50"
            >
              <Plus className="h-3.5 w-3.5" /> 添加上午节次
            </button>
            <button
              type="button"
              onClick={() => addPeriod("afternoon")}
              className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-3 py-1.5 text-xs font-semibold text-slate-600 hover:bg-slate-50"
            >
              <Plus className="h-3.5 w-3.5" /> 添加下午节次
            </button>
          </div>

          {/* Card style section */}
          <div className="mt-4 border-t border-slate-100 pt-4">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-500">卡片标题</label>
                <input
                  type="text"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  className="w-full rounded-xl border border-slate-200 bg-slate-50 px-3 py-1.5 text-sm font-semibold text-slate-800 outline-none focus:bg-white"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-semibold text-slate-500">所在列</label>
                <div className="inline-flex rounded-xl bg-slate-100 p-1">
                  {["左列", "中列", "右列"].map((label, idx) => (
                    <button
                      key={label}
                      type="button"
                      onClick={() => setColumnIndex(idx)}
                      className={[
                        "rounded-lg px-3 py-1 text-xs font-semibold",
                        columnIndex === idx ? "bg-white text-slate-800 shadow-sm" : "text-slate-500",
                      ].join(" ")}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
              {CARD_COLOR_LIST.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  title={item.label}
                  onClick={() => setColor(item.id)}
                  style={{
                    backgroundColor: item.bg,
                    boxShadow:
                      item.id === color
                        ? "0 0 0 2px #ffffff, 0 0 0 4px #0284c7"
                        : `inset 0 0 0 1px ${item.ring}`,
                  }}
                  className="h-7 w-7 rounded-full"
                />
              ))}
            </div>
          </div>
        </div>

        {error && (
          <p className="mt-3 rounded-xl bg-rose-50 px-3 py-2 text-sm text-rose-600">{error}</p>
        )}

        <div className="mt-5 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl px-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-100"
          >
            取消
          </button>
          <button
            type="button"
            onClick={() => void handleSubmit()}
            disabled={saving}
            className="rounded-xl bg-slate-900 px-5 py-2 text-sm font-semibold text-white hover:bg-slate-800 disabled:opacity-50"
          >
            {saving ? "保存中…" : "保存周课表"}
          </button>
        </div>
      </div>
    </div>
  );
}
