import { useEffect, useState } from 'react';
import {
  BookOpen,
  CheckCircle2,
  Eye,
  EyeOff,
  Flower2,
  KeyRound,
  LayoutPanelTop,
  Megaphone,
  Mic,
  Moon,
  Pause,
  Play,
  RefreshCw,
  SkipBack,
  SkipForward,
  Square,
  Volume2,
  Wifi,
  WifiOff,
} from 'lucide-react';
import { api, saveToken } from '../api';
import { BrandLogo } from '../components/BrandLogo';
import { useClassroomSync } from '../hooks/useClassroomSync';
import type {
  AssignmentSubmissionRow,
  CommandResult,
  GroupInfo,
  RewardRule,
  StudentInfo,
  SubmissionStatus,
} from '../types';

const SAMPLE_DICTATION_WORDS = [
  { answer: '奇观', speak: '第一题，奇观。钱塘江大潮被称为天下奇观的奇观。' },
  { answer: '宽阔', speak: '第二题，宽阔。宽阔的钱塘江横卧在眼前的宽阔。' },
  { answer: '笼罩', speak: '第三题，笼罩。江面笼罩着一层薄雾的笼罩。' },
  { answer: '人声鼎沸', speak: '第四题，人声鼎沸。观潮人群人声鼎沸的人声鼎沸。' },
  { answer: '山崩地裂', speak: '第五题，山崩地裂。潮水声如同山崩地裂的山崩地裂。' },
];

const POEM_FULL = '横看成岭侧成峰，远近高低各不同。\n不识庐山真面目，只缘身在此山中。';
const POEM_KEYWORDS = '横看____侧成峰，远近____各不同。\n不识____真面目，只缘____此山中。';
const POEM_PARTIAL = '横看成岭______，______各不同。\n不识庐山______，______此山中。';

