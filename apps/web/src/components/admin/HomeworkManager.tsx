import { useEffect, useMemo, useState } from 'react';
import {
  BookOpen,
  CheckCircle2,
  ClipboardList,
  Edit3,
  Paperclip,
  Plus,
  Trash2,
  UserSearch,
} from 'lucide-react';
import { api, getApiOrigin } from '../../api';
import type {
  Assignment,
  AssignmentSubmissionRow,
  GroupInfo,
  StudentHomeworkHistory,
  StudentInfo,
  Subject,
  SubmissionStatus,
} from '../../types';

interface Props {
  students: StudentInfo[];
  groups: GroupInfo[];
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const STATUS_META: Record<SubmissionStatus, { label: string; badge: string; btn: string }> = {
  submitted: {
    label: '已交',
    badge: 'bg-emerald-100 text-emerald-800',
    btn: 'bg-emerald-600 text-white',
  },
  makeup: {
    label: '补交',
    badge: 'bg-sky-100 text-sky-800',
    btn: 'bg-sky-600 text-white',
  },
  missing: {
    label: '未交',
    badge: 'bg-rose-100 text-rose-800',
    btn: 'bg-rose-600 text-white',
  },
  excused: {
    label: '请假',
    badge: 'bg-amber-100 text-amber-800',
    btn: 'bg-amber-600 text-white',
  },
  pending: {
    label: '待登记',
    badge: 'bg-stone-200 text-stone-700',
    btn: 'bg-stone-600 text-white',
  },
};

const STATUS_ORDER: SubmissionStatus[] = ['submitted', 'makeup', 'missing', 'excused', 'pending'];

export function HomeworkManager({ students, groups, onRefresh, onToast }: Props) {
  const [subTab, setSubTab] = useState<'checkin' | 'publish' | 'student_history'>('checkin');
  const [assignments, setAssignments] = useState<Assignment[]>([]);
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [dateFilter, setDateFilter] = useState('');
  const [selectedAsgId, setSelectedAsgId] = useState<string>('');
  const [submissions, setSubmissions] = useState<AssignmentSubmissionRow[]>([]);
  const [groupFilter, setGroupFilter] = useState<string>('all');
  const [selectedStudentIds, setSelectedStudentIds] = useState<string[]>([]);
  const [batchNote, setBatchNote] = useState('');

  // Publish / Edit assignment form
  const [editId, setEditId] = useState<string | null>(null);
  const [subjectId, setSubjectId] = useState('sub-cn');
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [assignDate, setAssignDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [dueAt, setDueAt] = useState('明日 08:20');
  const [attachment, setAttachment] = useState<{ filename: string; data_base64: string } | null>(null);

  // Single-student history query
  const [historyStudentId, setHistoryStudentId] = useState(() => students[0]?.id ?? 'stu-01');
  const [studentHistory, setStudentHistory] = useState<StudentHomeworkHistory | null>(null);

  async function loadBase() {
    const [asgs, tt] = await Promise.all([
      api.getAssignments({ date: dateFilter || undefined }),
      api.getTimetable(),
    ]);
    setAssignments(asgs);
    setSubjects(tt.subjects);
    if (asgs.length > 0 && !asgs.some((a) => a.id === selectedAsgId)) {
      setSelectedAsgId(asgs[0].id);
    }
    if (tt.subjects.length > 0 && !tt.subjects.some((s) => s.id === subjectId)) {
      setSubjectId(tt.subjects[0].id);
    }
  }

  async function loadSubmissions(asgId: string) {
    if (!asgId) return;
    const rows = await api.getAssignmentSubmissions(asgId);
    setSubmissions(rows);
  }

  useEffect(() => {
    loadBase().catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dateFilter]);

  useEffect(() => {
    if (selectedAsgId) {
      loadSubmissions(selectedAsgId).catch(() => {});
      setSelectedStudentIds([]);
    }
  }, [selectedAsgId]);

  useEffect(() => {
    if (subTab === 'student_history' && historyStudentId) {
      api
        .getStudentHomeworkHistory(historyStudentId)
        .then(setStudentHistory)
        .catch(() => {});
    }
  }, [subTab, historyStudentId]);

  const currentAsg = useMemo(
    () => assignments.find((a) => a.id === selectedAsgId) ?? null,
    [assignments, selectedAsgId],
  );

  const visibleSubmissions = useMemo(() => {
    if (groupFilter === 'all') return submissions;
    return submissions.filter((s) => s.group_id === groupFilter);
  }, [submissions, groupFilter]);

  function handleFileChange(file: File | null) {
    if (!file) {
      setAttachment(null);
      return;
    }
    if (file.size > 5 * 1024 * 1024) {
      onToast('附件超过 5MB 上限，请选择较小文件');
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setAttachment({ filename: file.name, data_base64: reader.result });
      }
    };
    reader.readAsDataURL(file);
  }

  async function saveAssignment() {
    if (!title.trim()) {
      onToast('请填写作业标题');
      return;
    }
    try {
      if (editId) {
        const existing = assignments.find((a) => a.id === editId);
        await api.updateAssignment(editId, {
          subject_id: subjectId,
          title: title.trim(),
          description: description.trim(),
          assign_date: assignDate,
          due_at: dueAt.trim(),
          attachment_path: existing?.attachment_path ?? null,
          attachment,
        });
        onToast('作业已更新并同步到大屏今日作业区');
        setEditId(null);
      } else {
        const created = await api.createAssignment({
          subject_id: subjectId,
          title: title.trim(),
          description: description.trim(),
          assign_date: assignDate,
          due_at: dueAt.trim(),
          attachment,
        });
        setSelectedAsgId(created.id);
        onToast(`已发布 ${created.subject_name} 作业「${created.title}」（大屏仅展示作业要求）`);
      }
      setTitle('');
      setDescription('');
      setAttachment(null);
      setSubTab('checkin');
      await loadBase();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存作业失败');
    }
  }

  async function updateSingleStatus(studentId: string, status: SubmissionStatus) {
    if (!selectedAsgId) return;
    try {
      await api.batchUpdateSubmissions(selectedAsgId, {
        student_ids: [studentId],
        status,
        note: batchNote || undefined,
      });
      await Promise.all([loadSubmissions(selectedAsgId), loadBase(), onRefresh()]);
    } catch (e) {
      onToast(e instanceof Error ? e.message : '登记失败');
    }
  }

  async function runBatchUpdate(
    status: SubmissionStatus,
    scope: 'selected' | 'group' | 'all',
  ) {
    if (!selectedAsgId) return;
    if (scope === 'selected' && selectedStudentIds.length === 0) {
      onToast('请先勾选要批量登记的学生');
      return;
    }
    try {
      const res = await api.batchUpdateSubmissions(selectedAsgId, {
        student_ids: scope === 'selected' ? selectedStudentIds : undefined,
        group_id: scope === 'group' && groupFilter !== 'all' ? groupFilter : undefined,
        all_active: scope === 'all',
        status,
        note: batchNote || undefined,
      });
      onToast(`已批量登记 ${res.updated} 名学生为「${STATUS_META[status].label}」`);
      if (scope === 'selected') setSelectedStudentIds([]);
      await Promise.all([loadSubmissions(selectedAsgId), loadBase(), onRefresh()]);
    } catch (e) {
      onToast(e instanceof Error ? e.message : '批量登记失败');
    }
  }

  function startEditAssignment(a: Assignment) {
    setEditId(a.id);
    setSubjectId(a.subject_id);
    setTitle(a.title);
    setDescription(a.description);
    setAssignDate(a.assign_date);
    setDueAt(a.due_at);
    setAttachment(null);
    setSubTab('publish');
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-stone-900">作业发布与五态收交登记</h1>
          <p className="text-sm text-stone-500">
            支持按日期/学科发布作业与本地受控附件、按名单或小组批量登记五态（待登记/已交/未交/补交/请假）及单生历史查询；学生大屏严格不公示未交学生名单。
          </p>
        </div>
        <button
          onClick={() => {
            setEditId(null);
            setSubTab('publish');
          }}
          className="inline-flex items-center gap-1.5 rounded-xl bg-teal-600 px-4 py-2.5 text-xs font-bold text-white"
        >
          <Plus className="h-4 w-4" />
          发布新作业
        </button>
      </div>

      {/* Sub-tabs */}
      <div className="flex flex-wrap gap-2">
        {[
          { id: 'checkin', label: `作业列表与五态批量登记 (${assignments.length})`, icon: ClipboardList },
          { id: 'publish', label: editId ? '编辑作业' : '发布新作业（含附件）', icon: BookOpen },
          { id: 'student_history', label: '单个学生历史作业查询', icon: UserSearch },
        ].map((t) => {
          const Icon = t.icon;
          return (
            <button
              key={t.id}
              onClick={() => setSubTab(t.id as typeof subTab)}
              className={`inline-flex items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-bold transition ${
                subTab === t.id
                  ? 'bg-teal-600 text-white'
                  : 'border border-stone-200 bg-white text-stone-700 hover:bg-teal-50'
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* SUBTAB 1: Assignment List & 5-State Batch Check-in */}
      {subTab === 'checkin' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          {/* Left: Assignment Picker */}
          <div className="space-y-3 lg:col-span-4">
            <div className="flex items-center gap-2">
              <input
                type="date"
                value={dateFilter}
                onChange={(e) => setDateFilter(e.target.value)}
                className="flex-1 rounded-xl border border-stone-300 bg-white px-3 py-1.5 text-xs"
              />
              {dateFilter && (
                <button
                  onClick={() => setDateFilter('')}
                  className="text-xs font-semibold text-teal-700 underline"
                >
                  全部日期
                </button>
              )}
            </div>

            <div className="space-y-2.5">
              {assignments.map((a) => {
                const active = a.id === selectedAsgId;
                return (
                  <div
                    key={a.id}
                    onClick={() => setSelectedAsgId(a.id)}
                    className={`cursor-pointer rounded-2xl border p-3.5 transition ${
                      active
                        ? 'border-teal-500 bg-teal-50/70 ring-1 ring-teal-400'
                        : 'firefly-card hover:border-teal-300'
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <span className="rounded bg-teal-100 px-1.5 py-0.5 text-[11px] font-bold text-teal-900">
                          {a.subject_name}
                        </span>
                        <span className="ml-1.5 font-mono text-[11px] text-stone-400">{a.assign_date}</span>
                        <div className="mt-1 text-sm font-bold text-stone-900">{a.title}</div>
                      </div>
                      <div className="flex gap-1">
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            startEditAssignment(a);
                          }}
                          className="rounded-lg p-1 text-stone-400 hover:bg-white hover:text-stone-800"
                        >
                          <Edit3 className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={async (e) => {
                            e.stopPropagation();
                            await api.deleteAssignment(a.id);
                            onToast(`已删除作业「${a.title}」`);
                            await loadBase();
                            await onRefresh();
                          }}
                          className="rounded-lg p-1 text-stone-400 hover:bg-rose-50 hover:text-rose-700"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                    <div className="mt-2 flex flex-wrap gap-1 text-[11px]">
                      <span className="rounded bg-emerald-100 px-1.5 py-0.5 font-bold text-emerald-800">
                        已交 {a.submitted_count}
                      </span>
                      {a.makeup_count > 0 && (
                        <span className="rounded bg-sky-100 px-1.5 py-0.5 font-bold text-sky-800">
                          补交 {a.makeup_count}
                        </span>
                      )}
                      {a.missing_count > 0 && (
                        <span className="rounded bg-rose-100 px-1.5 py-0.5 font-bold text-rose-800">
                          未交 {a.missing_count}
                        </span>
                      )}
                      {a.excused_count > 0 && (
                        <span className="rounded bg-amber-100 px-1.5 py-0.5 font-bold text-amber-800">
                          请假 {a.excused_count}
                        </span>
                      )}
                      <span className="rounded bg-stone-200 px-1.5 py-0.5 text-stone-700">
                        待登 {a.pending_count}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* Right: 5-State Batch Check-in Board */}
          <div className="firefly-card space-y-4 rounded-3xl p-5 lg:col-span-8">
            {!currentAsg ? (
              <div className="py-10 text-center text-sm text-stone-400">请选择左侧一项作业开始收交登记</div>
            ) : (
              <>
                <div className="flex flex-wrap items-start justify-between gap-3 border-b border-stone-200 pb-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="rounded-lg bg-teal-100 px-2 py-0.5 text-xs font-bold text-teal-900">
                        {currentAsg.subject_name}
                      </span>
                      <h2 className="text-lg font-extrabold text-stone-900">{currentAsg.title}</h2>
                    </div>
                    <p className="mt-1 text-xs text-stone-600">{currentAsg.description}</p>
                    {currentAsg.attachment_path && (
                      <a
                        href={`${getApiOrigin()}/api/media/${currentAsg.attachment_path}`}
                        target="_blank"
                        rel="noreferrer"
                        className="mt-1.5 inline-flex items-center gap-1 rounded-lg bg-amber-50 px-2.5 py-1 text-xs font-semibold text-amber-800 hover:underline"
                      >
                        <Paperclip className="h-3.5 w-3.5" />
                        查看本地受控附件：{currentAsg.attachment_path.replace(/^assignments\//, '')}
                      </a>
                    )}
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    <button
                      onClick={() => runBatchUpdate('submitted', 'all')}
                      className="inline-flex items-center gap-1 rounded-xl bg-emerald-600 px-3 py-1.5 text-xs font-bold text-white"
                    >
                      <CheckCircle2 className="h-3.5 w-3.5" />
                      全班一键已交
                    </button>
                    {groupFilter !== 'all' && (
                      <button
                        onClick={() => runBatchUpdate('submitted', 'group')}
                        className="rounded-xl bg-teal-600 px-3 py-1.5 text-xs font-bold text-white"
                      >
                        本组一键已交
                      </button>
                    )}
                  </div>
                </div>

                {/* Group Filter + Multi-select Batch Bar */}
                <div className="space-y-2.5">
                  <div className="flex flex-wrap items-center gap-1.5 text-xs">
                    <button
                      onClick={() => setGroupFilter('all')}
                      className={`rounded-lg px-2.5 py-1 font-bold ${
                        groupFilter === 'all' ? 'bg-stone-900 text-white' : 'bg-stone-100 text-stone-700'
                      }`}
                    >
                      全部 ({submissions.length})
                    </button>
                    {groups.map((g) => (
                      <button
                        key={g.id}
                        onClick={() => setGroupFilter(g.id)}
                        className={`rounded-lg px-2.5 py-1 font-bold ${
                          groupFilter === g.id ? 'bg-stone-900 text-white' : 'bg-stone-100 text-stone-700'
                        }`}
                      >
                        {g.name}
                      </button>
                    ))}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-stone-50 p-2.5 text-xs">
                    <span className="font-bold text-stone-700">
                      批量勾选 ({selectedStudentIds.length}人)：
                    </span>
                    {STATUS_ORDER.map((st) => (
                      <button
                        key={st}
                        onClick={() => runBatchUpdate(st, 'selected')}
                        className={`rounded-lg px-2.5 py-1 font-bold ${STATUS_META[st].badge}`}
                      >
                        设为{STATUS_META[st].label}
                      </button>
                    ))}
                    <input
                      value={batchNote}
                      onChange={(e) => setBatchNote(e.target.value)}
                      placeholder="可选备注（如：病假/晚托补交）"
                      className="min-w-[140px] flex-1 rounded-lg border border-stone-200 bg-white px-2.5 py-1 text-xs"
                    />
                  </div>
                </div>

                {/* Student 5-State Check-in Cards */}
                <div className="grid max-h-[460px] grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-2">
                  {visibleSubmissions.map((row) => {
                    const checked = selectedStudentIds.includes(row.student_id);
                    return (
                      <div
                        key={row.student_id}
                        className={`flex flex-col gap-2 rounded-2xl border p-3 ${
                          checked ? 'border-teal-500 bg-teal-50/40' : 'border-stone-200 bg-white'
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <label className="flex cursor-pointer items-center gap-2 text-sm font-bold text-stone-900">
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() =>
                                setSelectedStudentIds((prev) =>
                                  prev.includes(row.student_id)
                                    ? prev.filter((x) => x !== row.student_id)
                                    : [...prev, row.student_id],
                                )
                              }
                            />
                            <span className="font-mono text-xs text-stone-400">#{row.student_no}</span>
                            <span>{row.student_name}</span>
                            <span className="text-[11px] font-normal text-stone-400">{row.group_name}</span>
                          </label>
                          <span className={`rounded-md px-2 py-0.5 text-[11px] font-bold ${STATUS_META[row.status].badge}`}>
                            {STATUS_META[row.status].label}
                          </span>
                        </div>
                        <div className="grid grid-cols-5 gap-1">
                          {STATUS_ORDER.map((st) => (
                            <button
                              key={st}
                              onClick={() => updateSingleStatus(row.student_id, st)}
                              className={`rounded-lg py-1 text-[11px] font-bold transition ${
                                row.status === st
                                  ? STATUS_META[st].btn
                                  : 'bg-stone-100 text-stone-600 hover:bg-stone-200'
                              }`}
                            >
                              {STATUS_META[st].label}
                            </button>
                          ))}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </div>
        </div>
      )}

      {/* SUBTAB 2: Publish / Edit Assignment + Controlled Local Attachment */}
      {subTab === 'publish' && (
        <div className="firefly-card max-w-3xl space-y-4 rounded-3xl p-6">
          <h2 className="text-base font-bold text-stone-900">
            {editId ? '编辑作业内容' : '按日期与学科发布作业'}
          </h2>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div>
              <label className="block text-xs font-semibold text-stone-500">布置日期</label>
              <input
                type="date"
                value={assignDate}
                onChange={(e) => setAssignDate(e.target.value)}
                className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2 text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold text-stone-500">学科</label>
              <select
                value={subjectId}
                onChange={(e) => setSubjectId(e.target.value)}
                className="mt-1 w-full rounded-xl border border-stone-300 bg-white px-3 py-2 text-sm font-semibold"
              >
                {subjects.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-semibold text-stone-500">截止时间</label>
              <input
                value={dueAt}
                onChange={(e) => setDueAt(e.target.value)}
                placeholder="例如：明日 08:20"
                className="mt-1 w-full rounded-xl border border-stone-300 px-3 py-2 text-sm"
              />
            </div>
          </div>

          <div>
            <label className="block text-xs font-semibold text-stone-500">作业标题</label>
            <input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="例如：《爬山虎的脚》生字词听写准备与观察日记"
              className="mt-1 w-full rounded-xl border border-stone-300 px-3.5 py-2.5 text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-stone-500">具体作业要求（展示于学生大屏今日作业区）</label>
            <textarea
              rows={3}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="分条写出清晰要求，方便学生抄记..."
              className="mt-1 w-full rounded-xl border border-stone-300 px-3.5 py-2.5 text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-semibold text-stone-500">
              作业附件（受控本地存储，支持图片 / PDF / 文本，上限 5MB）
            </label>
            <input
              type="file"
              onChange={(e) => handleFileChange(e.target.files?.[0] ?? null)}
              className="mt-1 block w-full text-xs text-stone-600 file:mr-3 file:rounded-xl file:border-0 file:bg-amber-50 file:px-3 file:py-2 file:text-xs file:font-bold file:text-amber-800"
            />
            {attachment && (
              <div className="mt-1 text-xs font-semibold text-teal-700">
                已选择附件：{attachment.filename}
              </div>
            )}
          </div>

          <div className="flex justify-end gap-2">
            <button
              onClick={() => {
                setEditId(null);
                setSubTab('checkin');
              }}
              className="rounded-xl border border-stone-300 bg-white px-4 py-2 text-sm font-semibold text-stone-600"
            >
              取消
            </button>
            <button
              onClick={saveAssignment}
              className="rounded-xl bg-teal-600 px-5 py-2 text-sm font-bold text-white"
            >
              {editId ? '保存修改' : '发布作业'}
            </button>
          </div>
        </div>
      )}

      {/* SUBTAB 3: Single-Student Homework History */}
      {subTab === 'student_history' && (
        <div className="firefly-card space-y-4 rounded-3xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <label className="text-sm font-bold text-stone-900">选择学生查询历史作业：</label>
              <select
                value={historyStudentId}
                onChange={(e) => setHistoryStudentId(e.target.value)}
                className="rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-sm font-semibold"
              >
                {students.map((s) => (
                  <option key={s.id} value={s.id}>
                    #{s.student_no} {s.name}（{s.group_name || '未分组'}）
                  </option>
                ))}
              </select>
            </div>
            {studentHistory && (
              <div className="flex flex-wrap gap-1.5 text-xs font-bold">
                <span className="rounded-lg bg-emerald-100 px-2.5 py-1 text-emerald-800">
                  已交 {studentHistory.submitted}
                </span>
                <span className="rounded-lg bg-sky-100 px-2.5 py-1 text-sky-800">
                  补交 {studentHistory.makeup}
                </span>
                <span className="rounded-lg bg-rose-100 px-2.5 py-1 text-rose-800">
                  未交 {studentHistory.missing}
                </span>
                <span className="rounded-lg bg-amber-100 px-2.5 py-1 text-amber-800">
                  请假 {studentHistory.excused}
                </span>
                <span className="rounded-lg bg-stone-200 px-2.5 py-1 text-stone-700">
                  待登 {studentHistory.pending}
                </span>
              </div>
            )}
          </div>

          {studentHistory && (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-stone-200 text-stone-500">
                  <tr>
                    <th className="py-2 pr-3">布置日期</th>
                    <th className="py-2 pr-3">学科</th>
                    <th className="py-2 pr-3">作业名称</th>
                    <th className="py-2 pr-3">收交状态</th>
                    <th className="py-2">备注 / 登记时间</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-stone-100">
                  {studentHistory.items.map((item) => (
                    <tr key={item.assignment_id}>
                      <td className="py-2.5 pr-3 font-mono text-stone-500">{item.assign_date}</td>
                      <td className="py-2.5 pr-3 font-bold text-teal-800">{item.subject_name}</td>
                      <td className="py-2.5 pr-3 font-semibold text-stone-900">{item.title}</td>
                      <td className="py-2.5 pr-3">
                        <span className={`rounded-md px-2 py-0.5 font-bold ${STATUS_META[item.status].badge}`}>
                          {STATUS_META[item.status].label}
                        </span>
                      </td>
                      <td className="py-2.5 text-stone-500">
                        {item.note || (item.updated_at ? new Date(item.updated_at).toLocaleString() : '—')}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
