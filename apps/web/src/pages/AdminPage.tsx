import { useEffect, useMemo, useState } from 'react';
import {
  Activity,
  Bell,
  BookOpen,
  Calendar,
  CalendarClock,
  Database,
  Edit3,
  ExternalLink,
  Eye,
  EyeOff,
  Flower2,
  LayoutDashboard,
  LayoutPanelTop,
  Megaphone,
  Monitor,
  Moon,
  Pin,
  Play,
  QrCode,
  RefreshCw,
  Shield,
  Square,
  Trash2,
  Users,
  Zap,
} from 'lucide-react';
import { api } from '../api';
import { BrandLogo, QrCodeSvg } from '../components/BrandLogo';
import { CountdownManager } from '../components/admin/CountdownManager';
import { DisplaySettingsManager } from '../components/admin/DisplaySettingsManager';
import { HomeworkManager } from '../components/admin/HomeworkManager';
import { RewardManager } from '../components/admin/RewardManager';
import { RosterManager } from '../components/admin/RosterManager';
import { TimetableManager } from '../components/admin/TimetableManager';
import { useClassroomSync } from '../hooks/useClassroomSync';
import type {
  Announcement,
  AutomationRule,
  CommandResult,
  DiagnosticsResponse,
  GroupInfo,
  SecurityStatus,
  StudentInfo,
} from '../types';

type AdminTab =
  | 'overview'
  | 'rewards'
  | 'homework'
  | 'announcements'
  | 'timetable'
  | 'students'
  | 'countdowns'
  | 'display'
  | 'automation'
  | 'security'
  | 'diagnostics';

