import { useCallback, useEffect, useState } from "react";
import { CheckCircle2, Plus, Smartphone, Wifi, WifiOff } from "lucide-react";
import { boardApi, getSavedMobileToken, saveMobileToken } from "../api";
import { BoardCardView } from "../components/BoardCardView";
import { CardEditorModal } from "../components/CardEditorModal";
import { TimetableEditorModal } from "../components/TimetableEditorModal";
import { useBoardSync } from "../hooks/useBoardSync";
import { resolveFontStack, type BoardCard, type CardColor, type TimetablePeriod } from "../types";

function detectDeviceName(): string {
  const ua = navigator.userAgent;
  if (/iPhone/i.test(ua)) return "iPhone 教师手机";
  if (/iPad/i.test(ua)) return "iPad";
  if (/Android/i.test(ua)) return "Android 教师手机";
  return "教师移动设备";
}

export function MobilePage() {
  const [token, setToken] = useState<string | null>(() => getSavedMobileToken());
  const [pairCode, setPairCode] = useState("");
  const [pairingBusy, setPairingBusy] = useState(false);
  const [pairError, setPairError] = useState<string | null>(null);
  const [creatingCard, setCreatingCard] = useState(false);
  const [editingCard, setEditingCard] = useState<BoardCard | null>(null);
  const [editingTimetable, setEditingTimetable] = useState<BoardCard | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const isLocalhost =
    window.location.hostname === "127.0.0.1" || window.location.hostname === "localhost";
  const canConnect = isLocalhost || Boolean(token);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((prev) => (prev === msg ? null : prev));
    }, 2400);
  }, []);

  const submitPairCode = useCallback(async (rawCode: string) => {
    const cleaned = rawCode.trim();
    if (!cleaned) {
      setPairError("请输入 6 位配对码");
      return;
    }
    setPairingBusy(true);
    setPairError(null);
    try {
      const res = await boardApi.completePairing(cleaned, detectDeviceName());
      saveMobileToken(res.token);
      setToken(res.token);
      setPairCode("");
      // Clean ?pair= from address bar
      const url = new URL(window.location.href);
      if (url.searchParams.has("pair")) {
        url.searchParams.delete("pair");
        window.history.replaceState({}, "", url.toString());
      }
      showToast("已连接教室桌面看板");
    } catch (err) {
      setPairError(err instanceof Error ? err.message : "配对失败，请重新扫码");
    } finally {
      setPairingBusy(false);
    }
  }, [showToast]);

  // Auto-pair when opened via QR code link (?pair=123456)
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const codeFromUrl = params.get("pair");
    if (codeFromUrl) {
      setPairCode(codeFromUrl);
      void submitPairCode(codeFromUrl);
    }
  }, [submitPairCode]);

  const { board, connected, loading, error, refresh } = useBoardSync({
    token,
    enabled: canConnect,
    onAuthError: (msg) => {
      saveMobileToken(null);
      setToken(null);
      setPairError(msg);
    },
  });

  if (!canConnect) {
    return (
      <div className="min-h-screen bg-slate-100 px-5 py-10">
        <div className="mx-auto max-w-sm rounded-3xl bg-white p-6 shadow-sm">
          <div className="mb-4 flex items-center gap-2.5">
            <div className="flex h-10 w-10 items-center justify-center rounded-2xl bg-sky-100 text-sky-700">
              <Smartphone className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-lg font-bold text-slate-900">连接教室桌面看板</h1>
              <p className="text-xs text-slate-500">扫码自动连接，或输入屏幕上的 6 位配对码</p>
            </div>
          </div>

          <div className="space-y-3">
            <input
              type="text"
              inputMode="numeric"
              maxLength={6}
              value={pairCode}
              onChange={(e) => setPairCode(e.target.value)}
              placeholder="输入 6 位配对码"
              className="w-full rounded-2xl border border-slate-200 bg-slate-50 px-4 py-3 text-center font-mono text-2xl font-bold tracking-[0.35em] text-slate-800 outline-none focus:border-sky-500 focus:bg-white"
            />
            {pairError && (
              <p className="rounded-xl bg-rose-50 px-3 py-2 text-xs text-rose-600">{pairError}</p>
            )}
            <button
              type="button"
              disabled={pairingBusy}
              onClick={() => void submitPairCode(pairCode)}
              className="w-full rounded-2xl bg-slate-900 py-3 text-sm font-semibold text-white active:scale-[0.99] disabled:opacity-50"
            >
              {pairingBusy ? "配对中…" : "连接大屏"}
            </button>
          </div>
        </div>
      </div>
    );
  }

  const handleCreateCard = async (data: {
    title: string;
    content: string;
    color: CardColor;
    column_index: number;
  }) => {
    await boardApi.createCard(data, token);
    await refresh();
    showToast(`已同步新增「${data.title}」到大屏`);
  };

  const handleSaveCard = async (
    card: BoardCard,
    data: { title: string; content: string; color: CardColor; column_index: number },
  ) => {
    await boardApi.updateCard(card.id, data, token);
    await refresh();
    showToast(`已同步「${data.title}」到大屏`);
  };

  const handleDeleteCard = async (card: BoardCard) => {
    await boardApi.deleteCard(card.id, token);
    await refresh();
    showToast(`已从大屏移除「${card.title}」`);
  };

  const handleSaveTimetable = async (
    card: BoardCard,
    periods: TimetablePeriod[],
    style: { title: string; color: CardColor; column_index: number },
  ) => {
    await Promise.all([
      boardApi.saveTimetable(periods, token),
      boardApi.updateCard(card.id, style, token),
    ]);
    await refresh();
    showToast("周课表已同步到大屏");
  };

  return (
    <div className="min-h-screen bg-[#e7f1f7] pb-20">
      {/* Compact sticky mobile top bar */}
      <header className="sticky top-0 z-20 flex items-center justify-between bg-white/90 px-4 py-3 shadow-xs backdrop-blur-md">
        <div>
          <h1 className="text-base font-bold text-slate-900">教室桌面看板</h1>
          <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-500">
            {connected ? (
              <>
                <Wifi className="h-3.5 w-3.5 text-emerald-600" />
                <span className="text-emerald-700">已实时同步大屏</span>
              </>
            ) : (
              <>
                <WifiOff className="h-3.5 w-3.5 text-amber-500" />
                <span>重连中…</span>
              </>
            )}
            {board && (
              <span className="text-slate-400">
                · {board.today_date_label} {board.weekday_label}
              </span>
            )}
          </div>
        </div>

        <button
          type="button"
          onClick={() => setCreatingCard(true)}
          className="inline-flex items-center gap-1 rounded-full bg-slate-900 px-3.5 py-2 text-xs font-semibold text-white active:scale-95"
        >
          <Plus className="h-4 w-4" />
          <span>新增卡片</span>
        </button>
      </header>

      <main className="mx-auto max-w-lg space-y-3.5 px-4 pt-4">
        <p className="px-1 text-xs text-slate-500">轻点任意卡片即可修改文字或配色，保存后教室大屏立即刷新。</p>

        {loading && !board ? (
          <div className="rounded-2xl bg-white p-6 text-center text-sm text-slate-500">
            正在同步大屏内容…
          </div>
        ) : !board ? (
          <div className="rounded-2xl bg-white p-6 text-center text-sm text-rose-600">
            {error ?? "无法读取看板内容"}
          </div>
        ) : (
          <div
            className="space-y-3.5"
            style={{ fontFamily: resolveFontStack(board.config.font_family) }}
          >
            {board.cards.map((card) => (
              <BoardCardView
                key={card.id}
                card={card}
                compact
                todayDateLabel={board.today_date_label}
                weekdayLabel={board.weekday_label}
                todaySchedule={board.today_schedule}
                onClick={() => {
                  if (card.kind === "timetable") {
                    setEditingTimetable(card);
                  } else {
                    setEditingCard(card);
                  }
                }}
              />
            ))}
          </div>
        )}
      </main>

      {toast && (
        <div className="fixed bottom-5 left-1/2 z-50 flex -translate-x-1/2 items-center gap-1.5 rounded-full bg-slate-900/90 px-4 py-2 text-xs font-medium text-white shadow-lg">
          <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
          <span>{toast}</span>
        </div>
      )}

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
          onDelete={() => handleDeleteCard(editingCard)}
          onClose={() => setEditingCard(null)}
        />
      )}

      {editingTimetable && board && (
        <TimetableEditorModal
          card={editingTimetable}
          initialPeriods={board.weekly_timetable}
          defaultWeekday={board.weekday}
          onSave={(periods, style) => handleSaveTimetable(editingTimetable, periods, style)}
          onClose={() => setEditingTimetable(null)}
        />
      )}
    </div>
  );
}