export function MobilePage() {
  const { dashboard, connection, errorMessage, refresh } = useClassroomSync();
  const [pairCode, setPairCode] = useState('');
  const [deviceName, setDeviceName] = useState('教师手机浏览器');
  const [pairError, setPairError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [lastResult, setLastResult] = useState<CommandResult | null>(null);
  const [speakInput, setSpeakInput] = useState('请同学们整理好课桌，准备下一节语文课。');
  const [dictIndex, setDictIndex] = useState(0);
  const [dictRevealed, setDictRevealed] = useState(false);
  const [groups, setGroups] = useState<GroupInfo[]>([]);
  const [students, setStudents] = useState<StudentInfo[]>([]);
  const [rewardRules, setRewardRules] = useState<RewardRule[]>([]);
  const [rewardTargetType, setRewardTargetType] = useState<'group' | 'student'>('group');
  const [selectedGroupId, setSelectedGroupId] = useState('grp-1');
  const [selectedStudentId, setSelectedStudentId] = useState('stu-01');
  const [rewardPoints, setRewardPoints] = useState(1);
  const [rewardReason, setRewardReason] = useState('课堂专注认真、积极发言');
  const [rewardToast, setRewardToast] = useState<string | null>(null);

  // Live Homework 5-state check-in on Mobile
  const [activeHwId, setActiveHwId] = useState<string | null>(null);
  const [hwRows, setHwRows] = useState<AssignmentSubmissionRow[]>([]);
  const [hwGroupFilter, setHwGroupFilter] = useState<string>('all');
  const [hwToast, setHwToast] = useState<string | null>(null);

  // Auto-consume ?pair=XXXXXX from QR code scan
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const codeFromQr = params.get('pair');
    if (codeFromQr) {
      setPairCode(codeFromQr);
      handlePair(codeFromQr);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (connection === 'connected' && dashboard) {
      api.getGroups().then(setGroups).catch(() => {});
      api.getStudents().then(setStudents).catch(() => {});
      api.getRewardRules().then(setRewardRules).catch(() => {});
    }
  }, [connection, dashboard?.class_info.id]);

  async function openHomeworkCheckin(asgId: string) {
    if (activeHwId === asgId) {
      setActiveHwId(null);
      return;
    }
    setActiveHwId(asgId);
    setHwToast(null);
    try {
      const rows = await api.getAssignmentSubmissions(asgId);
      setHwRows(rows);
    } catch (e) {
      setHwToast(e instanceof Error ? e.message : '加载名单失败');
    }
  }

  async function mobileMarkHomework(
    asgId: string,
    payload: { student_ids?: string[]; group_id?: string; all_active?: boolean; status: SubmissionStatus },
  ) {
    setBusy(true);
    setHwToast(null);
    try {
      const res = await api.batchUpdateSubmissions(asgId, payload);
      const rows = await api.getAssignmentSubmissions(asgId);
      setHwRows(rows);
      setHwToast(`已更新 ${res.updated} 名学生状态`);
      await refresh();
    } catch (e) {
      setHwToast(e instanceof Error ? e.message : '登记失败');
    } finally {
      setBusy(false);
    }
  }

  async function handlePair(explicitCode?: string) {
    const code = (explicitCode ?? pairCode).trim();
    if (!code) return;
    setPairError(null);
    setBusy(true);
    try {
      const res = await api.pairDevice(code, deviceName);
      saveToken(res.token);
      window.history.replaceState({}, '', '/mobile');
      await refresh();
    } catch (e) {
      setPairError(e instanceof Error ? e.message : '配对失败');
    } finally {
      setBusy(false);
    }
  }

  async function runCommand(action: Record<string, unknown>) {
    setBusy(true);
    try {
      const res = await api.sendCommand(action);
      setLastResult(res);
    } catch (e) {
      setLastResult({
        command_id: 'err',
        status: 'error',
        message: e instanceof Error ? e.message : '指令发送失败',
        executed_at: new Date().toISOString(),
        screen_state: dashboard!.screen_state,
      });
    } finally {
      setBusy(false);
    }
  }

  async function startDictationAt(index: number, reveal = false, speak = true) {
    const bounded = Math.max(0, Math.min(SAMPLE_DICTATION_WORDS.length - 1, index));
    setDictIndex(bounded);
    setDictRevealed(reveal);
    const word = SAMPLE_DICTATION_WORDS[bounded];
    await runCommand({
      type: 'start_activity',
      activity: {
        activity_type: 'dictation',
        title: '四上第一单元重点词语听写',
        subtitle: '学生大屏默认隐藏待听写词语',
        step_index: bounded + 1,
        step_total: SAMPLE_DICTATION_WORDS.length,
        visible_text: reveal ? word.answer : null,
        hide_mode: null,
        paused: false,
        reveal_answer: reveal,
      },
    });
    if (speak) {
      await runCommand({ type: 'speak_text', text: word.speak, rate: 0.9, volume: 1.0 });
    }
  }

  async function startRecitation(mode: string, text: string | null) {
    await runCommand({
      type: 'start_activity',
      activity: {
        activity_type: 'recitation',
        title: '题西林壁（宋·苏轼）',
        subtitle: '课堂背诵展示',
        step_index: 1,
        step_total: 1,
        visible_text: text,
        hide_mode: mode,
        paused: false,
        reveal_answer: false,
      },
    });
  }

  async function quickReward() {
    setBusy(true);
    setRewardToast(null);
    try {
      await api.batchGrantRewards({
        target_type: rewardTargetType,
        group_ids: rewardTargetType === 'group' ? [selectedGroupId] : [],
        student_ids: rewardTargetType === 'student' ? [selectedStudentId] : [],
        points: rewardPoints,
        category: 'red_flower',
        reason: rewardReason.trim() || '课堂表现优秀',
      });
      setRewardToast(`已发放 +${rewardPoints} 朵小红花，并已实时同步到大屏正向表扬区`);
    } catch (e) {
      setRewardToast(e instanceof Error ? e.message : '发红花失败');
    } finally {
      setBusy(false);
    }
  }

  if (connection === 'disabled') {
    return (
      <div className="mx-auto flex min-h-screen max-w-md flex-col justify-center p-6 text-center">
        <BrandLogo />
        <div className="firefly-card mt-6 rounded-3xl p-6">
          <WifiOff className="mx-auto h-10 w-10 text-amber-600" />
          <h1 className="mt-3 text-xl font-bold">教室电脑尚未开启远程遥控</h1>
          <p className="mt-2 text-sm text-stone-600">
            {errorMessage || '出于校园安全策略，默认仅允许本机访问。请教师在教室电脑后台开启「允许局域网远程访问」。'}
          </p>
          <button
            onClick={() => refresh()}
            className="mt-5 w-full rounded-2xl bg-amber-600 py-3 text-base font-bold text-white"
          >
            重新检查连接
          </button>
        </div>
      </div>
    );
  }

  if (connection === 'auth_required') {
    return (
      <div className="mx-auto flex min-h-screen max-w-md flex-col justify-center p-6">
        <BrandLogo />
        <div className="firefly-card mt-6 rounded-3xl p-6">
          <div className="flex items-center gap-2 text-amber-700">
            <KeyRound className="h-5 w-5" />
            <h1 className="text-lg font-bold text-stone-900">绑定教师手机遥控器</h1>
          </div>
          <p className="mt-2 text-sm text-stone-600">
            请扫描教室电脑后台的配对二维码，或输入 6 位一次性配对码（5 分钟内有效）。
          </p>
          <label className="mt-4 block text-xs font-semibold text-stone-500">设备名称</label>
          <input
            value={deviceName}
            onChange={(e) => setDeviceName(e.target.value)}
            className="mt-1 w-full rounded-xl border border-stone-300 px-3.5 py-2.5 text-base"
          />
          <label className="mt-3 block text-xs font-semibold text-stone-500">6 位一次性配对码</label>
          <input
            value={pairCode}
            onChange={(e) => setPairCode(e.target.value)}
            placeholder="例如：482910"
            inputMode="numeric"
            className="mt-1 w-full rounded-xl border border-stone-300 px-3.5 py-2.5 font-mono text-xl tracking-widest"
          />
          {pairError && <p className="mt-2 text-sm font-medium text-rose-600">{pairError}</p>}
          <button
            disabled={busy}
            onClick={() => handlePair()}
            className="mt-5 w-full rounded-2xl bg-amber-600 py-3 text-base font-bold text-white disabled:opacity-50"
          >
            {busy ? '正在校验配对码...' : '确认绑定'}
          </button>
        </div>
      </div>
    );
  }

  if (!dashboard) {
    return (
      <div className="flex min-h-screen items-center justify-center p-6 text-stone-600">
        正在连接教室电脑...
      </div>
    );
  }

  const modeLabel: Record<string, string> = {
    today_board: '全屏今日看板',
    floating_bar: '桌面课表浮条',
    activity: '独立课堂活动',
    hidden: '已收起隐藏',
  };

  const statusBannerStyle =
    lastResult?.status === 'applied'
      ? 'border-emerald-300 bg-emerald-50 text-emerald-900'
      : lastResult?.status === 'deferred_by_fullscreen' ||
          lastResult?.status === 'deferred_by_dnd' ||
          lastResult?.status === 'shown_without_focus'
        ? 'border-amber-300 bg-amber-50 text-amber-950'
        : 'border-rose-300 bg-rose-50 text-rose-900';

  return (
    <div className="mx-auto min-h-screen max-w-lg bg-[#fbf8f1] px-4 pt-4 pb-12">
      {/* Top Status Header */}
      <header className="flex items-center justify-between">
        <BrandLogo />
        <div className="flex items-center gap-2">
          <span
            className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-bold ${
              connection === 'connected'
                ? 'bg-emerald-100 text-emerald-800'
                : 'bg-amber-100 text-amber-800'
            }`}
          >
            <Wifi className="h-3.5 w-3.5" />
            {connection === 'connected' ? '已连接教室电脑' : '重连中...'}
          </span>
          <button
            onClick={() => refresh()}
            aria-label="刷新状态"
            className="rounded-full border border-stone-200 bg-white p-2 text-stone-600"
          >
            <RefreshCw className="h-4 w-4" />
          </button>
        </div>
      </header>

      {/* Current Big Screen Live Card */}
      <section className="mt-4 rounded-3xl bg-[#242a2e] p-4 text-white shadow-sm">
        <div className="flex items-center justify-between text-xs text-stone-300">
          <span>{dashboard.class_info.name} · 当前大屏状态</span>
          <span>{dashboard.schedule.phase_label}</span>
        </div>
        <div className="mt-1.5 flex items-baseline justify-between">
          <div className="text-2xl font-extrabold text-amber-300">
            {modeLabel[dashboard.screen_state.mode] || dashboard.screen_state.mode}
          </div>
          <div className="text-sm text-stone-200">
            {dashboard.schedule.current_period
              ? `当前：${dashboard.schedule.current_period.subject_name}`
              : dashboard.schedule.next_period
                ? `下节：${dashboard.schedule.next_period.subject_name}`
                : '今日课程已结束'}
          </div>
        </div>
        {dashboard.screen_state.simulated_fullscreen_app && (
          <div className="mt-2 rounded-xl bg-amber-500/20 px-3 py-1.5 text-xs text-amber-200">
            检测到全屏授课模拟：{dashboard.screen_state.simulated_fullscreen_app}（自动弹窗已避让）
          </div>
        )}
      </section>

      {/* Server-confirmed Command Result (NEVER fakes optimistic success) */}
      {lastResult && (
        <div className={`mt-3 rounded-2xl border px-4 py-3 text-sm ${statusBannerStyle}`}>
          <div className="flex items-center justify-between font-bold">
            <span className="flex items-center gap-1.5">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              服务端回执：{lastResult.status}
            </span>
            <span className="text-xs opacity-70">
              {new Date(lastResult.executed_at).toLocaleTimeString()}
            </span>
          </div>
          <p className="mt-1 text-xs leading-relaxed">{lastResult.message}</p>
        </div>
      )}

      {/* Primary 4 Big Screen Controls (1-Tap) */}
      <section className="mt-4 grid grid-cols-2 gap-3">
        <button
          disabled={busy}
          onClick={() => runCommand({ type: 'show_today_board', force: true })}
          className="flex flex-col items-start gap-2 rounded-2xl bg-amber-600 p-4 text-left text-white shadow-sm active:scale-[0.98] disabled:opacity-60"
        >
          <Eye className="h-6 w-6" />
          <div>
            <div className="text-base font-bold">立即上屏</div>
            <div className="text-xs text-amber-100">主动切出今日看板</div>
          </div>
        </button>

        <button
          disabled={busy}
          onClick={() => runCommand({ type: 'hide_screen' })}
          className="firefly-card flex flex-col items-start gap-2 rounded-2xl p-4 text-left active:scale-[0.98] disabled:opacity-60"
        >
          <EyeOff className="h-6 w-6 text-stone-700" />
          <div>
            <div className="text-base font-bold text-stone-900">收起大屏</div>
            <div className="text-xs text-stone-500">隐藏回托盘不挡课件</div>
          </div>
        </button>

        <button
          disabled={busy}
          onClick={() => runCommand({ type: 'show_floating_bar' })}
          className="firefly-card flex flex-col items-start gap-2 rounded-2xl p-4 text-left active:scale-[0.98] disabled:opacity-60"
        >
          <LayoutPanelTop className="h-6 w-6 text-teal-600" />
          <div>
            <div className="text-base font-bold text-stone-900">课表浮条</div>
            <div className="text-xs text-stone-500">顶部置顶精简课表</div>
          </div>
        </button>

        <button
          disabled={busy}
          onClick={() =>
            dashboard.screen_state.dnd_until
              ? runCommand({ type: 'clear_dnd' })
              : runCommand({ type: 'set_dnd', minutes: 40, reason: '本节公开课免打扰' })
          }
          className={`flex flex-col items-start gap-2 rounded-2xl border p-4 text-left active:scale-[0.98] disabled:opacity-60 ${
            dashboard.screen_state.dnd_until
              ? 'border-slate-700 bg-slate-800 text-amber-200'
              : 'firefly-card text-stone-900'
          }`}
        >
          <Moon className="h-6 w-6" />
          <div>
            <div className="text-base font-bold">
              {dashboard.screen_state.dnd_until ? '关闭免打扰' : '本节免打扰'}
            </div>
            <div className="text-xs opacity-75">
              {dashboard.screen_state.dnd_until ? '点击恢复自动提醒' : '40分钟暂停自动弹窗'}
            </div>
          </div>
        </button>
      </section>

      {/* Classroom Loudspeaker (Offline Chinese TTS with Immediate Stop) */}
      <section className="firefly-card mt-4 rounded-3xl p-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
            <Megaphone className="h-5 w-5 text-amber-600" />
            班级小喇叭（离线中文语音）
          </h2>
          {dashboard.screen_state.tts_speaking && (
            <span className="inline-flex items-center gap-1 rounded-full bg-emerald-100 px-2.5 py-0.5 text-xs font-bold text-emerald-800">
              <Volume2 className="h-3.5 w-3.5 animate-pulse" />
              播报中
            </span>
          )}
        </div>
        <textarea
          rows={2}
          value={speakInput}
          onChange={(e) => setSpeakInput(e.target.value)}
          className="mt-2.5 w-full rounded-xl border border-stone-200 bg-stone-50 p-2.5 text-sm"
          placeholder="输入要播报的提醒内容..."
        />
        <div className="mt-2.5 flex gap-2">
          <button
            disabled={busy}
            onClick={() => runCommand({ type: 'speak_text', text: speakInput, rate: 1.0, volume: 1.0 })}
            className="flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-amber-600 py-2.5 text-sm font-bold text-white"
          >
            <Play className="h-4 w-4" />
            立即播报
          </button>
          <button
            disabled={busy}
            onClick={() => runCommand({ type: 'stop_speaking' })}
            className="flex items-center justify-center gap-1.5 rounded-xl bg-rose-600 px-4 py-2.5 text-sm font-bold text-white"
          >
            <Square className="h-4 w-4" />
            立即停止
          </button>
        </div>
      </section>

      {/* Classroom Activities: Dictation / Reading / Recitation */}
      <section className="firefly-card mt-4 rounded-3xl p-4">
        <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
          <Mic className="h-5 w-5 text-indigo-600" />
          听写 · 朗读 · 背诵 遥控原型
        </h2>
        <div className="mt-3 grid grid-cols-3 gap-2">
          <button
            disabled={busy}
            onClick={() => startDictationAt(0, false, true)}
            className="rounded-xl bg-indigo-600 py-2.5 text-sm font-bold text-white"
          >
            开始听写
          </button>
          <button
            disabled={busy}
            onClick={() =>
              runCommand({
                type: 'start_activity',
                activity: {
                  activity_type: 'reading',
                  title: '题西林壁（朗读示范）',
                  subtitle: '请全班齐声有感情朗读',
                  step_index: 1,
                  step_total: 1,
                  visible_text: POEM_FULL,
                  hide_mode: '全文显示',
                  paused: false,
                  reveal_answer: false,
                },
              })
            }
            className="rounded-xl bg-teal-600 py-2.5 text-sm font-bold text-white"
          >
            启动朗读
          </button>
          <button
            disabled={busy}
            onClick={() => startRecitation('关键词提示', POEM_KEYWORDS)}
            className="rounded-xl bg-amber-600 py-2.5 text-sm font-bold text-white"
          >
            启动背诵
          </button>
        </div>

        {dashboard.screen_state.mode === 'activity' && dashboard.screen_state.active_activity && (
          <div className="mt-3 rounded-2xl border border-indigo-200 bg-indigo-50/70 p-3">
            <div className="flex items-center justify-between text-xs font-bold text-indigo-900">
              <span>当前活动：{dashboard.screen_state.active_activity.title}</span>
              <button
                onClick={() => runCommand({ type: 'stop_activity' })}
                className="rounded-lg bg-stone-800 px-2.5 py-1 text-white"
              >
                结束并恢复大屏
              </button>
            </div>

            {dashboard.screen_state.active_activity.activity_type === 'dictation' && (
              <div className="mt-2.5 space-y-2">
                <div className="text-xs text-indigo-800">
                  教师端可见当前词条（大屏已隐藏）：
                  <strong className="ml-1 text-sm">{SAMPLE_DICTATION_WORDS[dictIndex].answer}</strong>
                </div>
                <div className="grid grid-cols-4 gap-1.5">
                  <button
                    onClick={() => startDictationAt(dictIndex - 1, false, true)}
                    className="flex items-center justify-center gap-1 rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                  >
                    <SkipBack className="h-3.5 w-3.5" /> 上一题
                  </button>
                  <button
                    onClick={() => startDictationAt(dictIndex, dictRevealed, true)}
                    className="flex items-center justify-center gap-1 rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                  >
                    <Pause className="h-3.5 w-3.5" /> 重播
                  </button>
                  <button
                    onClick={() => startDictationAt(dictIndex + 1, false, true)}
                    className="flex items-center justify-center gap-1 rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                  >
                    下一题 <SkipForward className="h-3.5 w-3.5" />
                  </button>
                  <button
                    onClick={() => startDictationAt(dictIndex, !dictRevealed, false)}
                    className="rounded-lg bg-amber-600 py-2 text-xs font-bold text-white"
                  >
                    {dictRevealed ? '隐藏答案' : '公布答案'}
                  </button>
                </div>
              </div>
            )}

            {dashboard.screen_state.active_activity.activity_type === 'recitation' && (
              <div className="mt-2.5 grid grid-cols-4 gap-1.5">
                <button
                  onClick={() => startRecitation('全文显示', POEM_FULL)}
                  className="rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                >
                  全文
                </button>
                <button
                  onClick={() => startRecitation('关键词提示', POEM_KEYWORDS)}
                  className="rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                >
                  关键词
                </button>
                <button
                  onClick={() => startRecitation('部分隐藏', POEM_PARTIAL)}
                  className="rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                >
                  部分隐
                </button>
                <button
                  onClick={() => startRecitation('全文隐藏', null)}
                  className="rounded-lg bg-white py-2 text-xs font-bold text-stone-800"
                >
                  全隐藏
                </button>
              </div>
            )}
          </div>
        )}
      </section>

      {/* Quick Red Flower Grant (<= 2 Taps with Configurable Rules) */}
      <section className="firefly-card mt-4 rounded-3xl p-4">
        <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
          <Flower2 className="h-5 w-5 text-rose-500" />
          快速发红花
        </h2>
        {rewardRules.length > 0 && (
          <div className="mt-2 flex gap-1.5 overflow-x-auto pb-1">
            {rewardRules
              .filter((r) => r.enabled)
              .slice(0, 5)
              .map((r) => (
                <button
                  key={r.id}
                  onClick={() => {
                    setRewardReason(r.name);
                    setRewardPoints(r.default_points);
                  }}
                  className={`shrink-0 rounded-full border px-2.5 py-1 text-[11px] font-semibold ${
                    rewardReason === r.name
                      ? 'border-rose-500 bg-rose-50 text-rose-700'
                      : 'border-stone-200 bg-stone-50 text-stone-600'
                  }`}
                >
                  {r.name} (+{r.default_points})
                </button>
              ))}
          </div>
        )}
        <div className="mt-2.5 flex gap-2">
          <button
            onClick={() => setRewardTargetType('group')}
            className={`flex-1 rounded-xl py-1.5 text-sm font-bold ${
              rewardTargetType === 'group' ? 'bg-rose-600 text-white' : 'bg-stone-100 text-stone-700'
            }`}
          >
            按小组
          </button>
          <button
            onClick={() => setRewardTargetType('student')}
            className={`flex-1 rounded-xl py-1.5 text-sm font-bold ${
              rewardTargetType === 'student' ? 'bg-rose-600 text-white' : 'bg-stone-100 text-stone-700'
            }`}
          >
            按学生（{students.filter((s) => s.active).length || 44}人）
          </button>
        </div>

        <div className="mt-2.5 flex gap-2">
          {rewardTargetType === 'group' ? (
            <select
              value={selectedGroupId}
              onChange={(e) => setSelectedGroupId(e.target.value)}
              className="flex-1 rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm"
            >
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}（{g.member_count}人）
                </option>
              ))}
            </select>
          ) : (
            <select
              value={selectedStudentId}
              onChange={(e) => setSelectedStudentId(e.target.value)}
              className="flex-1 rounded-xl border border-stone-200 bg-white px-3 py-2 text-sm"
            >
              {students
                .filter((s) => s.active)
                .map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.student_no}号 {s.name}（{s.group_name}）
                  </option>
                ))}
            </select>
          )}
          <button
            disabled={busy}
            onClick={quickReward}
            className="rounded-xl bg-rose-600 px-4 py-2 text-sm font-bold text-white"
          >
            +{rewardPoints} 红花
          </button>
        </div>
        <input
          value={rewardReason}
          onChange={(e) => setRewardReason(e.target.value)}
          className="mt-2 w-full rounded-xl border border-stone-200 bg-stone-50 px-3 py-2 text-xs"
          placeholder="表扬理由"
        />
        {rewardToast && <p className="mt-2 text-xs font-medium text-emerald-700">{rewardToast}</p>}
      </section>

      {/* Live Homework 5-State Check-in on Mobile */}
      <section className="firefly-card mt-4 rounded-3xl p-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-base font-bold text-stone-900">
            <BookOpen className="h-5 w-5 text-teal-600" />
            作业收交登记（五态）
          </h2>
          <span className="text-[11px] text-teal-700">点击作业展开登记</span>
        </div>
        {hwToast && <p className="mt-2 text-xs font-semibold text-emerald-700">{hwToast}</p>}
        <div className="mt-2.5 space-y-2">
          {dashboard.assignments.map((a) => {
            const expanded = activeHwId === a.id;
            const visibleRows =
              hwGroupFilter === 'all' ? hwRows : hwRows.filter((r) => r.group_id === hwGroupFilter);
            return (
              <div key={a.id} className="overflow-hidden rounded-2xl border border-stone-200 bg-stone-50/70">
                <button
                  onClick={() => openHomeworkCheckin(a.id)}
                  className="flex w-full items-center justify-between px-3.5 py-2.5 text-left text-sm"
                >
                  <div className="min-w-0 truncate">
                    <span className="mr-1.5 font-bold text-teal-700">[{a.subject_name}]</span>
                    <span className="font-semibold text-stone-800">{a.title}</span>
                  </div>
                  <span className="ml-2 shrink-0 rounded-full bg-teal-100 px-2 py-0.5 font-mono text-xs font-bold text-teal-800">
                    {a.submitted_count + a.makeup_count}/{a.total_students}
                  </span>
                </button>

                {expanded && (
                  <div className="space-y-2.5 border-t border-stone-200 bg-white p-3">
                    <div className="flex flex-wrap items-center justify-between gap-1.5 text-xs">
                      <select
                        value={hwGroupFilter}
                        onChange={(e) => setHwGroupFilter(e.target.value)}
                        className="rounded-lg border border-stone-200 bg-stone-50 px-2 py-1 text-xs font-semibold"
                      >
                        <option value="all">全班 ({hwRows.length}人)</option>
                        {groups.map((g) => (
                          <option key={g.id} value={g.id}>
                            {g.name}
                          </option>
                        ))}
                      </select>
                      <button
                        disabled={busy}
                        onClick={() =>
                          mobileMarkHomework(
                            a.id,
                            hwGroupFilter === 'all'
                              ? { all_active: true, status: 'submitted' }
                              : { group_id: hwGroupFilter, status: 'submitted' },
                          )
                        }
                        className="rounded-lg bg-emerald-600 px-2.5 py-1 text-xs font-bold text-white"
                      >
                        {hwGroupFilter === 'all' ? '全班已交' : '本组已交'}
                      </button>
                    </div>

                    <div className="max-h-72 space-y-1.5 overflow-y-auto">
                      {visibleRows.map((row) => (
                        <div
                          key={row.student_id}
                          className="flex items-center justify-between gap-2 rounded-xl border border-stone-100 bg-stone-50/70 px-2.5 py-2"
                        >
                          <div className="min-w-0">
                            <span className="font-mono text-[11px] text-stone-400">#{row.student_no} </span>
                            <span className="text-xs font-bold text-stone-900">{row.student_name}</span>
                          </div>
                          <div className="flex gap-1">
                            {(
                              [
                                ['submitted', '已交', 'bg-emerald-600 text-white'],
                                ['makeup', '补交', 'bg-sky-600 text-white'],
                                ['missing', '未交', 'bg-rose-600 text-white'],
                                ['excused', '请假', 'bg-amber-600 text-white'],
                                ['pending', '待登', 'bg-stone-600 text-white'],
                              ] as [SubmissionStatus, string, string][]
                            ).map(([st, lbl, activeCls]) => (
                              <button
                                key={st}
                                disabled={busy}
                                onClick={() =>
                                  mobileMarkHomework(a.id, {
                                    student_ids: [row.student_id],
                                    status: st,
                                  })
                                }
                                className={`rounded-md px-1.5 py-1 text-[10px] font-bold ${
                                  row.status === st ? activeCls : 'bg-white text-stone-500 border border-stone-200'
                                }`}
                              >
                                {lbl}
                              </button>
                            ))}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
