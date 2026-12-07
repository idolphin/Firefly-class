import { useEffect, useMemo, useState } from 'react';
import {
  Bell,
  BookOpen,
  Calendar,
  Clock,
  EyeOff,
  Flower2,
  Megaphone,
  Moon,
  Sparkles,
  Volume2,
} from 'lucide-react';
import { BrandLogo } from '../components/BrandLogo';
import { useClassroomSync } from '../hooks/useClassroomSync';
import type { DashboardPayload, DisplayConfig } from '../types';

const DEFAULT_DISPLAY_CONFIG: DisplayConfig = {
  theme: 'firefly_warm',
  layout: 'standard',
  font_scale: 1.0,
  target_display: 'primary',
  show_announcements: true,
  show_timetable: true,
  show_current_next: true,
  show_assignments: true,
  show_countdowns: true,
  show_rewards: true,
  show_motto: true,
};

function daysRemaining(targetDate: string): number {
  const target = new Date(`${targetDate}T00:00:00`);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  return Math.max(0, Math.ceil((target.getTime() - today.getTime()) / (1000 * 60 * 60 * 24)));
}

function formatClock(d: Date): { hm: string; sec: string; dateStr: string } {
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  const ss = String(d.getSeconds()).padStart(2, '0');
  const dateStr = `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
  return { hm: `${hh}:${mm}`, sec: ss, dateStr };
}

interface ThemeClasses {
  pageBg: string;
  headerBorder: string;
  titleText: string;
  subText: string;
  card: string;
  innerCard: string;
  pinnedCard: string;
  spotCard: string;
  footerText: string;
}

function getThemeClasses(theme: string): ThemeClasses {
  if (theme === 'evening_dark') {
    return {
      pageBg: 'bg-[#14191c] text-stone-100',
      headerBorder: 'border-stone-700/80',
      titleText: 'text-stone-50',
      subText: 'text-stone-400',
      card: 'border border-stone-700/80 bg-[#1d2429] text-stone-100 shadow-sm',
      innerCard: 'border border-stone-700/70 bg-[#252e34] text-stone-100',
      pinnedCard: 'border border-amber-500/50 bg-amber-500/15 text-amber-50',
      spotCard: 'bg-[#0e1214] border border-amber-500/30 text-white shadow-md',
      footerText: 'text-stone-500',
    };
  }
  if (theme === 'classroom_high_contrast') {
    return {
      pageBg: 'bg-white text-black',
      headerBorder: 'border-stone-300',
      titleText: 'text-black',
      subText: 'text-stone-700',
      card: 'border-2 border-stone-900/20 bg-white text-black shadow-none',
      innerCard: 'border border-stone-300 bg-stone-50 text-black',
      pinnedCard: 'border-2 border-amber-600 bg-amber-50 text-black',
      spotCard: 'bg-black text-white shadow-none',
      footerText: 'text-stone-500',
    };
  }
  return {
    pageBg: 'bg-[#fbf8f1] text-[#1e2421]',
    headerBorder: 'border-[#e9e2d2]',
    titleText: 'text-stone-900',
    subText: 'text-stone-600',
    card: 'firefly-card',
    innerCard: 'border border-stone-200/80 bg-[#fdfcf9]',
    pinnedCard: 'border border-amber-200 bg-amber-50/70',
    spotCard: 'bg-[#242a2e] text-white shadow-md',
    footerText: 'text-stone-400',
  };
}

export function ScreenPage() {
  const { dashboard, connection, errorMessage } = useClassroomSync();
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(id);
  }, []);

  if (!dashboard) {
    return (
      <div className="flex min-h-screen flex-col items-center justify-center bg-[#fbf8f1] p-8 text-center">
        <BrandLogo />
        <p className="mt-6 text-xl font-medium text-stone-700">
          {errorMessage || '正在连接教室本地服务...'}
        </p>
        <p className="mt-2 text-sm text-stone-500">连接状态：{connection}</p>
      </div>
    );
  }

  return <ScreenView dashboard={dashboard} now={now} connection={connection} />;
}

export function ScreenView({
  dashboard,
  now,
  connection,
}: {
  dashboard: DashboardPayload;
  now: Date;
  connection: string;
}) {
  const { class_info, screen_state, schedule, announcements, countdowns, assignments, recent_rewards } =
    dashboard;
  const cfg: DisplayConfig = screen_state.display_config ?? DEFAULT_DISPLAY_CONFIG;
  const theme = getThemeClasses(cfg.theme);
  const compact = cfg.layout === 'compact';
  const clock = formatClock(now);
  const scale = cfg.font_scale || screen_state.font_scale || 1.0;

  const autoRestoreRemainingSec = useMemo(() => {
    if (!screen_state.auto_restore_at) return null;
    const diff = Math.ceil((new Date(screen_state.auto_restore_at).getTime() - now.getTime()) / 1000);
    return diff > 0 ? diff : null;
  }, [screen_state.auto_restore_at, now]);

  const dndActive = useMemo(() => {
    if (!screen_state.dnd_until) return false;
    return new Date(screen_state.dnd_until).getTime() > now.getTime();
  }, [screen_state.dnd_until, now]);

  const spotlightAnn = useMemo(
    () => announcements.find((a) => a.id === screen_state.spotlight_announcement_id) ?? null,
    [announcements, screen_state.spotlight_announcement_id],
  );

  // Mode 1: Hidden
  if (screen_state.mode === 'hidden') {
    return (
      <div className="flex min-h-screen flex-col items-center justify-center bg-[#1e2421] p-10 text-center text-stone-100">
        <div className="flex h-16 w-16 items-center justify-center rounded-2xl bg-amber-500/15 text-amber-400">
          <EyeOff className="h-8 w-8" />
        </div>
        <h1 className="mt-6 text-3xl font-bold tracking-tight">学生大屏已收起至系统托盘</h1>
        <p className="mt-3 max-w-lg text-base text-stone-400">
          当前不会遮挡希沃白板或 PowerPoint 授课画面。教师可通过手机遥控端点击「立即上屏」、使用系统托盘菜单或全局快捷键重新唤出。
        </p>
        <div className="mt-6 inline-flex items-center gap-2 rounded-full border border-stone-700 bg-stone-800/80 px-4 py-1.5 text-sm text-stone-300">
          <Clock className="h-4 w-4 text-amber-400" />
          {clock.dateStr} {schedule.weekday_label} · {clock.hm}:{clock.sec}
        </div>
      </div>
    );
  }

  // Mode 2: Compact Desktop Floating Bar
  if (screen_state.mode === 'floating_bar') {
    const pinned = announcements.find((a) => a.is_pinned) || announcements[0];
    return (
      <div className="flex min-h-screen items-center justify-center bg-transparent p-2">
        <div className="flex w-full max-w-5xl items-center justify-between gap-4 rounded-2xl border border-amber-300/80 bg-[#fffdf7]/95 px-5 py-3 shadow-lg backdrop-blur">
          <div className="flex items-center gap-3">
            <BrandLogo compact />
            <div>
              <div className="flex items-center gap-2">
                <span className="text-lg font-bold text-stone-900">{class_info.name}</span>
                <span className="rounded-full bg-amber-100 px-2.5 py-0.5 text-xs font-semibold text-amber-900">
                  {schedule.phase_label}
                </span>
                <span className="rounded-full bg-stone-100 px-2 py-0.5 text-xs font-semibold text-stone-600">
                  第{schedule.week_number}周·{schedule.week_parity_label}
                </span>
              </div>
              <div className="text-xs text-stone-500">
                {clock.dateStr} {schedule.weekday_label}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-4">
            <div className="rounded-xl bg-amber-50 px-3.5 py-1.5 text-sm">
              <span className="text-stone-500">当前：</span>
              <span className="font-bold text-stone-900">
                {schedule.current_period ? schedule.current_period.subject_name : schedule.phase_label}
              </span>
            </div>
            {schedule.next_period && (
              <div className="rounded-xl bg-stone-100 px-3.5 py-1.5 text-sm">
                <span className="text-stone-500">下节：</span>
                <span className="font-bold text-stone-900">{schedule.next_period.subject_name}</span>
                {schedule.minutes_until_next !== null && (
                  <span className="ml-1.5 text-xs text-amber-700">
                    ({schedule.minutes_until_next}分钟后)
                  </span>
                )}
              </div>
            )}
          </div>

          <div className="hidden max-w-xs truncate text-sm text-stone-600 md:block">
            {pinned ? `📢 ${pinned.title}` : class_info.motto}
          </div>

          <div className="font-mono text-2xl font-bold tracking-tight text-stone-900">
            {clock.hm}
          </div>
        </div>
      </div>
    );
  }

  // Mode 3: Focused Classroom Activity
  if (screen_state.mode === 'activity' && screen_state.active_activity) {
    const act = screen_state.active_activity;
    const progress = act.step_total > 0 ? Math.min(100, Math.round((act.step_index / act.step_total) * 100)) : 0;
    const typeLabel =
      act.activity_type === 'dictation'
        ? '课堂听写'
        : act.activity_type === 'reading'
          ? '课堂朗读'
          : '课文背诵';

    return (
      <div
        className={`flex min-h-screen flex-col justify-between p-8 md:p-12 ${theme.pageBg}`}
        style={{ fontSize: `${scale}rem` }}
      >
        <header className={`flex items-center justify-between border-b pb-5 ${theme.headerBorder}`}>
          <div className="flex items-center gap-4">
            <BrandLogo compact />
            <div>
              <span className="rounded-full bg-amber-100 px-3 py-1 text-sm font-semibold text-amber-900">
                {typeLabel}
              </span>
              <h1 className={`mt-1 text-3xl font-extrabold md:text-4xl ${theme.titleText}`}>{act.title}</h1>
            </div>
          </div>
          <div className="text-right">
            <div className={`font-mono text-4xl font-bold ${theme.titleText}`}>{clock.hm}</div>
            <div className={`text-sm ${theme.subText}`}>{class_info.name}</div>
          </div>
        </header>

        <main className="my-auto flex flex-col items-center justify-center py-10 text-center">
          {act.activity_type === 'dictation' ? (
            <div className={`w-full max-w-3xl rounded-3xl p-10 ${theme.card}`}>
              <div className="text-lg font-medium text-amber-600">{act.subtitle}</div>
              <div className={`mt-4 text-7xl font-black tracking-tight md:text-8xl ${theme.titleText}`}>
                第 {act.step_index}{' '}
                <span className="text-4xl font-semibold opacity-50">/ {act.step_total} 题</span>
              </div>

              {act.reveal_answer && act.visible_text ? (
                <div className="mt-8 rounded-2xl bg-amber-50 p-6">
                  <div className="text-sm font-semibold text-amber-700">教师已公布参考答案</div>
                  <div className="mt-2 text-4xl font-bold tracking-wider text-stone-900">
                    {act.visible_text}
                  </div>
                </div>
              ) : (
                <p className={`mt-8 text-2xl font-medium ${theme.subText}`}>
                  {act.paused ? '⏸ 听写已暂停，请检查书写与坐姿' : '🎧 请认真倾听播报，工整书写词语'}
                </p>
              )}

              <div className="mt-8 h-3.5 w-full overflow-hidden rounded-full bg-stone-200/60">
                <div
                  className="h-full rounded-full bg-amber-500 transition-all duration-300"
                  style={{ width: `${progress}%` }}
                />
              </div>
              {screen_state.tts_speaking && (
                <div className="mt-5 inline-flex items-center gap-2 rounded-full bg-emerald-50 px-4 py-1.5 text-base font-medium text-emerald-800">
                  <Volume2 className="h-5 w-5 animate-pulse" />
                  正在语音播报中...
                </div>
              )}
            </div>
          ) : (
            <div className={`w-full max-w-4xl rounded-3xl p-10 text-left md:p-14 ${theme.card}`}>
              <div className="flex items-center justify-between text-base text-amber-600">
                <span className="font-semibold">{act.subtitle}</span>
                {act.hide_mode && (
                  <span className="rounded-full bg-amber-100 px-3 py-1 text-sm font-semibold text-amber-900">
                    模式：{act.hide_mode}
                  </span>
                )}
              </div>
              <div
                className={`mt-8 whitespace-pre-line text-3xl leading-[1.9] font-semibold tracking-wide md:text-5xl ${theme.titleText}`}
              >
                {act.visible_text || '请同学们合上课本，自信流利地背诵本段内容。'}
              </div>
            </div>
          )}
        </main>

        <footer className={`flex items-center justify-between text-sm ${theme.footerText}`}>
          <span>萤火班级 · 课堂专注活动界面</span>
          <span>结束后自动恢复大屏原状态</span>
        </footer>
      </div>
    );
  }

  // Mode 4: Fullscreen Today Board (Supports Standard 1920x1080 & Compact 1366x768 single-screen fit)
  const pinnedAnnouncements = announcements.filter((a) => a.is_pinned);
  const normalAnnouncements = announcements.filter((a) => !a.is_pinned);
  const featuredCountdown = countdowns.find((c) => c.is_featured) || countdowns[0] || null;
  const secondaryCountdowns = countdowns.filter((c) => c.id !== featuredCountdown?.id).slice(0, 2);

  const hasLeftColumn = cfg.show_announcements || cfg.show_assignments || cfg.show_rewards;
  const hasRightColumn = cfg.show_current_next || cfg.show_timetable || cfg.show_countdowns;

  return (
    <div
      data-theme={cfg.theme}
      data-layout={cfg.layout}
      className={`flex flex-col ${compact ? 'h-screen overflow-hidden p-3.5' : 'min-h-screen p-5 md:p-7'} ${theme.pageBg}`}
      style={{ fontSize: `${scale}rem` }}
    >
      {/* Header Bar */}
      <header
        className={`flex flex-wrap items-center justify-between gap-3 border-b ${
          compact ? 'pb-2.5' : 'pb-4'
        } ${theme.headerBorder}`}
      >
        <div className="flex items-center gap-3.5">
          <BrandLogo compact />
          <div>
            <div className="flex flex-wrap items-center gap-2.5">
              <h1
                className={`font-extrabold tracking-tight ${
                  compact ? 'text-2xl' : 'text-3xl md:text-4xl'
                } ${theme.titleText}`}
              >
                {class_info.name}
              </h1>
              <span className="rounded-full bg-amber-100 px-3 py-0.5 text-sm font-bold text-amber-900">
                {schedule.phase_label}
              </span>
              <span className="rounded-full bg-stone-200/80 px-2.5 py-0.5 text-xs font-bold text-stone-700">
                第 {schedule.week_number} 周 · {schedule.week_parity_label}
              </span>
              {dndActive && (
                <span className="inline-flex items-center gap-1 rounded-full bg-slate-800 px-2.5 py-0.5 text-xs font-semibold text-amber-200">
                  <Moon className="h-3.5 w-3.5" />
                  本节免打扰
                </span>
              )}
              {autoRestoreRemainingSec !== null && (
                <span className="rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-semibold text-emerald-900">
                  自动提醒中 · {autoRestoreRemainingSec}s 后恢复
                </span>
              )}
            </div>
            {cfg.show_motto && (
              <p className={`mt-0.5 ${compact ? 'text-xs' : 'text-base'} ${theme.subText}`}>
                {class_info.motto}
              </p>
            )}
          </div>
        </div>

        <div className="text-right">
          <div
            className={`font-mono leading-none font-black tracking-tight ${
              compact ? 'text-3xl' : 'text-4xl md:text-5xl'
            } ${theme.titleText}`}
          >
            {clock.hm}
            <span className={`ml-1 font-semibold text-amber-500 ${compact ? 'text-lg' : 'text-2xl'}`}>
              {clock.sec}
            </span>
          </div>
          <div className={`mt-0.5 font-medium ${compact ? 'text-xs' : 'text-base'} ${theme.subText}`}>
            {clock.dateStr} · {schedule.weekday_label}
          </div>
        </div>
      </header>

      {/* Active TTS or Spotlight Notification Banner */}
      {(screen_state.tts_speaking || spotlightAnn) && (
        <div
          className={`flex flex-wrap items-center justify-between gap-2 rounded-2xl border-2 border-amber-400 bg-amber-50 px-4 text-amber-950 shadow-sm ${
            compact ? 'mt-2 py-2' : 'mt-4 py-3.5'
          }`}
        >
          <div className="flex items-center gap-2.5">
            <Megaphone className="h-5 w-5 shrink-0 text-amber-700" />
            <div>
              <div className="text-base font-bold">
                {spotlightAnn ? `置顶投屏通知：${spotlightAnn.title}` : '班级小喇叭播报中'}
              </div>
              <div className="text-sm text-amber-900">
                {spotlightAnn ? spotlightAnn.content : screen_state.tts_current_text}
              </div>
            </div>
          </div>
          {screen_state.tts_speaking && (
            <span className="inline-flex items-center gap-1 rounded-full bg-amber-600 px-3 py-0.5 text-xs font-semibold text-white">
              <Volume2 className="h-3.5 w-3.5 animate-pulse" />
              正在播报
            </span>
          )}
        </div>
      )}

      {/* Main Responsive Grid */}
      <main
        className={`grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-12 ${
          compact ? 'mt-3 gap-3' : 'mt-5 gap-5'
        }`}
      >
        {/* Left Column */}
        {hasLeftColumn && (
          <section
            className={`flex min-h-0 flex-col ${compact ? 'gap-3' : 'gap-5'} ${
              hasRightColumn ? 'lg:col-span-7' : 'lg:col-span-12'
            }`}
          >
            {/* Class Announcements */}
            {cfg.show_announcements && (
              <div className={`rounded-3xl ${compact ? 'p-3.5' : 'p-6'} ${theme.card}`}>
                <div className="flex items-center justify-between">
                  <h2 className={`flex items-center gap-2 font-bold ${compact ? 'text-base' : 'text-xl'} ${theme.titleText}`}>
                    <Bell className={`${compact ? 'h-4 w-4' : 'h-6 w-6'} text-amber-500`} />
                    班级通知
                  </h2>
                  <span className={`text-xs ${theme.subText}`}>请同学们认真阅读</span>
                </div>
                <div className={`${compact ? 'mt-2 space-y-2' : 'mt-4 space-y-3'}`}>
                  {pinnedAnnouncements.length === 0 && normalAnnouncements.length === 0 && (
                    <p className={`text-sm ${theme.subText}`}>今日暂无新通知。</p>
                  )}
                  {pinnedAnnouncements.slice(0, compact ? 1 : 3).map((ann) => (
                    <div key={ann.id} className={`rounded-2xl ${compact ? 'p-2.5' : 'p-4'} ${theme.pinnedCard}`}>
                      <div className="flex items-center gap-2">
                        <span className="rounded-md bg-amber-600 px-2 py-0.5 text-xs font-bold text-white">
                          置顶
                        </span>
                        <h3 className={`font-bold ${compact ? 'text-base' : 'text-xl'}`}>{ann.title}</h3>
                      </div>
                      <p className={`${compact ? 'mt-1 text-sm leading-snug' : 'mt-2 text-lg leading-relaxed'} opacity-90`}>
                        {ann.content}
                      </p>
                    </div>
                  ))}
                  {normalAnnouncements.slice(0, compact ? 1 : 2).map((ann) => (
                    <div key={ann.id} className={`rounded-2xl ${compact ? 'p-2.5' : 'p-4'} ${theme.innerCard}`}>
                      <h3 className={`font-bold ${compact ? 'text-sm' : 'text-lg'}`}>{ann.title}</h3>
                      <p className={`mt-0.5 ${compact ? 'text-xs' : 'text-base'} opacity-80`}>{ann.content}</p>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {/* Today's Assignments (Strictly Requirements Only — NEVER shows missing student names!) */}
            {cfg.show_assignments && (
              <div className={`flex-1 rounded-3xl ${compact ? 'p-3.5' : 'p-6'} ${theme.card}`}>
                <div className="flex items-center justify-between">
                  <h2 className={`flex items-center gap-2 font-bold ${compact ? 'text-base' : 'text-xl'} ${theme.titleText}`}>
                    <BookOpen className={`${compact ? 'h-4 w-4' : 'h-6 w-6'} text-teal-500`} />
                    今日作业
                  </h2>
                  <span className={`text-xs ${theme.subText}`}>按时认真完成，保持书写工整</span>
                </div>
                <div className={`${compact ? 'mt-2 space-y-2' : 'mt-4 space-y-3'}`}>
                  {assignments.slice(0, compact ? 3 : 6).map((asg) => (
                    <div
                      key={asg.id}
                      className={`flex flex-col gap-1 rounded-2xl ${compact ? 'px-3 py-2' : 'p-4'} ${theme.innerCard}`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <span className="rounded-lg bg-teal-100 px-2 py-0.5 text-xs font-bold text-teal-900">
                            {asg.subject_name}
                          </span>
                          <span className={`font-bold ${compact ? 'text-sm' : 'text-lg'}`}>{asg.title}</span>
                        </div>
                        <span className={`shrink-0 text-xs font-medium ${theme.subText}`}>
                          截止：{asg.due_at}
                        </span>
                      </div>
                      <p className={`${compact ? 'text-xs leading-snug' : 'text-base leading-relaxed'} opacity-80`}>
                        {asg.description}
                      </p>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {/* Positive Praise Highlights (No personal ranking, positive only) */}
            {cfg.show_rewards && (
              <div className={`rounded-3xl ${compact ? 'p-3' : 'p-5'} ${theme.card}`}>
                <div className="flex items-center justify-between">
                  <h2 className={`flex items-center gap-2 font-bold ${compact ? 'text-sm' : 'text-lg'} ${theme.titleText}`}>
                    <Flower2 className="h-4 w-4 text-rose-500" />
                    近期表扬与小组成果
                  </h2>
                  <span className="inline-flex items-center gap-1 rounded-full bg-rose-100/80 px-2.5 py-0.5 text-xs font-bold text-rose-700">
                    <Sparkles className="h-3.5 w-3.5" />
                    班级累计红花 {dashboard.weekly_flower_total} 朵
                  </span>
                </div>
                <div className={`grid grid-cols-1 gap-2 sm:grid-cols-2 ${compact ? 'mt-2' : 'mt-3'}`}>
                  {recent_rewards.slice(0, compact ? 2 : 4).map((rew) => (
                    <div
                      key={rew.id}
                      className={`flex items-start gap-2 rounded-2xl px-3 py-2 ${
                        cfg.theme === 'evening_dark' ? 'bg-rose-500/15 text-rose-100' : 'bg-rose-50/70'
                      }`}
                    >
                      <span className="text-base">🌸</span>
                      <div className="min-w-0">
                        <div className={`${compact ? 'text-xs' : 'text-base'} font-bold`}>
                          {rew.target_name}{' '}
                          <span className="text-rose-500">+{rew.points}</span>
                        </div>
                        <div className="truncate text-xs opacity-75">{rew.reason}</div>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </section>
        )}

        {/* Right Column */}
        {hasRightColumn && (
          <section
            className={`flex min-h-0 flex-col ${compact ? 'gap-3' : 'gap-5'} ${
              hasLeftColumn ? 'lg:col-span-5' : 'lg:col-span-12'
            }`}
          >
            {/* Current & Next Class Spotlight */}
            {cfg.show_current_next && (
              <div className={`rounded-3xl ${compact ? 'p-3.5' : 'p-6'} ${theme.spotCard}`}>
                <div className={`grid grid-cols-2 ${compact ? 'gap-2.5' : 'gap-4'}`}>
                  <div className={`rounded-2xl bg-white/10 ${compact ? 'p-2.5' : 'p-4'}`}>
                    <div className="text-xs font-medium text-amber-300">当前时段</div>
                    <div className={`mt-0.5 font-extrabold ${compact ? 'text-xl' : 'text-3xl'}`}>
                      {schedule.current_period ? schedule.current_period.subject_name : schedule.phase_label}
                    </div>
                    <div className="mt-0.5 text-xs text-stone-300">
                      {schedule.current_period
                        ? `${schedule.current_period.slot_name} ${schedule.current_period.start_time}-${schedule.current_period.end_time}`
                        : schedule.holiday_note || '调整状态，准备下一时段'}
                    </div>
                  </div>
                  <div className={`rounded-2xl bg-white/10 ${compact ? 'p-2.5' : 'p-4'}`}>
                    <div className="text-xs font-medium text-teal-300">下一节课程</div>
                    <div className={`mt-0.5 font-extrabold ${compact ? 'text-xl' : 'text-3xl'}`}>
                      {schedule.next_period ? schedule.next_period.subject_name : '今日课程已结束'}
                    </div>
                    <div className="mt-0.5 text-xs text-stone-300">
                      {schedule.next_period
                        ? `${schedule.next_period.start_time} 开始${
                            schedule.minutes_until_next !== null ? ` · 还有 ${schedule.minutes_until_next} 分钟` : ''
                          }`
                        : '注意安全，有序放学'}
                    </div>
                  </div>
                </div>
                {(schedule.next_period?.prep_note || schedule.current_period?.prep_note) && (
                  <div
                    className={`rounded-xl bg-amber-500/20 px-3 font-medium text-amber-100 ${
                      compact ? 'mt-2 py-1.5 text-xs' : 'mt-4 py-2.5 text-base'
                    }`}
                  >
                    课前准备：{schedule.next_period?.prep_note || schedule.current_period?.prep_note}
                  </div>
                )}
              </div>
            )}

            {/* Today's Timetable */}
            {cfg.show_timetable && (
              <div className={`flex-1 rounded-3xl ${compact ? 'p-3.5' : 'p-6'} ${theme.card}`}>
                <div className="flex items-center justify-between">
                  <h2 className={`flex items-center gap-2 font-bold ${compact ? 'text-base' : 'text-xl'} ${theme.titleText}`}>
                    <Calendar className={`${compact ? 'h-4 w-4' : 'h-6 w-6'} text-amber-500`} />
                    今日课程表
                  </h2>
                  <span className={`text-xs ${theme.subText}`}>{schedule.weekday_label}</span>
                </div>
                <div className={`${compact ? 'mt-2 grid grid-cols-2 gap-1.5' : 'mt-4 space-y-2'}`}>
                  {schedule.today_periods.length === 0 ? (
                    <div className={`col-span-2 rounded-2xl p-5 text-center text-sm ${theme.innerCard}`}>
                      {schedule.holiday_note
                        ? `🎉 ${schedule.holiday_note}`
                        : '今日为周末或无常规排课日，祝同学们假期愉快！'}
                    </div>
                  ) : (
                    schedule.today_periods.map((p) => {
                      const isCurrent = p.status === 'current';
                      const isPast = p.status === 'past';
                      return (
                        <div
                          key={p.time_slot_id}
                          className={`flex items-center justify-between rounded-2xl transition ${
                            compact ? 'px-2.5 py-1.5' : 'px-4 py-3'
                          } ${
                            isCurrent
                              ? 'border-2 border-amber-500 bg-amber-500/15 shadow-sm'
                              : isPast
                                ? `${theme.innerCard} opacity-55`
                                : theme.innerCard
                          }`}
                        >
                          <div className="flex items-center gap-2">
                            <span
                              className={`flex items-center justify-center rounded-xl font-bold text-white ${
                                compact ? 'h-7 w-7 text-xs' : 'h-9 w-9 text-base'
                              }`}
                              style={{ backgroundColor: p.color }}
                            >
                              {p.short_name}
                            </span>
                            <div>
                              <div className={`font-bold ${compact ? 'text-sm' : 'text-lg'}`}>
                                {p.subject_name}
                                {p.is_overridden && (
                                  <span className="ml-1 rounded bg-amber-600 px-1 py-0.5 text-[10px] font-bold text-white">
                                    调
                                  </span>
                                )}
                              </div>
                              <div className={`text-[11px] ${theme.subText}`}>
                                {p.slot_name} {compact ? p.start_time : ''}
                              </div>
                            </div>
                          </div>
                          {!compact && (
                            <div className="font-mono text-base font-semibold opacity-80">
                              {p.start_time} - {p.end_time}
                            </div>
                          )}
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            )}

            {/* Featured Countdown (+ secondary chips) */}
            {cfg.show_countdowns && featuredCountdown && (
              <div
                className={`rounded-3xl border-l-8 ${compact ? 'p-3' : 'p-5'} ${theme.card}`}
                style={{ borderLeftColor: featuredCountdown.color }}
              >
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-xs font-semibold text-amber-600">班级倒数日</div>
                    <div className={`font-bold ${compact ? 'text-base' : 'mt-1 text-xl'} ${theme.titleText}`}>
                      {featuredCountdown.title}
                    </div>
                    <div className={`text-xs ${theme.subText}`}>目标日期：{featuredCountdown.target_date}</div>
                  </div>
                  <div className="text-right">
                    <span
                      className={`font-mono font-black ${compact ? 'text-4xl' : 'text-5xl'}`}
                      style={{ color: featuredCountdown.color }}
                    >
                      {daysRemaining(featuredCountdown.target_date)}
                    </span>
                    <span className={`ml-1 text-sm font-bold ${theme.subText}`}>天</span>
                  </div>
                </div>
                {secondaryCountdowns.length > 0 && (
                  <div className="mt-2 flex flex-wrap gap-2 border-t border-stone-200/40 pt-2 text-xs">
                    {secondaryCountdowns.map((c) => (
                      <span key={c.id} className={`rounded-lg px-2 py-0.5 font-medium ${theme.innerCard}`}>
                        {c.title} · <strong>{daysRemaining(c.target_date)}天</strong>
                      </span>
                    ))}
                  </div>
                )}
              </div>
            )}
          </section>
        )}
      </main>

      <footer className={`flex items-center justify-between text-xs ${compact ? 'mt-2' : 'mt-4'} ${theme.footerText}`}>
        <span>Firefly Class 萤火班级 V0.1 · 本地离线运行</span>
        <span>
          实时同步：{connection === 'connected' ? '在线' : connection} · 班级成员 {dashboard.student_count} 人
        </span>
      </footer>
    </div>
  );
}