export function AdminPage() {
  const { dashboard, connection, errorMessage, refresh } = useClassroomSync();
  const [tab, setTab] = useState<AdminTab>('overview');
  const [announcements, setAnnouncements] = useState<Announcement[]>([]);
  const [students, setStudents] = useState<StudentInfo[]>([]);
  const [groups, setGroups] = useState<GroupInfo[]>([]);
  const [rules, setRules] = useState<AutomationRule[]>([]);
  const [security, setSecurity] = useState<SecurityStatus | null>(null);
  const [diag, setDiag] = useState<DiagnosticsResponse | null>(null);
  const [lastResult, setLastResult] = useState<CommandResult | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  // Announcement full-lifecycle form
  const [editAnnId, setEditAnnId] = useState<string | null>(null);
  const [annTitle, setAnnTitle] = useState('');
  const [annContent, setAnnContent] = useState('');
  const [annPinned, setAnnPinned] = useState(true);
  const [annStartsAt, setAnnStartsAt] = useState('');
  const [annExpiresAt, setAnnExpiresAt] = useState('');
  const [annFilter, setAnnFilter] = useState<'all' | 'published' | 'draft' | 'recalled'>('all');

  const [speakText, setSpeakText] = useState('同学们好，现在进入课前准备时间，请拿出语文课本和练习本。');

  async function loadTeacherData() {
    try {
      const [anns, stus, grps, rls, sec, dg] = await Promise.all([
        api.getAnnouncements(),
        api.getStudents(),
        api.getGroups(),
        api.getAutomationRules(),
        api.getSecurityStatus(),
        api.getDiagnostics(),
      ]);
      setAnnouncements(anns);
      setStudents(stus);
      setGroups(grps);
      setRules(rls);
      setSecurity(sec);
      setDiag(dg);
    } catch {
      // handled by sync banner
    }
  }

  async function refreshAll() {
    await refresh();
    await loadTeacherData();
  }

  useEffect(() => {
    if (dashboard) {
      loadTeacherData();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dashboard?.class_info.id, tab]);

  async function runCmd(action: Record<string, unknown>) {
    setToast(null);
    try {
      const res = await api.sendCommand(action);
      setLastResult(res);
      loadTeacherData();
    } catch (e) {
      setToast(e instanceof Error ? e.message : '指令执行失败');
    }
  }

  function resetAnnForm() {
    setEditAnnId(null);
    setAnnTitle('');
    setAnnContent('');
    setAnnPinned(true);
    setAnnStartsAt('');
    setAnnExpiresAt('');
  }

  function startEditAnn(a: Announcement) {
    setEditAnnId(a.id);
    setAnnTitle(a.title);
    setAnnContent(a.content);
    setAnnPinned(a.is_pinned);
    setAnnStartsAt(a.starts_at ?? '');
    setAnnExpiresAt(a.expires_at ?? '');
  }

  async function handleSaveAnnouncement(status: 'draft' | 'published') {
    if (!annTitle.trim() || !annContent.trim()) {
      setToast('请填写通知标题与正文');
      return;
    }
    try {
      if (editAnnId) {
        await api.updateAnnouncement(editAnnId, {
          title: annTitle,
          content: annContent,
          status,
          is_pinned: annPinned,
          starts_at: annStartsAt.trim() || null,
          expires_at: annExpiresAt.trim() || null,
        });
        setToast(
          status === 'draft'
            ? '通知已更新并保存为草稿（不打扰当前大屏）'
            : '通知已更新并发布（如需抢占大屏请点击「立即上屏」）',
        );
      } else {
        await api.createAnnouncement({
          title: annTitle,
          content: annContent,
          status,
          is_pinned: annPinned,
          starts_at: annStartsAt.trim() || null,
          expires_at: annExpiresAt.trim() || null,
        });
        setToast(
          status === 'draft'
            ? '已保存为草稿（不会影响当前教室大屏）'
            : '通知已保存并发布到通知列表（如需抢占大屏请另行点击「立即上屏」）',
        );
      }
      resetAnnForm();
      await refreshAll();
    } catch (e) {
      setToast(e instanceof Error ? e.message : '保存失败');
    }
  }

  const filteredAnnouncements = useMemo(() => {
    if (annFilter === 'all') return announcements;
    return announcements.filter((a) => a.status === annFilter);
  }, [announcements, annFilter]);

  async function handleToggleRemote(enabled: boolean) {
    try {
      await api.setRemoteAccess(enabled);
      await loadTeacherData();
      setToast(enabled ? '已开启局域网远程访问，请生成二维码绑定教师手机' : '已关闭远程访问，仅允许本机访问');
    } catch (e) {
      setToast(e instanceof Error ? e.message : '切换失败（需在教室本机操作）');
    }
  }

  async function handleGenerateQr() {
    try {
      await api.generatePairingCode();
      await loadTeacherData();
      setToast('已生成 5 分钟有效的一次性配对码与二维码');
    } catch (e) {
      setToast(e instanceof Error ? e.message : '生成失败');
    }
  }

  async function handleBackup() {
    try {
      const res = await api.createBackup();
      setToast(`数据库一致性快照备份成功：${res.path}（${(res.bytes / 1024).toFixed(1)} KB）`);
    } catch (e) {
      setToast(e instanceof Error ? e.message : '备份失败');
    }
  }

  if (!dashboard) {
    return (
      <div className="flex min-h-screen flex-col items-center justify-center p-8 text-center">
        <BrandLogo />
        <p className="mt-4 text-lg font-semibold text-stone-700">
          {errorMessage || '正在连接教室本地管理后台...'}
        </p>
        <p className="mt-1 text-sm text-stone-500">连接状态：{connection}</p>
      </div>
    );
  }

  const activeStudentsCount = students.length
    ? students.filter((s) => s.active).length
    : dashboard.student_count;

  const navItems: { id: AdminTab; label: string; icon: typeof LayoutDashboard }[] = [
    { id: 'overview', label: '大屏总控', icon: LayoutDashboard },
    { id: 'rewards', label: '红花榜与正向激励', icon: Flower2 },
    { id: 'homework', label: '作业发布与五态登记', icon: BookOpen },
    { id: 'students', label: `学生名单与小组 (${activeStudentsCount}人)`, icon: Users },
    { id: 'timetable', label: '课程表与作息调课', icon: Calendar },
    { id: 'announcements', label: '班级通知管理', icon: Bell },
    { id: 'countdowns', label: '多倒数日管理', icon: CalendarClock },
    { id: 'display', label: '大屏外观与显示器', icon: Monitor },
    { id: 'automation', label: '自动化与全屏避让', icon: Zap },
    { id: 'security', label: '手机配对与网络安全', icon: Shield },
    { id: 'diagnostics', label: '语音诊断、备份与日志', icon: Activity },
  ];

  const modeLabels: Record<string, string> = {
    today_board: '全屏今日看板',
    floating_bar: '桌面课表浮条',
    activity: '独立课堂活动',
    hidden: '已收起至托盘',
  };

  return (
    <div className="flex min-h-screen bg-[#f7f3ea]">
      {/* Left Sidebar */}
      <aside className="flex w-64 shrink-0 flex-col border-r border-[#e5decb] bg-[#fffdf8] p-4">
        <BrandLogo />
        <div className="mt-3 rounded-xl bg-amber-50 px-3 py-2 text-xs text-amber-900">
          <div className="font-bold">{dashboard.class_info.name} · 教师后台</div>
          <div className="mt-0.5 text-amber-700">
            第 {dashboard.schedule.week_number} 周（{dashboard.schedule.week_parity_label}）·{' '}
            {connection === 'connected' ? '在线' : connection}
          </div>
        </div>

        <nav className="mt-4 flex-1 space-y-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setTab(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-left text-sm font-semibold transition ${
                  active
                    ? 'bg-amber-600 text-white shadow-sm'
                    : 'text-stone-700 hover:bg-amber-50 hover:text-stone-900'
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="mt-3 space-y-1.5 border-t border-stone-200 pt-3 text-xs">
          <a
            href="/screen"
            target="_blank"
            rel="noreferrer"
            className="flex items-center justify-between rounded-xl border border-stone-200 bg-white px-3 py-2 font-semibold text-stone-700 hover:border-amber-400"
          >
            <span>打开学生大屏预览</span>
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
          <a
            href="/mobile"
            target="_blank"
            rel="noreferrer"
            className="flex items-center justify-between rounded-xl border border-stone-200 bg-white px-3 py-2 font-semibold text-stone-700 hover:border-amber-400"
          >
            <span>打开手机遥控端预览</span>
            <ExternalLink className="h-3.5 w-3.5" />
          </a>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 overflow-y-auto p-6 md:p-7">
        {/* Top Feedback Bar */}
        {(toast || lastResult) && (
          <div className="mb-4 space-y-2">
            {toast && (
              <div className="rounded-2xl border border-teal-200 bg-teal-50 px-4 py-2.5 text-sm font-medium text-teal-900">
                {toast}
              </div>
            )}
            {lastResult && (
              <div
                className={`rounded-2xl border px-4 py-2.5 text-sm ${
                  lastResult.status === 'applied'
                    ? 'border-emerald-200 bg-emerald-50 text-emerald-900'
                    : lastResult.status === 'deferred_by_fullscreen' ||
                        lastResult.status === 'deferred_by_dnd'
                      ? 'border-amber-300 bg-amber-50 text-amber-950'
                      : 'border-rose-200 bg-rose-50 text-rose-900'
                }`}
              >
                <span className="font-bold">最新指令状态 [{lastResult.status}]：</span>
                {lastResult.message}
              </div>
            )}
          </div>
        )}

        {/* TAB 1: Overview */}
        {tab === 'overview' && (
          <div className="space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-2xl font-extrabold text-stone-900">教室大屏实时总控</h1>
                <p className="text-sm text-stone-500">
                  所有指令由本地服务端确认执行后返回真实状态；学生大屏与教师后台严格分离。
                </p>
              </div>
              <button
                onClick={refreshAll}
                className="inline-flex items-center gap-1.5 rounded-xl border border-stone-200 bg-white px-3.5 py-2 text-sm font-semibold text-stone-700"
              >
                <RefreshCw className="h-4 w-4" />
                刷新
              </button>
            </div>

            <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
              <div className="rounded-3xl bg-[#242a2e] p-5 text-white">
                <div className="text-xs text-stone-400">当前大屏模式</div>
                <div className="mt-1 text-2xl font-extrabold text-amber-300">
                  {modeLabels[dashboard.screen_state.mode]}
                </div>
                <div className="mt-3 space-y-1 text-xs text-stone-300">
                  <div>
                    作息状态：{dashboard.schedule.phase_label}（第 {dashboard.schedule.week_number} 周 ·{' '}
                    {dashboard.schedule.week_parity_label}）
                  </div>
                  <div>
                    主题/布局：{dashboard.screen_state.display_config.theme} /{' '}
                    {dashboard.screen_state.display_config.layout === 'compact' ? '1366×768 紧凑' : '标准'}
                  </div>
                  <div>
                    全屏避让：
                    {dashboard.screen_state.simulated_fullscreen_app
                      ? `模拟全屏中 (${dashboard.screen_state.simulated_fullscreen_app})`
                      : dashboard.screen_state.fullscreen_detected
                        ? `检测到全屏 (${dashboard.screen_state.foreground_app_name || '未知'})`
                        : '正常（无全屏授课遮挡）'}
                  </div>
                </div>
              </div>

              <div className="firefly-card rounded-3xl p-5 lg:col-span-2">
                <div className="text-sm font-bold text-stone-900">大屏快捷控制</div>
                <div className="mt-3 grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                  <button
                    onClick={() => runCmd({ type: 'show_today_board', force: true })}
                    className="flex flex-col items-center gap-1.5 rounded-2xl bg-amber-600 p-3.5 text-sm font-bold text-white"
                  >
                    <Eye className="h-5 w-5" />
                    立即上屏
                  </button>
                  <button
                    onClick={() => runCmd({ type: 'show_floating_bar' })}
                    className="flex flex-col items-center gap-1.5 rounded-2xl bg-teal-600 p-3.5 text-sm font-bold text-white"
                  >
                    <LayoutPanelTop className="h-5 w-5" />
                    课表浮条
                  </button>
                  <button
                    onClick={() => runCmd({ type: 'hide_screen' })}
                    className="flex flex-col items-center gap-1.5 rounded-2xl bg-stone-800 p-3.5 text-sm font-bold text-white"
                  >
                    <EyeOff className="h-5 w-5" />
                    收起隐藏
                  </button>
                  <button
                    onClick={() =>
                      dashboard.screen_state.dnd_until
                        ? runCmd({ type: 'clear_dnd' })
                        : runCmd({ type: 'set_dnd', minutes: 40, reason: '本节授课免打扰' })
                    }
                    className="flex flex-col items-center gap-1.5 rounded-2xl border border-stone-300 bg-white p-3.5 text-sm font-bold text-stone-800"
                  >
                    <Moon className="h-5 w-5" />
                    {dashboard.screen_state.dnd_until ? '关闭免打扰' : '本节免打扰'}
                  </button>
                </div>
              </div>
            </div>

            <div className="firefly-card rounded-3xl p-5">
              <div className="flex items-center justify-between">
                <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
                  <Megaphone className="h-5 w-5 text-amber-600" />
                  班级小喇叭（离线中文语音）
                </h2>
                <span className="text-xs text-stone-500">支持随时停止，不自动播报未经确认的消息</span>
              </div>
              <div className="mt-3 flex flex-col gap-3 sm:flex-row">
                <input
                  value={speakText}
                  onChange={(e) => setSpeakText(e.target.value)}
                  className="flex-1 rounded-xl border border-stone-300 bg-white px-4 py-2.5 text-sm"
                />
                <div className="flex gap-2">
                  <button
                    onClick={() => runCmd({ type: 'speak_text', text: speakText, rate: 1.0, volume: 1.0 })}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-4 py-2.5 text-sm font-bold text-white"
                  >
                    <Play className="h-4 w-4" />
                    立即播报
                  </button>
                  <button
                    onClick={() => runCmd({ type: 'stop_speaking' })}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-rose-600 px-4 py-2.5 text-sm font-bold text-white"
                  >
                    <Square className="h-4 w-4" />
                    停止播报
                  </button>
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <div className="firefly-card rounded-3xl p-5">
                <div className="flex items-center justify-between">
                  <h2 className="text-base font-bold text-stone-900">
                    今日课程表（{dashboard.schedule.date} {dashboard.schedule.weekday_label}）
                  </h2>
                  <button
                    onClick={() => setTab('timetable')}
                    className="text-xs font-bold text-amber-700 hover:underline"
                  >
                    编辑课表与调课 →
                  </button>
                </div>
                <div className="mt-3 space-y-2">
                  {dashboard.schedule.today_periods.length === 0 ? (
                    <div className="rounded-xl bg-stone-50 p-4 text-xs text-stone-500">
                      {dashboard.schedule.holiday_note || '今日无排课'}
                    </div>
                  ) : (
                    dashboard.schedule.today_periods.map((p) => (
                      <div
                        key={p.time_slot_id}
                        className="flex items-center justify-between rounded-xl bg-stone-50 px-3.5 py-2 text-sm"
                      >
                        <div>
                          <span className="font-bold text-stone-900">
                            {p.slot_name} · {p.subject_name}
                          </span>
                          {p.is_overridden && (
                            <span className="ml-1.5 rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-bold text-amber-800">
                              临时调课
                            </span>
                          )}
                          <span className="ml-2 text-xs text-stone-500">{p.prep_note}</span>
                        </div>
                        <span className="font-mono text-xs text-stone-600">
                          {p.start_time}-{p.end_time}
                        </span>
                      </div>
                    ))
                  )}
                </div>
              </div>

              <div className="firefly-card rounded-3xl p-5">
                <div className="flex items-center justify-between">
                  <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
                    <BookOpen className="h-4 w-4 text-teal-600" />
                    今日作业收交统计（仅教师后台可见）
                  </h2>
                  <button
                    onClick={() => setTab('homework')}
                    className="text-xs font-bold text-teal-700 hover:underline"
                  >
                    进入五态登记 →
                  </button>
                </div>
                <div className="mt-3 space-y-2.5">
                  {dashboard.assignments.map((a) => (
                    <div key={a.id} className="rounded-xl bg-stone-50 p-3 text-sm">
                      <div className="flex items-center justify-between font-bold text-stone-900">
                        <span>
                          [{a.subject_name}] {a.title}
                        </span>
                        <span className="rounded-full bg-teal-100 px-2.5 py-0.5 font-mono text-xs text-teal-800">
                          已交 {a.submitted_count + a.makeup_count}/{a.total_students}
                        </span>
                      </div>
                      <p className="mt-1 text-xs text-stone-600">{a.description}</p>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* TAB 2: Rewards Full Module (Phase 2) */}
        {tab === 'rewards' && (
          <RewardManager
            students={students}
            groups={groups}
            onRefresh={refreshAll}
            onToast={setToast}
          />
        )}

        {/* TAB 3: Homework 5-State Check-in Full Module (Phase 2) */}
        {tab === 'homework' && (
          <HomeworkManager
            students={students}
            groups={groups}
            onRefresh={refreshAll}
            onToast={setToast}
          />
        )}

        {/* TAB 4: Roster & Groups (Phase 1 Full Module) */}
        {tab === 'students' && (
          <RosterManager
            classInfo={dashboard.class_info}
            students={students}
            groups={groups}
            onRefresh={refreshAll}
            onToast={setToast}
          />
        )}

        {/* TAB 3: Timetable, Slots, Parity, Overrides & IO (Phase 1 Full Module) */}
        {tab === 'timetable' && (
          <TimetableManager
            schedule={dashboard.schedule}
            onRefresh={refreshAll}
            onToast={setToast}
          />
        )}

        {/* TAB 4: Announcements Full Lifecycle */}
        {tab === 'announcements' && (
          <div className="space-y-5">
            <div>
              <h1 className="text-2xl font-extrabold text-stone-900">班级通知管理（全生命周期）</h1>
              <p className="text-sm text-stone-500">
                支持新增、编辑、删除、置顶、定时生效/到期自动下线、草稿、发布与撤回；严格分离「保存」与「立即上屏」。
              </p>
            </div>

            <div className="firefly-card rounded-3xl p-5">
              <div className="flex items-center justify-between">
                <h2 className="text-base font-bold text-stone-900">
                  {editAnnId ? '编辑通知' : '新建通知'}
                </h2>
                {editAnnId && (
                  <button onClick={resetAnnForm} className="text-xs font-semibold text-stone-500 underline">
                    取消编辑
                  </button>
                )}
              </div>
              <div className="mt-3 space-y-3">
                <input
                  value={annTitle}
                  onChange={(e) => setAnnTitle(e.target.value)}
                  placeholder="通知标题，例如：下午大扫除分工安排"
                  className="w-full rounded-xl border border-stone-300 px-4 py-2.5 text-sm"
                />
                <textarea
                  rows={3}
                  value={annContent}
                  onChange={(e) => setAnnContent(e.target.value)}
                  placeholder="通知正文（建议简洁清晰，便于教室后排同学阅读）"
                  className="w-full rounded-xl border border-stone-300 px-4 py-2.5 text-sm"
                />
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="block text-xs font-semibold text-stone-500">生效时间（留空则立即生效）</label>
                    <input
                      type="datetime-local"
                      value={annStartsAt}
                      onChange={(e) => setAnnStartsAt(e.target.value)}
                      className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2 text-xs"
                    />
                  </div>
                  <div>
                    <label className="block text-xs font-semibold text-stone-500">到期时间（到期后大屏自动隐藏）</label>
                    <input
                      type="datetime-local"
                      value={annExpiresAt}
                      onChange={(e) => setAnnExpiresAt(e.target.value)}
                      className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2 text-xs"
                    />
                  </div>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <label className="inline-flex items-center gap-2 text-sm text-stone-700">
                    <input
                      type="checkbox"
                      checked={annPinned}
                      onChange={(e) => setAnnPinned(e.target.checked)}
                    />
                    置顶显示在通知区顶部
                  </label>
                  <div className="flex gap-2">
                    <button
                      onClick={() => handleSaveAnnouncement('draft')}
                      className="rounded-xl border border-stone-300 bg-white px-4 py-2 text-sm font-bold text-stone-700"
                    >
                      仅保存为草稿
                    </button>
                    <button
                      onClick={() => handleSaveAnnouncement('published')}
                      className="rounded-xl bg-amber-600 px-4 py-2 text-sm font-bold text-white"
                    >
                      {editAnnId ? '保存修改并发布' : '保存并发布到列表'}
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <div className="flex flex-wrap gap-2">
              {[
                { id: 'all', label: `全部 (${announcements.length})` },
                { id: 'published', label: `已发布 (${announcements.filter((a) => a.status === 'published').length})` },
                { id: 'draft', label: `草稿 (${announcements.filter((a) => a.status === 'draft').length})` },
                { id: 'recalled', label: `已撤回历史 (${announcements.filter((a) => a.status === 'recalled').length})` },
              ].map((f) => (
                <button
                  key={f.id}
                  onClick={() => setAnnFilter(f.id as typeof annFilter)}
                  className={`rounded-xl px-3 py-1.5 text-xs font-bold ${
                    annFilter === f.id ? 'bg-stone-900 text-white' : 'border border-stone-200 bg-white text-stone-600'
                  }`}
                >
                  {f.label}
                </button>
              ))}
            </div>

            <div className="space-y-3">
              {filteredAnnouncements.map((a) => (
                <div key={a.id} className="firefly-card flex flex-wrap items-start justify-between gap-4 rounded-2xl p-4">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`rounded-md px-2 py-0.5 text-xs font-bold ${
                          a.status === 'published'
                            ? 'bg-emerald-100 text-emerald-800'
                            : a.status === 'draft'
                              ? 'bg-stone-200 text-stone-700'
                              : 'bg-rose-100 text-rose-700'
                        }`}
                      >
                        {a.status === 'published' ? '已发布' : a.status === 'draft' ? '草稿' : '已撤回'}
                      </span>
                      {a.is_pinned && (
                        <span className="rounded-md bg-amber-100 px-2 py-0.5 text-xs font-bold text-amber-800">
                          置顶
                        </span>
                      )}
                      <h3 className="text-base font-bold text-stone-900">{a.title}</h3>
                    </div>
                    <p className="mt-1.5 text-sm text-stone-600">{a.content}</p>
                    {(a.starts_at || a.expires_at) && (
                      <div className="mt-1.5 text-xs text-stone-400">
                        有效窗口：{a.starts_at || '不限'} ~ {a.expires_at || '长期有效'}
                      </div>
                    )}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      onClick={() =>
                        runCmd({ type: 'spotlight_announcement', announcement_id: a.id, also_speak: false })
                      }
                      className="rounded-xl bg-amber-600 px-3 py-1.5 text-xs font-bold text-white"
                    >
                      立即上屏
                    </button>
                    <button
                      onClick={() =>
                        runCmd({ type: 'spotlight_announcement', announcement_id: a.id, also_speak: true })
                      }
                      className="rounded-xl bg-teal-600 px-3 py-1.5 text-xs font-bold text-white"
                    >
                      上屏并播报
                    </button>
                    <button
                      onClick={async () => {
                        await api.updateAnnouncement(a.id, { is_pinned: !a.is_pinned });
                        await refreshAll();
                      }}
                      title="切换置顶"
                      className="inline-flex items-center gap-1 rounded-xl border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold text-stone-700"
                    >
                      <Pin className="h-3.5 w-3.5" />
                      {a.is_pinned ? '取消置顶' : '置顶'}
                    </button>
                    <button
                      onClick={() => startEditAnn(a)}
                      className="inline-flex items-center gap-1 rounded-xl border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold text-stone-700"
                    >
                      <Edit3 className="h-3.5 w-3.5" />
                      编辑
                    </button>
                    {a.status === 'published' ? (
                      <button
                        onClick={async () => {
                          await api.updateAnnouncement(a.id, { status: 'recalled' });
                          await refreshAll();
                        }}
                        className="rounded-xl border border-stone-300 bg-white px-2.5 py-1.5 text-xs font-semibold text-stone-600"
                      >
                        撤回
                      </button>
                    ) : (
                      <button
                        onClick={async () => {
                          await api.updateAnnouncement(a.id, { status: 'published' });
                          await refreshAll();
                        }}
                        className="rounded-xl bg-emerald-50 px-2.5 py-1.5 text-xs font-bold text-emerald-700"
                      >
                        重新发布
                      </button>
                    )}
                    <button
                      onClick={async () => {
                        await api.deleteAnnouncement(a.id);
                        setToast(`已删除通知「${a.title}」`);
                        await refreshAll();
                      }}
                      className="rounded-xl bg-rose-50 px-2.5 py-1.5 text-rose-700"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* TAB 5: Countdowns (Phase 1 Full Module) */}
        {tab === 'countdowns' && <CountdownManager onRefresh={refreshAll} onToast={setToast} />}

        {/* TAB 6: Display Settings & Monitors (Phase 1 Full Module) */}
        {tab === 'display' && (
          <DisplaySettingsManager
            initialConfig={dashboard.screen_state.display_config}
            onRefresh={refreshAll}
            onToast={setToast}
          />
        )}

        {/* TAB 7: Automation Rules & Fullscreen Avoidance */}
        {tab === 'automation' && (
          <div className="space-y-5">
            <div>
              <h1 className="text-2xl font-extrabold text-stone-900">自动化弹出与全屏避让原型</h1>
              <p className="text-sm text-stone-500">
                支持按作息自动弹出、持续指定秒数后自动恢复原状态；检测到全屏授课应用（希沃白板 / PowerPoint）时默认避让。
              </p>
            </div>

            <div className="firefly-card rounded-3xl border-l-4 border-l-amber-500 p-5">
              <h2 className="text-base font-bold text-stone-900">全屏授课避让验证（希沃白板 / PowerPoint）</h2>
              <p className="mt-1 text-xs text-stone-600">
                当前前台检测来源：{diag?.fullscreen.detection_source || '检测中'}（当前系统前台：
                {dashboard.screen_state.foreground_app_name || '无'}）。
              </p>
              <div className="mt-3 flex flex-wrap gap-2">
                <button
                  onClick={() =>
                    runCmd({ type: 'set_simulated_fullscreen', app_name: '希沃白板 EasiNote5 (全屏授课模拟)' })
                  }
                  className="rounded-xl bg-amber-600 px-3.5 py-2 text-xs font-bold text-white"
                >
                  模拟：希沃白板全屏授课
                </button>
                <button
                  onClick={() =>
                    runCmd({ type: 'set_simulated_fullscreen', app_name: 'PowerPoint 幻灯片放映 (全屏模拟)' })
                  }
                  className="rounded-xl bg-indigo-600 px-3.5 py-2 text-xs font-bold text-white"
                >
                  模拟：PowerPoint 放映中
                </button>
                <button
                  onClick={() => runCmd({ type: 'set_simulated_fullscreen', app_name: null })}
                  className="rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-xs font-bold text-stone-700"
                >
                  结束全屏模拟
                </button>
              </div>
            </div>

            <div className="space-y-3">
              {rules.map((r) => (
                <div key={r.id} className="firefly-card flex flex-wrap items-center justify-between gap-4 rounded-2xl p-4">
                  <div>
                    <div className="flex items-center gap-2">
                      <span
                        className={`rounded-full px-2.5 py-0.5 text-xs font-bold ${
                          r.enabled ? 'bg-emerald-100 text-emerald-800' : 'bg-stone-200 text-stone-600'
                        }`}
                      >
                        {r.enabled ? '已启用' : '已停用'}
                      </span>
                      <h3 className="text-base font-bold text-stone-900">{r.name}</h3>
                    </div>
                    <p className="mt-1 text-xs text-stone-500">
                      触发：{r.trigger_type} · 持续：{r.duration_sec} 秒后自动恢复 · 优先级：{r.priority} ·
                      全屏避让：{r.respect_fullscreen ? '开启' : '关闭'}
                    </p>
                  </div>
                  <div className="flex gap-2">
                    <button
                      onClick={() => runCmd({ type: 'trigger_automation_rule', rule_id: r.id })}
                      className="rounded-xl bg-amber-600 px-3.5 py-2 text-xs font-bold text-white"
                    >
                      立即试跑
                    </button>
                    <button
                      onClick={async () => {
                        await api.toggleAutomationRule(r.id, !r.enabled);
                        await loadTeacherData();
                      }}
                      className="rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-xs font-bold text-stone-700"
                    >
                      {r.enabled ? '停用' : '启用'}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* TAB 8: Mobile Pairing & Security */}
        {tab === 'security' && security && (
          <div className="space-y-5">
            <div>
              <h1 className="text-2xl font-extrabold text-stone-900">手机连接配对与网络安全</h1>
              <p className="text-sm text-stone-500">
                默认仅允许本机访问；开启远程后，外部设备必须通过 5 分钟一次性配对码绑定设备令牌，并受限流保护。
              </p>
            </div>

            <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
              <div className="firefly-card rounded-3xl p-5">
                <div className="flex items-center justify-between">
                  <div>
                    <h2 className="text-base font-bold text-stone-900">局域网远程访问开关</h2>
                    <p className="mt-1 text-xs text-stone-500">
                      仅在经学校许可的教室局域网内开启，禁止将本后台暴露至公网。
                    </p>
                  </div>
                  <button
                    onClick={() => handleToggleRemote(!security.remote_access_enabled)}
                    className={`rounded-full px-4 py-2 text-xs font-bold text-white ${
                      security.remote_access_enabled ? 'bg-emerald-600' : 'bg-stone-500'
                    }`}
                  >
                    {security.remote_access_enabled ? '已开启（点击关闭）' : '已关闭（仅本机）'}
                  </button>
                </div>

                <div className="mt-4 space-y-2 rounded-2xl bg-stone-50 p-3.5 text-xs text-stone-700">
                  <div>本机局域网 IP：<span className="font-mono font-bold">{security.lan_ip}</span></div>
                  <div>手机遥控地址：<span className="font-mono">{security.mobile_url}</span></div>
                  <div>教师后台地址：<span className="font-mono">{security.admin_url}</span></div>
                </div>

                <button
                  onClick={handleGenerateQr}
                  className="mt-4 inline-flex items-center gap-2 rounded-xl bg-amber-600 px-4 py-2.5 text-sm font-bold text-white"
                >
                  <QrCode className="h-4 w-4" />
                  生成一次性配对二维码（5分钟有效）
                </button>

                {security.active_pairing && (
                  <div className="mt-4 flex flex-wrap items-center gap-4 rounded-2xl border border-amber-200 bg-amber-50/70 p-4">
                    <QrCodeSvg value={security.active_pairing.url} size={156} />
                    <div className="space-y-1.5 text-xs">
                      <div className="font-semibold text-amber-900">一次性配对码</div>
                      <div className="font-mono text-3xl font-black tracking-widest text-stone-900">
                        {security.active_pairing.code}
                      </div>
                      <div className="text-stone-600">
                        有效期至：{new Date(security.active_pairing.expires_at).toLocaleTimeString()}
                      </div>
                      <div className="max-w-xs break-all font-mono text-[11px] text-stone-500">
                        {security.active_pairing.url}
                      </div>
                    </div>
                  </div>
                )}
              </div>

              <div className="firefly-card rounded-3xl p-5">
                <h2 className="text-base font-bold text-stone-900">已绑定设备管理</h2>
                <p className="mt-1 text-xs text-stone-500">
                  数据库仅存设备令牌 SHA-256 哈希，随时可一键撤销控制权限。
                </p>
                <div className="mt-4 space-y-2.5">
                  {security.paired_devices.length === 0 ? (
                    <div className="rounded-2xl bg-stone-50 p-5 text-center text-xs text-stone-500">
                      暂无已绑定的外部设备
                    </div>
                  ) : (
                    security.paired_devices.map((d) => (
                      <div
                        key={d.id}
                        className="flex items-center justify-between rounded-2xl border border-stone-200 bg-white px-3.5 py-2.5 text-xs"
                      >
                        <div>
                          <div className="font-bold text-stone-900">
                            {d.device_name}
                            {d.revoked_at && (
                              <span className="ml-2 rounded bg-rose-100 px-1.5 py-0.5 text-[10px] text-rose-700">
                                已撤销
                              </span>
                            )}
                          </div>
                          <div className="mt-0.5 text-stone-500">
                            绑定时间：{new Date(d.created_at).toLocaleString()}
                          </div>
                        </div>
                        {!d.revoked_at && (
                          <button
                            onClick={async () => {
                              await api.revokeDevice(d.id);
                              await loadTeacherData();
                              setToast(`已撤销设备「${d.device_name}」的遥控权限`);
                            }}
                            className="inline-flex items-center gap-1 rounded-lg bg-rose-50 px-2.5 py-1.5 font-bold text-rose-700"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                            撤销
                          </button>
                        )}
                      </div>
                    ))
                  )}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* TAB 9: Diagnostics & Backup */}
        {tab === 'diagnostics' && diag && (
          <div className="space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-2xl font-extrabold text-stone-900">系统诊断、数据库备份与操作审计</h1>
                <p className="text-sm text-stone-500">
                  运行环境：{diag.os} / {diag.arch} · 桌面宿主：{diag.desktop_host ? 'Tauri 2 桌面进程' : '独立服务端进程'}
                </p>
              </div>
              <button
                onClick={handleBackup}
                className="inline-flex items-center gap-2 rounded-xl bg-teal-600 px-4 py-2.5 text-sm font-bold text-white"
              >
                <Database className="h-4 w-4" />
                立即生成 SQLite 一致性备份快照
              </button>
            </div>

            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <div className="firefly-card rounded-3xl p-5 text-sm">
                <h2 className="font-bold text-stone-900">中文离线语音引擎检测</h2>
                <div className="mt-2 space-y-1 text-xs text-stone-600">
                  <div>状态：{diag.tts.available ? '✅ 可用' : '⚠️ 未检测到中文语音库'}</div>
                  <div>引擎：{diag.tts.engine}</div>
                  <div>默认中文语音：{diag.tts.selected_voice || '无'}</div>
                  <div>已发现语音：{diag.tts.voices.join('、') || '无'}</div>
                  <div className="text-stone-500">{diag.tts.platform_note}</div>
                </div>
              </div>

              <div className="firefly-card rounded-3xl p-5 text-sm">
                <h2 className="font-bold text-stone-900">数据库与开机自启动</h2>
                <div className="mt-2 space-y-1.5 text-xs text-stone-600">
                  <div className="break-all">SQLite 文件：<span className="font-mono">{diag.db_path}</span></div>
                  <div>全屏检测：{diag.fullscreen.detection_source}（{diag.fullscreen.notes}）</div>
                  <div className="flex items-center gap-2 pt-1">
                    <span>开机自启动状态：</span>
                    <strong>
                      {diag.autostart_enabled === null
                        ? '仅在 Tauri 桌面客户端中可控'
                        : diag.autostart_enabled
                          ? '已开启'
                          : '未开启'}
                    </strong>
                    {diag.autostart_enabled !== null && (
                      <button
                        onClick={async () => {
                          await api.setAutostart(!diag.autostart_enabled);
                          await loadTeacherData();
                        }}
                        className="rounded-lg border border-stone-300 bg-white px-2.5 py-1 font-semibold"
                      >
                        切换
                      </button>
                    )}
                  </div>
                </div>
              </div>
            </div>

            <div className="firefly-card rounded-3xl p-5">
              <h2 className="text-base font-bold text-stone-900">近期操作与控制指令审计日志</h2>
              <div className="mt-3 max-h-80 overflow-y-auto">
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-stone-200 text-stone-500">
                    <tr>
                      <th className="py-2 pr-3">时间</th>
                      <th className="py-2 pr-3">操作方</th>
                      <th className="py-2 pr-3">状态</th>
                      <th className="py-2">执行结果说明</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-stone-100">
                    {diag.recent_logs.map((l) => (
                      <tr key={l.id}>
                        <td className="py-2 pr-3 font-mono text-stone-500">
                          {new Date(l.created_at).toLocaleTimeString()}
                        </td>
                        <td className="py-2 pr-3 font-medium text-stone-700">{l.actor}</td>
                        <td className="py-2 pr-3">
                          <span className="rounded bg-stone-100 px-1.5 py-0.5 font-mono text-[11px]">
                            {l.result_status}
                          </span>
                        </td>
                        <td className="py-2 text-stone-700">{l.result_message}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
