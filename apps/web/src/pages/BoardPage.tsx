import { useCallback, useMemo, useState } from "react";
import { Plus, QrCode, SlidersHorizontal, X } from "lucide-react";
import { boardApi } from "../api";
import { BoardCardView } from "../components/BoardCardView";
import { CardEditorModal } from "../components/CardEditorModal";
import { QrPairModal } from "../components/QrPairModal";
import { TimetableEditorModal } from "../components/TimetableEditorModal";
import { useBoardSync } from "../hooks/useBoardSync";
import {
  FONT_FAMILY_OPTIONS,
  resolveFontStack,
  type BackdropMode,
  type BoardCard,
  type BoardConfig,
  type CardColor,
  type FontFamily,
  type TimetablePeriod,
} from "../types";

export function BoardPage() {
  const [qrOpen, setQrOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [creatingCard, setCreatingCard] = useState(false);
  const [editingCard, setEditingCard] = useState<BoardCard | null>(null);
  const [editingTimetable, setEditingTimetable] = useState<BoardCard | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((prev) => (prev === msg ? null : prev));
    }, 2400);
  }, []);

  const { board, loading, error, refresh } = useBoardSync({
    onOpenQr: () => setQrOpen(true),
  });

  const columns = useMemo(() => {
    const cols: [BoardCard[], BoardCard[], BoardCard[]] = [[], [], []];
    if (!board) return cols;
    const sorted = [...board.cards].sort((a, b) => a.sort_order - b.sort_order);
    for (const card of sorted) {
      const idx = Math.max(0, Math.min(2, card.column_index)) as 0 | 1 | 2;
      cols[idx].push(card);
    }
    return cols;
  }, [board]);

  const handleCardDoubleClick = (card: BoardCard) => {
    if (card.kind === "timetable") {
      setEditingTimetable(card);
    } else {
      setEditingCard(card);
    }
  };

  const handleCreateCard = async (data: {
    title: string;
    content: string;
    color: CardColor;
    column_index: number;
  }) => {
    await boardApi.createCard(data);
    await refresh();
    showToast(`已添加「${data.title}」`);
  };

  const handleSaveCard = async (
    card: BoardCard,
    data: { title: string; content: string; color: CardColor; column_index: number },
  ) => {
    await boardApi.updateCard(card.id, data);
    await refresh();
    showToast(`已更新「${data.title}」`);
  };

  const handleMoveCardOrder = async (card: BoardCard, direction: "up" | "down") => {
    const colIdx = Math.max(0, Math.min(2, card.column_index)) as 0 | 1 | 2;
    const colCards = columns[colIdx];
    const currentIdx = colCards.findIndex((c) => c.id === card.id);
    if (currentIdx === -1) return;
    const targetIdx = direction === "up" ? currentIdx - 1 : currentIdx + 1;
    if (targetIdx < 0 || targetIdx >= colCards.length) return;

    const neighbor = colCards[targetIdx];
    const myOrder = card.sort_order;
    const neighborOrder =
      neighbor.sort_order === myOrder
        ? direction === "up"
          ? myOrder - 10
          : myOrder + 10
        : neighbor.sort_order;

    await Promise.all([
      boardApi.updateCard(card.id, { sort_order: neighborOrder }),
      boardApi.updateCard(neighbor.id, { sort_order: myOrder }),
    ]);
    await refresh();
  };

  const handleDeleteCard = async (card: BoardCard) => {
    await boardApi.deleteCard(card.id);
    await refresh();
    showToast(`已删除「${card.title}」`);
  };

  const handleSaveTimetable = async (
    card: BoardCard,
    periods: TimetablePeriod[],
    style: { title: string; color: CardColor; column_index: number },
  ) => {
    await Promise.all([
      boardApi.saveTimetable(periods),
      boardApi.updateCard(card.id, style),
    ]);
    await refresh();
    showToast("周课表已保存，每天将按星期自动切换");
  };

  const handlePatchConfig = async (patch: Partial<BoardConfig>) => {
    const res = await boardApi.updateConfig(patch);
    await refresh();
    if (res.message) showToast(res.message);
  };

  if (loading && !board) {
    return (
      <div className="board-wallpaper flex min-h-screen items-center justify-center">
        <div className="rounded-2xl bg-white/80 px-6 py-4 text-sm font-medium text-slate-600 shadow-sm">
          正在载入桌面卡片看板…
        </div>
      </div>
    );
  }

  if (!board) {
    return (
      <div className="board-wallpaper flex min-h-screen items-center justify-center p-6">
        <div className="max-w-sm rounded-3xl bg-white p-6 text-center shadow-lg">
          <p className="text-base font-bold text-slate-800">暂时无法连接本地看板服务</p>
          <p className="mt-2 text-sm text-slate-500">{error ?? "请确认 Firefly Class 正在运行"}</p>
          <button
            type="button"
            onClick={() => void refresh()}
            className="mt-4 rounded-xl bg-slate-900 px-4 py-2 text-sm font-semibold text-white"
          >
            重试连接
          </button>
        </div>
      </div>
    );
  }

  const isTransparent = board.config.backdrop_mode === "transparent";
  const fontScale = board.config.font_scale || 1;
  // On browser preview with wallpaper backdrop, reserve gentle left breathing room like desktop icons
  const previewLeftPad = !board.lan.is_desktop_host
    ? Math.min(220, Math.max(24, Math.round(board.config.left_margin_px * 0.85)))
    : 28;

  return (
    <div
      className={[
        "relative min-h-screen w-full transition-colors duration-200",
        isTransparent ? "bg-transparent" : "board-wallpaper",
      ].join(" ")}
      style={{
        fontSize: `calc(clamp(14px, 1.05vw, 17.5px) * ${fontScale})`,
      }}
    >
      {/* Main 3-column masonry board */}
      <main
        className="mx-auto flex min-h-screen w-full max-w-[1440px] items-start py-7 pr-7 lg:py-9 lg:pr-10"
        style={{
          paddingLeft: `${previewLeftPad}px`,
          fontFamily: resolveFontStack(board.config.font_family),
        }}
      >
        <div className="grid w-full grid-cols-1 gap-5 md:grid-cols-3 lg:gap-6">
          {columns.map((colCards, colIdx) => (
            <section
              key={colIdx}
              aria-label={`第${colIdx + 1}列卡片`}
              className="flex flex-col gap-5 lg:gap-6"
            >
              {colCards.map((card) => (
                <BoardCardView
                  key={card.id}
                  card={card}
                  todayDateLabel={board.today_date_label}
                  weekdayLabel={board.weekday_label}
                  todaySchedule={board.today_schedule}
                  onDoubleClick={() => handleCardDoubleClick(card)}
                />
              ))}
            </section>
          ))}
        </div>
      </main>

      {/* Quiet hover-reveal corner dock (virtually invisible when idle) */}
      <div className="fixed right-4 bottom-4 z-30 flex items-center gap-1.5 rounded-full bg-slate-900/75 px-2.5 py-1.5 text-white opacity-15 shadow-lg backdrop-blur-md transition-opacity duration-200 hover:opacity-100 focus-within:opacity-100">
        <button
          type="button"
          onClick={() => setCreatingCard(true)}
          className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium hover:bg-white/15"
          title="新建桌面卡片"
        >
          <Plus className="h-3.5 w-3.5" />
          <span>卡片</span>
        </button>
        <button
          type="button"
          onClick={() => setQrOpen(true)}
          className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium hover:bg-white/15"
          title="手机扫码编辑"
        >
          <QrCode className="h-3.5 w-3.5" />
          <span>手机扫码</span>
        </button>
        <button
          type="button"
          onClick={() => setSettingsOpen((v) => !v)}
          className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium hover:bg-white/15"
          title="外观与桌面贴合设置"
        >
          <SlidersHorizontal className="h-3.5 w-3.5" />
          <span>设置</span>
        </button>
      </div>

      {/* Compact settings popover */}
      {settingsOpen && (
        <div
          role="dialog"
          aria-label="桌面看板设置"
          className="fixed right-4 bottom-16 z-40 w-80 rounded-3xl bg-white p-5 text-sm shadow-2xl ring-1 ring-slate-200"
        >
          <div className="mb-3 flex items-center justify-between">
            <span className="font-bold text-slate-800">看板显示设置</span>
            <button
              type="button"
              onClick={() => setSettingsOpen(false)}
              className="rounded-full p-1 text-slate-400 hover:bg-slate-100"
              aria-label="关闭设置"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="space-y-4">
            <div>
              <div className="mb-1.5 text-xs font-semibold text-slate-500">卡片字体</div>
              <div className="grid grid-cols-3 gap-1.5 rounded-xl bg-slate-100 p-1">
                {FONT_FAMILY_OPTIONS.map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => void handlePatchConfig({ font_family: opt.id as FontFamily })}
                    style={{ fontFamily: opt.stack }}
                    className={[
                      "rounded-lg py-1.5 text-xs font-semibold transition",
                      (board.config.font_family ?? "handwriting") === opt.id
                        ? "bg-white text-slate-800 shadow-xs"
                        : "text-slate-500",
                    ].join(" ")}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <div className="mb-1.5 flex justify-between text-xs font-semibold text-slate-500">
                <span>字号缩放</span>
                <span>{Math.round(board.config.font_scale * 100)}%</span>
              </div>
              <input
                type="range"
                min={0.85}
                max={1.25}
                step={0.05}
                value={board.config.font_scale}
                onChange={(e) =>
                  void handlePatchConfig({ font_scale: Number(e.target.value) })
                }
                className="w-full accent-sky-600"
              />
            </div>

            <div>
              <div className="mb-1.5 flex justify-between text-xs font-semibold text-slate-500">
                <span>左侧桌面图标留白</span>
                <span>{board.config.left_margin_px} px</span>
              </div>
              <input
                type="range"
                min={0}
                max={320}
                step={16}
                value={board.config.left_margin_px}
                onChange={(e) =>
                  void handlePatchConfig({ left_margin_px: Number(e.target.value) })
                }
                className="w-full accent-sky-600"
              />
            </div>

            <div>
              <div className="mb-1.5 text-xs font-semibold text-slate-500">背景模式</div>
              <div className="grid grid-cols-2 gap-1.5 rounded-xl bg-slate-100 p-1">
                {(
                  [
                    ["wallpaper", "浅蓝桌面背景"],
                    ["transparent", "透明贴合壁纸"],
                  ] as [BackdropMode, string][]
                ).map(([mode, label]) => (
                  <button
                    key={mode}
                    type="button"
                    onClick={() => void handlePatchConfig({ backdrop_mode: mode })}
                    className={[
                      "rounded-lg py-1.5 text-xs font-semibold transition",
                      board.config.backdrop_mode === mode
                        ? "bg-white text-slate-800 shadow-xs"
                        : "text-slate-500",
                    ].join(" ")}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div className="flex items-center justify-between pt-1">
              <div>
                <div className="text-xs font-semibold text-slate-700">贴合 Windows 桌面底层</div>
                <div className="text-[11px] text-slate-400">打开 PPT / 白板自动盖住不抢焦点</div>
              </div>
              <button
                type="button"
                onClick={() =>
                  void handlePatchConfig({ pinned_to_desktop: !board.config.pinned_to_desktop })
                }
                className={[
                  "relative h-5 w-9 rounded-full transition-colors",
                  board.config.pinned_to_desktop ? "bg-sky-500" : "bg-slate-300",
                ].join(" ")}
                aria-label="切换贴合桌面底层"
              >
                <span
                  className={[
                    "absolute top-0.5 h-4 w-4 rounded-full bg-white shadow transition-transform",
                    board.config.pinned_to_desktop ? "left-4" : "left-0.5",
                  ].join(" ")}
                />
              </button>
            </div>
          </div>

          <p className="mt-4 border-t border-slate-100 pt-3 text-[11px] text-slate-400">
            提示：双击任意卡片即可直接修改内容，双击“今日课表”可编辑周一至周五课表。
          </p>
        </div>
      )}

      {/* Subtle status toast */}
      {toast && (
        <div className="fixed bottom-5 left-1/2 z-50 -translate-x-1/2 rounded-full bg-slate-900/85 px-4 py-2 text-xs font-medium text-white shadow-lg">
          {toast}
        </div>
      )}

      {/* Modals */}
      {creatingCard && (
        <CardEditorModal
          mode="create"
          defaultColumn={0}
          onSave={handleCreateCard}
          onClose={() => setCreatingCard(false)}
        />
      )}

      {editingCard && (
        <CardEditorModal
          mode="edit"
          card={editingCard}
          onSave={(data) => handleSaveCard(editingCard, data)}
          onMoveOrder={(dir) => handleMoveCardOrder(editingCard, dir)}
          onDelete={() => handleDeleteCard(editingCard)}
          onClose={() => setEditingCard(null)}
        />
      )}

      {editingTimetable && (
        <TimetableEditorModal
          card={editingTimetable}
          initialPeriods={board.weekly_timetable}
          defaultWeekday={board.weekday}
          onSave={(periods, style) => handleSaveTimetable(editingTimetable, periods, style)}
          onClose={() => setEditingTimetable(null)}
        />
      )}

      {qrOpen && (
        <QrPairModal
          lan={board.lan}
          config={board.config}
          onToggleRemote={(enabled) => handlePatchConfig({ remote_access_enabled: enabled })}
          onClose={() => setQrOpen(false)}
        />
      )}
    </div>
  );
}
