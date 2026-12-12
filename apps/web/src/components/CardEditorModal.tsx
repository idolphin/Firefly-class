import { useEffect, useState } from "react";
import { ArrowDown, ArrowUp, Trash2, X } from "lucide-react";
import { CARD_COLOR_LIST, type BoardCard, type CardColor } from "../types";

interface CardEditorModalProps {
  mode: "create" | "edit";
  card?: BoardCard;
  defaultColumn?: number;
  onSave: (data: {
    title: string;
    content: string;
    color: CardColor;
    column_index: number;
  }) => Promise<void>;
  onMoveOrder?: (direction: "up" | "down") => Promise<void>;
  onDelete?: () => Promise<void>;
  onClose: () => void;
}

const COLUMN_LABELS = ["左列", "中列", "右列"];

export function CardEditorModal({
  mode,
  card,
  defaultColumn = 0,
  onSave,
  onMoveOrder,
  onDelete,
  onClose,
}: CardEditorModalProps) {
  const [title, setTitle] = useState(card?.title ?? "");
  const [content, setContent] = useState(card?.content ?? "");
  const [color, setColor] = useState<CardColor>(card?.color ?? "cream");
  const [columnIndex, setColumnIndex] = useState<number>(card?.column_index ?? defaultColumn);
  const [saving, setSaving] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const handleSubmit = async () => {
    if (!title.trim()) {
      setError("请输入卡片标题");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await onSave({
        title: title.trim(),
        content,
        color,
        column_index: columnIndex,
      });
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "保存失败");
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!onDelete) return;
    if (!confirmDelete) {
      setConfirmDelete(true);
      return;
    }
    setSaving(true);
    try {
      await onDelete();
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "删除失败");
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
        aria-label={mode === "create" ? "新建卡片" : "编辑卡片"}
        className="w-full max-w-lg rounded-3xl bg-white p-6 shadow-2xl"
      >
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-lg font-bold text-slate-800">
            {mode === "create" ? "新建桌面卡片" : `编辑「${card?.title}」`}
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded-full p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            aria-label="关闭"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <div className="space-y-4">
          <div>
            <label className="mb-1.5 block text-xs font-semibold text-slate-500">卡片标题</label>
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="例如：语文、数学、科学、通知…"
              autoFocus={mode === "create"}
              className="w-full rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2.5 text-base font-semibold text-slate-800 outline-none focus:border-sky-400 focus:bg-white"
            />
          </div>

          <div>
            <label className="mb-1.5 flex items-center justify-between text-xs font-semibold text-slate-500">
              <span>内容（支持换行与序号）</span>
              <span className="font-normal text-slate-400">Ctrl/⌘ + Enter 快速保存</span>
            </label>
            <textarea
              rows={6}
              value={content}
              autoFocus={mode === "edit"}
              onChange={(e) => setContent(e.target.value)}
              onKeyDown={(e) => {
                if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                  e.preventDefault();
                  void handleSubmit();
                }
              }}
              placeholder={"1. 完成练习册第12页。\n2. 预习下一课。"}
              className="w-full resize-y rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-3 text-base leading-relaxed text-slate-800 outline-none focus:border-sky-400 focus:bg-white"
            />
          </div>

          {/* Color palette */}
          <div>
            <label className="mb-2 block text-xs font-semibold text-slate-500">卡片配色</label>
            <div className="flex flex-wrap gap-2.5">
              {CARD_COLOR_LIST.map((item) => {
                const selected = item.id === color;
                return (
                  <button
                    key={item.id}
                    type="button"
                    title={item.label}
                    onClick={() => setColor(item.id)}
                    style={{
                      backgroundColor: item.bg,
                      boxShadow: selected
                        ? `0 0 0 2px #ffffff, 0 0 0 4px #0284c7`
                        : `inset 0 0 0 1px ${item.ring}`,
                    }}
                    className="h-8 w-8 rounded-full transition-transform hover:scale-105"
                    aria-label={item.label}
                  />
                );
              })}
            </div>
          </div>

          {/* Column and ordering */}
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <label className="mb-1.5 block text-xs font-semibold text-slate-500">所在列</label>
              <div className="inline-flex rounded-xl bg-slate-100 p-1">
                {COLUMN_LABELS.map((label, idx) => (
                  <button
                    key={label}
                    type="button"
                    onClick={() => setColumnIndex(idx)}
                    className={[
                      "rounded-lg px-3 py-1 text-xs font-semibold transition",
                      columnIndex === idx
                        ? "bg-white text-slate-800 shadow-sm"
                        : "text-slate-500 hover:text-slate-700",
                    ].join(" ")}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {mode === "edit" && onMoveOrder && (
              <div>
                <label className="mb-1.5 block text-xs font-semibold text-slate-500">列内顺序</label>
                <div className="inline-flex gap-1.5">
                  <button
                    type="button"
                    onClick={() => void onMoveOrder("up")}
                    className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50"
                  >
                    <ArrowUp className="h-3.5 w-3.5" /> 上移
                  </button>
                  <button
                    type="button"
                    onClick={() => void onMoveOrder("down")}
                    className="inline-flex items-center gap-1 rounded-xl border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50"
                  >
                    <ArrowDown className="h-3.5 w-3.5" /> 下移
                  </button>
                </div>
              </div>
            )}
          </div>

          {error && (
            <p className="rounded-xl bg-rose-50 px-3 py-2 text-sm text-rose-600">{error}</p>
          )}
        </div>

        <div className="mt-6 flex items-center justify-between gap-3">
          {mode === "edit" && onDelete ? (
            <button
              type="button"
              onClick={() => void handleDelete()}
              disabled={saving}
              className={[
                "inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-sm font-medium transition",
                confirmDelete
                  ? "bg-rose-600 text-white hover:bg-rose-700"
                  : "text-rose-600 hover:bg-rose-50",
              ].join(" ")}
            >
              <Trash2 className="h-4 w-4" />
              {confirmDelete ? "再次点击确认删除" : "删除卡片"}
            </button>
          ) : (
            <div />
          )}

          <div className="flex items-center gap-2">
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
              {saving ? "保存中…" : "保存"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
