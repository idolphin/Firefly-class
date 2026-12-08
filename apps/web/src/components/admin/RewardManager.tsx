import { useEffect, useMemo, useState } from 'react';
import { Award, CheckSquare, Flower2, History, Plus, RotateCcw, Settings2, Sparkles, Trash2 } from 'lucide-react';
import { api } from '../../api';
import type { GroupInfo, RewardRecord, RewardRule, RewardStats, StudentInfo } from '../../types';

interface Props {
  students: StudentInfo[];
  groups: GroupInfo[];
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const CATEGORY_LABELS: Record<string, string> = {
  red_flower: '小红花',
  highlight: '高光清单（预留扩展）',
  stamp: '课堂印章（预留扩展）',
  wish_reward: '许愿奖励（预留扩展）',
};

export function RewardManager({ students, groups, onRefresh, onToast }: Props) {
  const [subTab, setSubTab] = useState<'grant' | 'stats' | 'history' | 'rules'>('grant');
  const [stats, setStats] = useState<RewardStats | null>(null);
  const [history, setHistory] = useState<RewardRecord[]>([]);
  const [rules, setRules] = useState<RewardRule[]>([]);
  const [includeRevoked, setIncludeRevoked] = useState(false);
  const [historyFilter, setHistoryFilter] = useState<'all' | 'student' | 'group'>('all');

  // Batch grant state
  const [targetType, setTargetType] = useState<'student' | 'group'>('group');
  const [selectedGroupIds, setSelectedGroupIds] = useState<string[]>(() =>
    groups[0] ? [groups[0].id] : [],
  );
  const [selectedStudentIds, setSelectedStudentIds] = useState<string[]>([]);
  const [studentGroupFilter, setStudentGroupFilter] = useState<string>('all');
  const [points, setPoints] = useState<number>(1);
  const [category, setCategory] = useState<string>('red_flower');
  const [reason, setReason] = useState<string>('晨读声音洪亮、专注投入');

  // Rule editor state
  const [ruleName, setRuleName] = useState('');
  const [rulePoints, setRulePoints] = useState(1);
  const [ruleTarget, setRuleTarget] = useState<'both' | 'student' | 'group'>('both');
  const [ruleCategory, setRuleCategory] = useState('red_flower');

  const activeStudents = useMemo(() => students.filter((s) => s.active), [students]);

  async function loadAll() {
    const [st, hist, rls] = await Promise.all([
      api.getRewardStats(),
      api.getRewardsHistory({
        include_revoked: includeRevoked,
        target_type: historyFilter === 'all' ? undefined : historyFilter,
        limit: 120,
      }),
      api.getRewardRules(),
    ]);
    setStats(st);
    setHistory(hist);
    setRules(rls);
  }

  useEffect(() => {
    loadAll().catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [includeRevoked, historyFilter]);

  function applyRule(rule: RewardRule) {
    setReason(rule.name);
    setPoints(rule.default_points);
    setCategory(rule.category);
    if (rule.target_type === 'student' || rule.target_type === 'group') {
      setTargetType(rule.target_type);
    }
  }

  function toggleStudent(id: string) {
    setSelectedStudentIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id],
    );
  }

