import { useMemo, useState } from 'react';
import { Download, Edit3, Flower2, Plus, Save, Trash2, Upload, UserPlus, X } from 'lucide-react';
import { api } from '../../api';
import type { ClassInfo, GroupInfo, StudentInfo } from '../../types';

interface Props {
  classInfo: ClassInfo;
  students: StudentInfo[];
  groups: GroupInfo[];
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const PRESET_COLORS = ['#d97706', '#ea580c', '#0d9488', '#2563eb', '#7c3aed', '#16a34a', '#db2777', '#475569'];

export function RosterManager({ classInfo, students, groups, onRefresh, onToast }: Props) {
  // Class info edit
  const [clsName, setClsName] = useState(classInfo.name);
  const [clsYear, setClsYear] = useState(classInfo.academic_year);
  const [clsMotto, setClsMotto] = useState(classInfo.motto);

  // Filters
  const [query, setQuery] = useState('');
  const [groupFilter, setGroupFilter] = useState('all');
  const [showInactive, setShowInactive] = useState(false);

  // New group
  const [newGroupName, setNewGroupName] = useState('');
  const [newGroupColor, setNewGroupColor] = useState('#0d9488');

  // New / Edit student
  const [editingStudent, setEditingStudent] = useState<StudentInfo | null>(null);
  const [formNo, setFormNo] = useState('');
  const [formName, setFormName] = useState('');
  const [formGender, setFormGender] = useState('M');
  const [formGroupId, setFormGroupId] = useState(groups[0]?.id ?? '');
  const [formActive, setFormActive] = useState(true);
  const [showAddForm, setShowAddForm] = useState(false);

  // CSV Import panel
  const [showCsvPanel, setShowCsvPanel] = useState(false);
  const [csvText, setCsvText] = useState('学号,姓名,性别,小组\n45,林星辰,男,晨光组\n46,陈诗语,女,向阳组');

  const filteredStudents = useMemo(() => {
    return students.filter((s) => {
      if (!showInactive && !s.active) return false;
      if (groupFilter !== 'all' && s.group_id !== groupFilter) return false;
      if (!query.trim()) return true;
      return s.name.includes(query.trim()) || s.student_no.includes(query.trim());
    });
  }, [students, groupFilter, query, showInactive]);

  const activeCount = useMemo(() => students.filter((s) => s.active).length, [students]);

  async function saveClassInfo() {
    try {
      await api.updateClass({
        name: clsName,
        grade: classInfo.grade,
        academic_year: clsYear,
        motto: clsMotto,
      });
      onToast('班级基本信息与班级寄语已保存，大屏已实时更新');
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存班级信息失败');
    }
  }

  async function handleAddGroup() {
    if (!newGroupName.trim()) return;
    try {
      await api.createGroup({ name: newGroupName.trim(), color: newGroupColor });
      setNewGroupName('');
      onToast(`已新增小组「${newGroupName.trim()}」`);
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '新增小组失败');
    }
  }

