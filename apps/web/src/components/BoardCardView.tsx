import { CARD_COLORS, type BoardCard, type TodaySchedule } from "../types";

interface BoardCardViewProps {
  card: BoardCard;
  todayDateLabel: string;
  weekdayLabel: string;
  todaySchedule: TodaySchedule;
  compact?: boolean;
  onDoubleClick?: () => void;
  onClick?: () => void;
}

export function BoardCardView({
  card,
  todayDateLabel,
  weekdayLabel,
  todaySchedule,
  compact = false,
  onDoubleClick,
  onClick,
}: BoardCardViewProps) {
  const palette = CARD_COLORS[card.color] ?? CARD_COLORS.cream;
  const isTimetable = card.kind === "timetable";

  return (
    <article
      data-testid={`board-card-${card.id}`}
      onDoubleClick={onDoubleClick}
      onClick={onClick}
      style={{
        backgroundColor: palette.bg,
        color: palette.body,
      }}
      className={[
        "group relative select-none rounded-[24px] transition-transform duration-150",
        "shadow-[0_4px_18px_rgba(15,35,55,0.08)]",
        compact ? "px-5 py-4 cursor-pointer active:scale-[0.99]" : "px-7 py-6 cursor-default",
      ].join(" ")}
    >
      {/* Header: Title + compact Date/Weekday on top-right */}
      <header className="mb-3.5 flex items-start justify-between gap-3">
        <h2
          style={{ color: palette.title }}
          className={[
            "font-bold tracking-tight leading-snug",
            compact ? "text-xl" : "text-[1.68em]",
          ].join(" ")}
        >
          {card.title}
        </h2>
        <div
          style={{ color: palette.muted }}
          className={[
            "shrink-0 text-right font-medium leading-[1.35]",
            compact ? "text-xs" : "text-[0.82em]",
          ].join(" ")}
        >
          <div>{todayDateLabel}</div>
          <div>{weekdayLabel}</div>
        </div>
      </header>

      {/* Body */}
      {isTimetable ? (
        <div className={compact ? "space-y-3 text-base" : "space-y-4 text-[1.14em]"}>
          {todaySchedule.morning.length === 0 && todaySchedule.afternoon.length === 0 ? (
            <p style={{ color: palette.muted }} className="py-3 leading-relaxed">
              {todaySchedule.is_weekend ? "周末愉快，今日无课表安排。" : "今日暂未设置课表，双击可编辑。"}
            </p>
          ) : (
            <>
              {todaySchedule.morning.length > 0 && (
                <div>
                  <div
                    style={{ color: palette.muted }}
                    className="mb-1.5 text-[0.92em] font-semibold tracking-wide"
                  >
                    上午
                  </div>
                  <div className="space-y-1.5">
                    {todaySchedule.morning.map((p) => (
                      <div
                        key={`m-${p.period_index}`}
                        className="grid grid-cols-[4.5em_1fr] items-baseline gap-2 leading-snug"
                      >
                        <span className="font-medium opacity-90">{p.label}</span>
                        <span className="font-semibold">{p.subject}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}

              {todaySchedule.afternoon.length > 0 && (
                <div>
                  <div
                    style={{ color: palette.muted }}
                    className="mb-1.5 text-[0.92em] font-semibold tracking-wide"
                  >
                    下午
                  </div>
                  <div className="space-y-1.5">
                    {todaySchedule.afternoon.map((p) => (
                      <div
                        key={`a-${p.period_index}`}
                        className="grid grid-cols-[4.5em_1fr] items-baseline gap-2 leading-snug"
                      >
                        <span className="font-medium opacity-90">{p.label}</span>
                        <span className="font-semibold">{p.subject}</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      ) : (
        <div
          className={[
            "whitespace-pre-wrap break-words font-normal",
            compact ? "text-[15px] leading-[1.65]" : "text-[1.15em] leading-[1.72]",
          ].join(" ")}
        >
          {card.content.trim() ? (
            card.content
          ) : (
            <span
              style={{ color: palette.muted }}
              className="opacity-0 transition-opacity duration-150 group-hover:opacity-80"
            >
              {compact ? "点击填写内容…" : "双击填写内容…"}
            </span>
          )}
        </div>
      )}
    </article>
  );
}