  function toggleGroup(id: string) {
    setSelectedGroupIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id],
    );
  }

  function selectStudentsInGroup(gid: string) {
    const ids = activeStudents.filter((s) => s.group_id === gid).map((s) => s.id);
    setSelectedStudentIds((prev) => Array.from(new Set([...prev, ...ids])));
  }

  async function submitBatchGrant() {
    if (targetType === 'group' && selectedGroupIds.length === 0) {
      onToast('请至少选择一个小组');
      return;
    }
    if (targetType === 'student' && selectedStudentIds.length === 0) {
      onToast('请至少选择一名学生');
      return;
    }
    try {
      const created = await api.batchGrantRewards({
        target_type: targetType,
        student_ids: targetType === 'student' ? selectedStudentIds : [],
        group_ids: targetType === 'group' ? selectedGroupIds : [],
        points,
        category,
        reason: reason.trim() || '表现优秀',
      });
      onToast(
        `批量发放成功：共为 ${created.length} 个对象各发 +${points} 朵（已同步至大屏正向表扬区）`,
      );
      if (targetType === 'student') setSelectedStudentIds([]);
      await loadAll();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '发放失败');
    }
  }

  async function handleRevoke(rec: RewardRecord) {
    try {
      await api.revokeReward(rec.id);
      onToast(`已撤销「${rec.target_name} +${rec.points}」的激励记录`);
      await loadAll();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '撤销失败');
    }
  }

  async function handleAddRule() {
    if (!ruleName.trim()) {
      onToast('请输入奖励规则名称');
      return;
    }
    try {
      await api.upsertRewardRule({
        name: ruleName.trim(),
        category: ruleCategory,
        target_type: ruleTarget,
        default_points: rulePoints,
        enabled: true,
      });
      setRuleName('');
      onToast('奖励规则已保存');
      await loadAll();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存规则失败');
    }
  }

  const visibleStudents = useMemo(() => {
    if (studentGroupFilter === 'all') return activeStudents;
    return activeStudents.filter((s) => s.group_id === studentGroupFilter);
  }, [activeStudents, studentGroupFilter]);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-stone-900">红花榜与正向班级激励</h1>
          <p className="text-sm text-stone-500">
            支持个人/小组批量发放、一键撤销、本周与学期统计及可配置规则；学生大屏仅展示近期表扬与小组成果，绝不公开个人排名与负面评价。
          </p>
        </div>
        {stats && (
          <div className="flex gap-2.5 text-xs">
            <div className="rounded-2xl border border-rose-200 bg-rose-50 px-3.5 py-2">
              <div className="text-rose-700">本周累计（自 {stats.week_start_date}）</div>
              <div className="font-mono text-xl font-black text-rose-600">{stats.weekly_total} 朵</div>
            </div>
            <div className="rounded-2xl border border-amber-200 bg-amber-50 px-3.5 py-2">
              <div className="text-amber-800">本学期累计</div>
              <div className="font-mono text-xl font-black text-amber-700">{stats.term_total} 朵</div>
            </div>
          </div>
        )}
      </div>

      {/* Sub-tabs */}
      <div className="flex flex-wrap gap-2">
        {[
          { id: 'grant', label: '快速与批量发放', icon: Flower2 },
          { id: 'stats', label: '本周与学期统计（仅教师可见）', icon: Award },
          { id: 'history', label: `历史流水与撤销 (${history.length})`, icon: History },
          { id: 'rules', label: `奖励规则配置 (${rules.length})`, icon: Settings2 },
        ].map((t) => {
          const Icon = t.icon;
          return (
            <button
              key={t.id}
              onClick={() => setSubTab(t.id as typeof subTab)}
              className={`inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-bold transition ${
                subTab === t.id
                  ? 'bg-rose-600 text-white'
                  : 'border border-stone-200 bg-white text-stone-700 hover:bg-rose-50'
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* SUBTAB 1: Batch Grant */}
      {subTab === 'grant' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="firefly-card space-y-4 rounded-3xl p-5 lg:col-span-5">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-bold text-stone-900">1. 选择激励规则与分值</h2>
              <span className="text-[11px] text-stone-400">点击规则一键填充</span>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {rules
                .filter((r) => r.enabled)
                .map((r) => (
                  <button
                    key={r.id}
                    onClick={() => applyRule(r)}
                    className={`rounded-xl border px-2.5 py-1.5 text-left text-xs font-semibold transition ${
                      reason === r.name
                        ? 'border-rose-500 bg-rose-50 text-rose-800'
                        : 'border-stone-200 bg-stone-50 text-stone-700 hover:border-rose-300'
                    }`}
                  >
                    🌸 {r.name} <span className="font-mono text-rose-600">+{r.default_points}</span>
                  </button>
                ))}
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label className="block text-xs font-semibold text-stone-500">激励类型（预留扩展）</label>
                <select
                  value={category}
                  onChange={(e) => setCategory(e.target.value)}
                  className="mt-1 w-full rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs font-semibold"
                >
                  {Object.entries(CATEGORY_LABELS).map(([k, v]) => (
                    <option key={k} value={k}>
                      {v}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs font-semibold text-stone-500">发放数量</label>
                <div className="mt-1 flex gap-1.5">
                  {[1, 2, 3, 5].map((n) => (
                    <button
                      key={n}
                      onClick={() => setPoints(n)}
                      className={`flex-1 rounded-xl py-2 text-xs font-bold ${
                        points === n ? 'bg-rose-600 text-white' : 'bg-stone-100 text-stone-700'
                      }`}
                    >
                      +{n}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div>
              <label className="block text-xs font-semibold text-stone-500">表扬理由</label>
              <input
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                placeholder="输入表扬理由..."
                className="mt-1 w-full rounded-xl border border-stone-300 px-3.5 py-2 text-sm"
              />
            </div>

            <button
              onClick={submitBatchGrant}
              className="flex w-full items-center justify-center gap-2 rounded-2xl bg-rose-600 py-3 text-sm font-bold text-white shadow-sm hover:bg-rose-700"
            >
              <Sparkles className="h-4 w-4" />
              确认发放（已选{' '}
              {targetType === 'group' ? `${selectedGroupIds.length} 个小组` : `${selectedStudentIds.length} 名学生`}
              ，每人/组 +{points}）
            </button>
          </div>

          <div className="firefly-card space-y-3 rounded-3xl p-5 lg:col-span-7">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-bold text-stone-900">2. 选择发放对象（支持多选批量）</h2>
              <div className="flex gap-1.5">
                <button
                  onClick={() => setTargetType('group')}
                  className={`rounded-xl px-3 py-1.5 text-xs font-bold ${
                    targetType === 'group' ? 'bg-stone-900 text-white' : 'bg-stone-100 text-stone-700'
                  }`}
                >
                  按小组发放
                </button>
                <button
                  onClick={() => setTargetType('student')}
                  className={`rounded-xl px-3 py-1.5 text-xs font-bold ${
                    targetType === 'student' ? 'bg-stone-900 text-white' : 'bg-stone-100 text-stone-700'
                  }`}
                >
                  按学生多选批量发放
                </button>
              </div>
            </div>

            {targetType === 'group' ? (
              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
                {groups.map((g) => {
                  const selected = selectedGroupIds.includes(g.id);
                  return (
                    <button
                      key={g.id}
                      onClick={() => toggleGroup(g.id)}
                      className={`flex items-center justify-between rounded-2xl border p-3.5 text-left transition ${
                        selected
                          ? 'border-rose-500 bg-rose-50 ring-1 ring-rose-400'
                          : 'border-stone-200 bg-stone-50/70 hover:border-rose-300'
                      }`}
                    >
                      <div>
                        <div className="flex items-center gap-1.5">
                          <span className="h-3 w-3 rounded-full" style={{ backgroundColor: g.color }} />
                          <span className="text-sm font-bold text-stone-900">{g.name}</span>
                        </div>
                        <div className="mt-1 text-xs text-stone-500">{g.member_count} 名学生</div>
                      </div>
                      {selected && <CheckSquare className="h-4 w-4 text-rose-600" />}
                    </button>
                  );
                })}
              </div>
            ) : (
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      onClick={() => setStudentGroupFilter('all')}
                      className={`rounded-lg px-2.5 py-1 font-semibold ${
                        studentGroupFilter === 'all' ? 'bg-amber-600 text-white' : 'bg-stone-100 text-stone-700'
                      }`}
                    >
                      全部 ({activeStudents.length})
                    </button>
                    {groups.map((g) => (
                      <button
                        key={g.id}
                        onClick={() => setStudentGroupFilter(g.id)}
                        className={`rounded-lg px-2.5 py-1 font-semibold ${
                          studentGroupFilter === g.id ? 'bg-amber-600 text-white' : 'bg-stone-100 text-stone-700'
                        }`}
                      >
                        {g.name}
                      </button>
                    ))}
                  </div>
                  <div className="flex gap-2">
                    {studentGroupFilter !== 'all' && (
                      <button
                        onClick={() => selectStudentsInGroup(studentGroupFilter)}
                        className="font-bold text-rose-700 underline"
                      >
                        全选本组
                      </button>
                    )}
                    {selectedStudentIds.length > 0 && (
                      <button
                        onClick={() => setSelectedStudentIds([])}
                        className="font-semibold text-stone-500 underline"
                      >
                        清空已选
                      </button>
                    )}
                  </div>
                </div>

                <div className="grid max-h-80 grid-cols-3 gap-2 overflow-y-auto sm:grid-cols-4 md:grid-cols-5">
                  {visibleStudents.map((s) => {
                    const checked = selectedStudentIds.includes(s.id);
                    return (
                      <button
                        key={s.id}
                        onClick={() => toggleStudent(s.id)}
                        className={`rounded-xl border px-2.5 py-2 text-left text-xs transition ${
                          checked
                            ? 'border-rose-500 bg-rose-50 font-bold text-rose-900'
                            : 'border-stone-200 bg-white text-stone-700 hover:border-rose-300'
                        }`}
                      >
                        <div className="font-mono text-[10px] opacity-60">#{s.student_no}</div>
                        <div className="truncate font-bold">{s.name}</div>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* SUBTAB 2: Weekly & Term Stats (Teacher-Only) */}
      {subTab === 'stats' && stats && (
        <div className="space-y-5">
          <div className="firefly-card rounded-3xl p-5">
            <h2 className="text-sm font-bold text-stone-900">小组成果汇总（含小组奖与组员个人红花）</h2>
            <div className="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
              {stats.group_summaries.map((g) => (
                <div
                  key={g.group_id}
                  className="rounded-2xl border border-stone-200 bg-stone-50/70 p-3.5"
                  style={{ borderTopWidth: 4, borderTopColor: g.color }}
                >
                  <div className="text-sm font-bold text-stone-900">{g.group_name}</div>
                  <div className="mt-2 flex items-baseline justify-between text-xs">
                    <span className="text-stone-500">本周</span>
                    <span className="font-mono text-base font-extrabold text-rose-600">{g.weekly_points}</span>
                  </div>
                  <div className="mt-1 flex items-baseline justify-between text-xs">
                    <span className="text-stone-500">学期</span>
                    <span className="font-mono font-bold text-stone-800">{g.term_points}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div className="firefly-card rounded-3xl p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-bold text-stone-900">个人红花明细（仅教师后台内部参考，大屏绝不公开排名）</h2>
              <span className="text-xs text-stone-400">按本学期累计排序 · 共 {stats.student_summaries.length} 人</span>
            </div>
            <div className="mt-3 grid max-h-96 grid-cols-2 gap-2 overflow-y-auto sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
              {stats.student_summaries.map((s) => (
                <div key={s.student_id} className="rounded-xl border border-stone-200 bg-white px-3 py-2 text-xs">
                  <div className="flex items-center justify-between text-[10px] text-stone-400">
                    <span className="font-mono">#{s.student_no}</span>
                    <span>{s.group_name || '-'}</span>
                  </div>
                  <div className="mt-0.5 font-bold text-stone-900">{s.student_name}</div>
                  <div className="mt-1 flex justify-between text-[11px]">
                    <span className="text-rose-600">周 +{s.weekly_points}</span>
                    <span className="font-semibold text-stone-600">期 {s.term_points}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* SUBTAB 3: History & Revoke */}
      {subTab === 'history' && (
        <div className="firefly-card space-y-4 rounded-3xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex gap-1.5">
              {[
                { id: 'all', label: '全部记录' },
                { id: 'group', label: '小组奖励' },
                { id: 'student', label: '个人奖励' },
              ].map((f) => (
                <button
                  key={f.id}
                  onClick={() => setHistoryFilter(f.id as typeof historyFilter)}
                  className={`rounded-xl px-3 py-1.5 text-xs font-bold ${
                    historyFilter === f.id ? 'bg-stone-900 text-white' : 'bg-stone-100 text-stone-700'
                  }`}
                >
                  {f.label}
                </button>
              ))}
            </div>
            <label className="inline-flex items-center gap-1.5 text-xs font-medium text-stone-600">
              <input
                type="checkbox"
                checked={includeRevoked}
                onChange={(e) => setIncludeRevoked(e.target.checked)}
              />
              显示已撤销记录
            </label>
          </div>

          <div className="divide-y divide-stone-100">
            {history.length === 0 ? (
              <div className="py-8 text-center text-xs text-stone-400">暂无激励流水记录</div>
            ) : (
              history.map((r) => (
                <div key={r.id} className={`flex flex-wrap items-center justify-between gap-3 py-3 text-xs ${r.revoked_at ? 'opacity-50' : ''}`}>
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="rounded-lg bg-rose-100 px-2 py-0.5 font-bold text-rose-700">
                      {r.target_type === 'group' ? '小组' : '个人'}
                    </span>
                    <span className="text-sm font-bold text-stone-900">{r.target_name}</span>
                    <span className="font-mono text-sm font-extrabold text-rose-600">+{r.points}</span>
                    <span className="rounded bg-stone-100 px-1.5 py-0.5 text-[11px] text-stone-600">
                      {CATEGORY_LABELS[r.category] || r.category}
                    </span>
                    <span className="text-stone-600">{r.reason}</span>
                    {r.revoked_at && (
                      <span className="rounded bg-rose-50 px-1.5 py-0.5 text-[10px] font-bold text-rose-700">
                        已撤销
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-3">
                    <span className="font-mono text-stone-400">
                      {new Date(r.created_at).toLocaleString()}
                    </span>
                    {!r.revoked_at && (
                      <button
                        onClick={() => handleRevoke(r)}
                        className="inline-flex items-center gap-1 rounded-lg border border-stone-200 bg-white px-2.5 py-1 font-semibold text-stone-600 hover:border-rose-300 hover:text-rose-700"
                      >
                        <RotateCcw className="h-3 w-3" />
                        撤销
                      </button>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {/* SUBTAB 4: Configurable Reward Rules */}
      {subTab === 'rules' && (
        <div className="space-y-4">
          <div className="firefly-card rounded-3xl p-5">
            <h2 className="text-sm font-bold text-stone-900">新增自定义激励规则</h2>
            <div className="mt-3 grid grid-cols-1 gap-2.5 md:grid-cols-12">
              <input
                value={ruleName}
                onChange={(e) => setRuleName(e.target.value)}
                placeholder="例如：午读安静自觉、坚持记录好词好句"
                className="rounded-xl border border-stone-300 px-3.5 py-2 text-xs md:col-span-5"
              />
              <select
                value={ruleCategory}
                onChange={(e) => setRuleCategory(e.target.value)}
                className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs md:col-span-2"
              >
                {Object.entries(CATEGORY_LABELS).map(([k, v]) => (
                  <option key={k} value={k}>
                    {v}
                  </option>
                ))}
              </select>
              <select
                value={ruleTarget}
                onChange={(e) => setRuleTarget(e.target.value as typeof ruleTarget)}
                className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs md:col-span-2"
              >
                <option value="both">个人与小组通用</option>
                <option value="student">仅个人</option>
                <option value="group">仅小组</option>
              </select>
              <input
                type="number"
                min={1}
                max={10}
                value={rulePoints}
                onChange={(e) => setRulePoints(Number(e.target.value))}
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs md:col-span-1"
              />
              <button
                onClick={handleAddRule}
                className="inline-flex items-center justify-center gap-1 rounded-xl bg-rose-600 px-3 py-2 text-xs font-bold text-white md:col-span-2"
              >
                <Plus className="h-3.5 w-3.5" />
                添加规则
              </button>
            </div>
          </div>

          <div className="space-y-2">
            {rules.map((r) => (
              <div key={r.id} className="firefly-card flex flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-3 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-bold text-stone-900">{r.name}</span>
                  <span className="rounded bg-rose-50 px-2 py-0.5 font-mono font-bold text-rose-700">
                    +{r.default_points}
                  </span>
                  <span className="rounded bg-stone-100 px-2 py-0.5 text-stone-600">
                    {CATEGORY_LABELS[r.category] || r.category}
                  </span>
                </div>
                <button
                  onClick={async () => {
                    await api.deleteRewardRule(r.id);
                    onToast(`已删除规则「${r.name}」`);
                    await loadAll();
                  }}
                  className="rounded-lg bg-rose-50 px-2 py-1 text-rose-700"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