  async function handleDeleteGroup(g: GroupInfo) {
    try {
      await api.deleteGroup(g.id);
      if (groupFilter === g.id) setGroupFilter('all');
      onToast(`已删除小组「${g.name}」（学生名单和历史记录不受影响）`);
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '删除小组失败');
    }
  }

  function startEditStudent(s: StudentInfo) {
    setEditingStudent(s);
    setShowAddForm(false);
    setFormNo(s.student_no);
    setFormName(s.name);
    setFormGender(s.gender);
    setFormGroupId(s.group_id ?? '');
    setFormActive(s.active);
  }

  function startAddStudent() {
    setEditingStudent(null);
    setShowAddForm(true);
    const nextNo = String(students.length + 1).padStart(2, '0');
    setFormNo(nextNo);
    setFormName('');
    setFormGender('M');
    setFormGroupId(groups[0]?.id ?? '');
    setFormActive(true);
  }

  async function submitStudentForm() {
    if (!formNo.trim() || !formName.trim()) {
      onToast('请填写学号与学生姓名');
      return;
    }
    try {
      if (editingStudent) {
        await api.updateStudent(editingStudent.id, {
          student_no: formNo.trim(),
          name: formName.trim(),
          gender: formGender,
          group_id: formGroupId || null,
          active: formActive,
        });
        onToast(`已更新学生「${formName.trim()}」（稳定 ID ${editingStudent.id} 保持不变，历史记录完整保留）`);
        setEditingStudent(null);
      } else {
        await api.createStudent({
          student_no: formNo.trim(),
          name: formName.trim(),
          gender: formGender,
          group_id: formGroupId || null,
        });
        onToast(`已新增学生 #${formNo.trim()} ${formName.trim()}`);
        setShowAddForm(false);
      }
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存学生失败');
    }
  }

  async function handleImportCsv() {
    if (!csvText.trim()) return;
    try {
      const res = await api.importStudentsCsv(csvText);
      onToast(`CSV 名单导入成功：新增 ${res.created} 人，按学号更新 ${res.updated} 人`);
      setShowCsvPanel(false);
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : 'CSV 导入失败');
    }
  }

  async function handleExportCsv() {
    try {
      const csv = await api.exportStudentsCsv();
      const blob = new Blob(['\uFEFF' + csv], { type: 'text/csv;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${classInfo.name}_学生名单.csv`;
      a.click();
      URL.revokeObjectURL(url);
      onToast('已导出 UTF-8 CSV 学生名单');
    } catch (e) {
      onToast(e instanceof Error ? e.message : '导出失败');
    }
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-stone-900">
            统一学生名单与小组（在读 {activeCount} 人）
          </h1>
          <p className="text-sm text-stone-500">
            所有红花、作业、朗读与背诵记录均绑定唯一稳定 student_id；改名、改学号、换组或停用绝不破坏历史记录。
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={startAddStudent}
            className="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-3.5 py-2 text-xs font-bold text-white"
          >
            <UserPlus className="h-4 w-4" />
            新增学生
          </button>
          <button
            onClick={() => setShowCsvPanel((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-xs font-bold text-stone-700"
          >
            <Upload className="h-4 w-4" />
            CSV 批量导入
          </button>
          <button
            onClick={handleExportCsv}
            className="inline-flex items-center gap-1.5 rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-xs font-bold text-stone-700"
          >
            <Download className="h-4 w-4" />
            导出 CSV
          </button>
        </div>
      </div>

      {/* Class Info & Motto Bar */}
      <div className="firefly-card rounded-3xl p-4">
        <div className="text-xs font-bold text-stone-500">班级信息与大屏班级寄语</div>
        <div className="mt-2.5 grid grid-cols-1 gap-2.5 md:grid-cols-12">
          <input
            value={clsName}
            onChange={(e) => setClsName(e.target.value)}
            placeholder="班级名称"
            className="rounded-xl border border-stone-300 px-3 py-2 text-sm font-semibold md:col-span-3"
          />
          <input
            value={clsYear}
            onChange={(e) => setClsYear(e.target.value)}
            placeholder="学年学期"
            className="rounded-xl border border-stone-300 px-3 py-2 text-sm md:col-span-3"
          />
          <input
            value={clsMotto}
            onChange={(e) => setClsMotto(e.target.value)}
            placeholder="班级寄语（展示于今日看板顶部）"
            className="rounded-xl border border-stone-300 px-3 py-2 text-sm md:col-span-4"
          />
          <button
            onClick={saveClassInfo}
            className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-stone-800 px-3 py-2 text-xs font-bold text-white md:col-span-2"
          >
            <Save className="h-3.5 w-3.5" />
            保存班级信息
          </button>
        </div>
      </div>

      {/* CSV Import Drawer */}
      {showCsvPanel && (
        <div className="firefly-card rounded-3xl border-l-4 border-l-teal-600 p-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-bold text-stone-900">CSV 批量导入学生（格式：学号,姓名,性别,小组）</h2>
            <button onClick={() => setShowCsvPanel(false)} className="text-stone-400 hover:text-stone-700">
              <X className="h-4 w-4" />
            </button>
          </div>
          <p className="mt-1 text-xs text-stone-500">
            相同学号将原地更新姓名与小组（保留 student_id 与历史记录）；未存在的小组名称会自动创建。
          </p>
          <textarea
            rows={5}
            value={csvText}
            onChange={(e) => setCsvText(e.target.value)}
            className="mt-2.5 w-full rounded-xl border border-stone-300 bg-stone-50 p-3 font-mono text-xs"
          />
          <div className="mt-2.5 flex justify-end gap-2">
            <button
              onClick={() => setShowCsvPanel(false)}
              className="rounded-xl border border-stone-300 bg-white px-3 py-1.5 text-xs font-semibold text-stone-600"
            >
              取消
            </button>
            <button
              onClick={handleImportCsv}
              className="rounded-xl bg-teal-600 px-4 py-1.5 text-xs font-bold text-white"
            >
              确认导入
            </button>
          </div>
        </div>
      )}

      {/* Add / Edit Student Inline Card */}
      {(showAddForm || editingStudent) && (
        <div className="firefly-card rounded-3xl border-l-4 border-l-amber-500 p-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-bold text-stone-900">
              {editingStudent ? `编辑学生（ID: ${editingStudent.id}）` : '新增学生'}
            </h2>
            <button
              onClick={() => {
                setShowAddForm(false);
                setEditingStudent(null);
              }}
              className="text-stone-400 hover:text-stone-700"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
          <div className="mt-3 grid grid-cols-2 gap-3 md:grid-cols-6">
            <input
              value={formNo}
              onChange={(e) => setFormNo(e.target.value)}
              placeholder="学号（如 45）"
              className="rounded-xl border border-stone-300 px-3 py-2 text-sm"
            />
            <input
              value={formName}
              onChange={(e) => setFormName(e.target.value)}
              placeholder="学生姓名"
              className="rounded-xl border border-stone-300 px-3 py-2 text-sm"
            />
            <select
              value={formGender}
              onChange={(e) => setFormGender(e.target.value)}
              className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-sm"
            >
              <option value="M">男</option>
              <option value="F">女</option>
              <option value="U">未填写</option>
            </select>
            <select
              value={formGroupId}
              onChange={(e) => setFormGroupId(e.target.value)}
              className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-sm"
            >
              <option value="">暂未分组</option>
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
            </select>
            {editingStudent && (
              <label className="flex items-center gap-2 rounded-xl border border-stone-200 bg-stone-50 px-3 py-2 text-xs font-semibold text-stone-700">
                <input
                  type="checkbox"
                  checked={formActive}
                  onChange={(e) => setFormActive(e.target.checked)}
                />
                在读（取消即软停用）
              </label>
            )}
            <button
              onClick={submitStudentForm}
              className="rounded-xl bg-amber-600 px-4 py-2 text-sm font-bold text-white"
            >
              保存
            </button>
          </div>
        </div>
      )}

      {/* Groups Cards + Quick Add Group */}
      <div className="firefly-card rounded-3xl p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-sm font-bold text-stone-900">班级小组（点击卡片按组筛选）</div>
          <div className="flex items-center gap-2">
            <input
              value={newGroupName}
              onChange={(e) => setNewGroupName(e.target.value)}
              placeholder="新小组名..."
              className="w-32 rounded-xl border border-stone-300 px-2.5 py-1 text-xs"
            />
            <select
              value={newGroupColor}
              onChange={(e) => setNewGroupColor(e.target.value)}
              className="rounded-xl border border-stone-300 bg-white px-2 py-1 text-xs"
            >
              {PRESET_COLORS.map((c) => (
                <option key={c} value={c}>
                  {c}
                </option>
              ))}
            </select>
            <button
              onClick={handleAddGroup}
              className="inline-flex items-center gap-1 rounded-xl bg-stone-800 px-2.5 py-1.5 text-xs font-bold text-white"
            >
              <Plus className="h-3.5 w-3.5" />
              建组
            </button>
          </div>
        </div>
        <div className="mt-3 grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-6">
          {groups.map((g) => (
            <div
              key={g.id}
              onClick={() => setGroupFilter(groupFilter === g.id ? 'all' : g.id)}
              className={`cursor-pointer rounded-2xl border p-3 transition ${
                groupFilter === g.id
                  ? 'border-amber-500 bg-amber-50/70 ring-1 ring-amber-400'
                  : 'border-stone-200 bg-stone-50/60 hover:border-amber-300'
              }`}
            >
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-1.5">
                  <span className="h-3 w-3 rounded-full" style={{ backgroundColor: g.color }} />
                  <span className="text-sm font-bold text-stone-900">{g.name}</span>
                </div>
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    handleDeleteGroup(g);
                  }}
                  title="删除小组"
                  className="text-stone-400 hover:text-rose-600"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
              <div className="mt-1 text-xs text-stone-500">{g.member_count} 名在读学生</div>
            </div>
          ))}
        </div>
      </div>

      {/* Search & Filter Row */}
      <div className="flex flex-wrap items-center gap-3">
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="按学号或姓名搜索..."
          className="w-64 rounded-xl border border-stone-300 bg-white px-3.5 py-2 text-sm"
        />
        <label className="inline-flex items-center gap-1.5 text-xs font-medium text-stone-600">
          <input
            type="checkbox"
            checked={showInactive}
            onChange={(e) => setShowInactive(e.target.checked)}
          />
          显示已停用学生
        </label>
        {groupFilter !== 'all' && (
          <button
            onClick={() => setGroupFilter('all')}
            className="text-xs font-semibold text-amber-700 underline"
          >
            显示全部学生
          </button>
        )}
      </div>

      {/* Students Grid */}
      <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
        {filteredStudents.map((s) => (
          <div
            key={s.id}
            className={`firefly-card flex flex-col justify-between rounded-2xl p-3 ${
              !s.active ? 'opacity-55' : ''
            }`}
          >
            <div>
              <div className="flex items-center justify-between text-xs text-stone-400">
                <span className="font-mono">#{s.student_no}</span>
                <span className="truncate">{s.group_name || '未分组'}</span>
              </div>
              <div className="mt-1 flex items-center justify-between">
                <span className="text-base font-bold text-stone-900">{s.name}</span>
                <button
                  onClick={() => startEditStudent(s)}
                  title="编辑姓名/学号/小组"
                  className="rounded-lg p-1 text-stone-400 hover:bg-stone-100 hover:text-stone-800"
                >
                  <Edit3 className="h-3.5 w-3.5" />
                </button>
              </div>
              {!s.active && (
                <span className="mt-1 inline-block rounded bg-stone-200 px-1.5 py-0.5 text-[10px] text-stone-600">
                  已停用（历史保留）
                </span>
              )}
            </div>
            {s.active && (
              <button
                onClick={async () => {
                  await api.grantReward({
                    target_type: 'student',
                    student_id: s.id,
                    points: 1,
                    reason: '课堂专注认真',
                  });
                  onToast(`已给 ${s.name} 发放 +1 朵小红花`);
                  await onRefresh();
                }}
                className="mt-2.5 inline-flex items-center justify-center gap-1 rounded-xl bg-rose-50 py-1.5 text-xs font-bold text-rose-700 hover:bg-rose-100"
              >
                <Flower2 className="h-3.5 w-3.5" />
                +1 红花
              </button>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
