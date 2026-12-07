import { useEffect, useState } from 'react';
import { Calendar, Clock, Download, Plus, Save, Trash2, Upload } from 'lucide-react';
import { api } from '../../api';
import type { ScheduleSnapshot, Subject, TimeSlot, TimetableBundle } from '../../types';

interface Props {
  schedule: ScheduleSnapshot;
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const WEEKDAYS = [
  { num: 1, label: '星期一' },
  { num: 2, label: '星期二' },
  { num: 3, label: '星期三' },
  { num: 4, label: '星期四' },
  { num: 5, label: '星期五' },
];

export function TimetableManager({ schedule, onRefresh, onToast }: Props) {
  const [bundle, setBundle] = useState<TimetableBundle | null>(null);
  const [subTab, setSubTab] = useState<'grid' | 'slots' | 'subjects' | 'overrides' | 'io'>('grid');
  const [parityMode, setParityMode] = useState<'all' | 'odd' | 'even'>('all');
  const [termStart, setTermStart] = useState('2026-09-01');

  // New time slot form
  const [slotName, setSlotName] = useState('');
  const [slotStart, setSlotStart] = useState('15:45');
  const [slotEnd, setSlotEnd] = useState('16:25');
  const [slotOrder, setSlotOrder] = useState(8);

  // New/Edit subject form
  const [editSubId, setEditSubId] = useState<string | undefined>(undefined);
  const [subName, setSubName] = useState('');
  const [subShort, setSubShort] = useState('');
  const [subColor, setSubColor] = useState('#d97706');
  const [subPrep, setSubPrep] = useState('');

  // Override form
  const [ovDate, setOvDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [ovType, setOvType] = useState<'replace_subject' | 'cancel' | 'holiday'>('replace_subject');
  const [ovSlotId, setOvSlotId] = useState('slot-1');
  const [ovSubId, setOvSubId] = useState('sub-cn');
  const [ovNote, setOvNote] = useState('');

  // Import text
  const [importText, setImportText] = useState('');
  const [importFormat, setImportFormat] = useState<'csv' | 'json'>('csv');

  async function loadBundle() {
    const b = await api.getTimetable();
    setBundle(b);
    setTermStart(b.term_start_date);
    if (b.time_slots.length > 0 && !b.time_slots.some((s) => s.id === ovSlotId)) {
      setOvSlotId(b.time_slots[0].id);
    }
    if (b.subjects.length > 0 && !b.subjects.some((s) => s.id === ovSubId)) {
      setOvSubId(b.subjects[0].id);
    }
    setSlotOrder(b.time_slots.length + 1);
  }

  useEffect(() => {
    loadBundle().catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!bundle) {
    return <div className="p-6 text-sm text-stone-500">正在加载课程表与作息配置...</div>;
  }

  function findCellSubjectId(weekday: number, slotId: string): string {
    const exact = bundle!.entries.find(
      (e) => e.weekday === weekday && e.time_slot_id === slotId && e.week_parity === parityMode,
    );
    return exact ? exact.subject_id : '';
  }

  async function handleCellChange(weekday: number, slotId: string, subjectId: string) {
    try {
      await api.upsertTimetableCell({
        weekday,
        week_parity: parityMode,
        time_slot_id: slotId,
        subject_id: subjectId || null,
        room: '四(1)教室',
      });
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '更新课表失败');
    }
  }

  async function saveTermStart() {
    try {
      await api.setTermStartDate(termStart);
      onToast(`开学第一周基准日期已设为 ${termStart}，单双周将自动据此计算`);
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存失败');
    }
  }

  async function saveSubject() {
    if (!subName.trim()) return;
    try {
      await api.upsertSubject({
        id: editSubId,
        name: subName.trim(),
        short_name: subShort.trim() || subName.trim().slice(0, 1),
        color: subColor,
        prep_note: subPrep.trim(),
      });
      setEditSubId(undefined);
      setSubName('');
      setSubShort('');
      setSubPrep('');
      onToast('学科与课前准备提醒已保存');
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存学科失败');
    }
  }

  function startEditSubject(s: Subject) {
    setEditSubId(s.id);
    setSubName(s.name);
    setSubShort(s.short_name);
    setSubColor(s.color);
    setSubPrep(s.prep_note);
  }

  async function saveTimeSlot(existing?: TimeSlot) {
    try {
      if (existing) {
        await api.upsertTimeSlot(existing);
      } else {
        if (!slotName.trim()) return;
        await api.upsertTimeSlot({
          name: slotName.trim(),
          slot_type: 'class',
          start_time: slotStart,
          end_time: slotEnd,
          sort_order: slotOrder,
        });
        setSlotName('');
      }
      onToast('作息时间段已保存并同步大屏');
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '保存作息失败');
    }
  }

  async function createOverride() {
    try {
      await api.createOverride({
        override_date: ovDate,
        time_slot_id: ovType === 'holiday' ? '__all__' : ovSlotId,
        override_type: ovType,
        subject_id: ovType === 'replace_subject' ? ovSubId : null,
        note: ovNote.trim() || (ovType === 'holiday' ? '节假日 / 特殊停课日' : '临时调课'),
      });
      setOvNote('');
      onToast('临时调课 / 节假日覆盖已生效');
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '添加调课失败');
    }
  }

  async function exportJson() {
    const data = await api.exportTimetableJson();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'firefly-class-timetable.json';
    a.click();
    URL.revokeObjectURL(url);
    onToast('已导出完整 JSON 课表与作息配置');
  }

  async function exportCsv() {
    const csv = await api.exportTimetableCsv();
    const blob = new Blob(['\uFEFF' + csv], { type: 'text/csv;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'firefly-class-timetable.csv';
    a.click();
    URL.revokeObjectURL(url);
    onToast('已导出 UTF-8 CSV 周课表');
  }

  async function handleImport() {
    if (!importText.trim()) return;
    try {
      if (importFormat === 'csv') {
        const res = await api.importTimetableCsv(importText);
        onToast(`CSV 课表导入成功：已更新 ${res.imported} 节排课`);
      } else {
        const parsed = JSON.parse(importText) as TimetableBundle;
        const res = await api.importTimetableJson(parsed);
        onToast(`JSON 课表导入成功：共 ${res.entries} 条排课记录`);
      }
      setImportText('');
      await loadBundle();
      await onRefresh();
    } catch (e) {
      onToast(e instanceof Error ? e.message : '导入失败，请检查格式');
    }
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-extrabold text-stone-900">课程表、作息、单双周与临时调课</h1>
          <p className="text-sm text-stone-500">
            当前判定：第 <strong>{schedule.week_number}</strong> 周（<strong>{schedule.week_parity_label}</strong>）·{' '}
            {schedule.date} {schedule.weekday_label} · {schedule.phase_label}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <span className="text-xs font-semibold text-stone-600">开学基准日：</span>
          <input
            type="date"
            value={termStart}
            onChange={(e) => setTermStart(e.target.value)}
            className="rounded-xl border border-stone-300 bg-white px-2.5 py-1.5 text-xs"
          />
          <button
            onClick={saveTermStart}
            className="rounded-xl bg-stone-800 px-3 py-1.5 text-xs font-bold text-white"
          >
            保存
          </button>
        </div>
      </div>

      {/* Sub-tabs */}
      <div className="flex flex-wrap gap-2">
        {[
          { id: 'grid', label: '周课表网格（含单双周）' },
          { id: 'overrides', label: `临时调课与节假日 (${bundle.overrides.length})` },
          { id: 'slots', label: `作息时间段 (${bundle.time_slots.length})` },
          { id: 'subjects', label: `学科与课前准备 (${bundle.subjects.length})` },
          { id: 'io', label: 'JSON / CSV 导入导出' },
        ].map((t) => (
          <button
            key={t.id}
            onClick={() => setSubTab(t.id as typeof subTab)}
            className={`rounded-xl px-3.5 py-2 text-xs font-bold transition ${
              subTab === t.id
                ? 'bg-amber-600 text-white'
                : 'border border-stone-200 bg-white text-stone-700 hover:bg-amber-50'
            }`}
          >
            {t.label}
          </button>
        ))}
      </div>

      {/* Sub-tab 1: Weekly Grid */}
      {subTab === 'grid' && (
        <div className="firefly-card rounded-3xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <span className="text-xs font-bold text-stone-600">当前编辑周类型：</span>
              {[
                { id: 'all', label: '全周通用（默认）' },
                { id: 'odd', label: '仅单周覆盖' },
                { id: 'even', label: '仅双周覆盖' },
              ].map((p) => (
                <button
                  key={p.id}
                  onClick={() => setParityMode(p.id as typeof parityMode)}
                  className={`rounded-lg px-3 py-1 text-xs font-bold ${
                    parityMode === p.id ? 'bg-stone-900 text-amber-300' : 'bg-stone-100 text-stone-700'
                  }`}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <span className="text-xs text-stone-500">
              提示：下拉切换学科后即时自动保存，单/双周单元格留空时自动沿用“全周通用”。
            </span>
          </div>

          <div className="mt-4 overflow-x-auto">
            <table className="w-full min-w-[680px] border-collapse text-sm">
              <thead>
                <tr className="border-b border-stone-200 text-left text-xs text-stone-500">
                  <th className="py-2 pr-3">作息节次</th>
                  {WEEKDAYS.map((w) => (
                    <th key={w.num} className="px-2 py-2 text-center">
                      {w.label}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-stone-100">
                {bundle.time_slots.map((slot) => (
                  <tr key={slot.id}>
                    <td className="py-2.5 pr-3">
                      <div className="font-bold text-stone-900">{slot.name}</div>
                      <div className="font-mono text-xs text-stone-500">
                        {slot.start_time}-{slot.end_time}
                      </div>
                    </td>
                    {WEEKDAYS.map((w) => {
                      const val = findCellSubjectId(w.num, slot.id);
                      const sub = bundle.subjects.find((s) => s.id === val);
                      return (
                        <td key={w.num} className="px-1.5 py-2">
                          <select
                            value={val}
                            onChange={(e) => handleCellChange(w.num, slot.id, e.target.value)}
                            style={
                              sub
                                ? { borderColor: sub.color, backgroundColor: `${sub.color}12` }
                                : undefined
                            }
                            className="w-full rounded-xl border border-stone-200 bg-white px-2.5 py-2 text-center text-xs font-bold text-stone-900"
                          >
                            <option value="">
                              {parityMode === 'all' ? '— 无课 —' : '（沿用全周）'}
                            </option>
                            {bundle.subjects.map((s) => (
                              <option key={s.id} value={s.id}>
                                {s.name}
                              </option>
                            ))}
                          </select>
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Sub-tab 2: Temporary Overrides & Holidays */}
      {subTab === 'overrides' && (
        <div className="space-y-4">
          <div className="firefly-card rounded-3xl p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
              <Calendar className="h-4 w-4 text-amber-600" />
              添加临时调课、停课或节假日
            </h2>
            <div className="mt-3 grid grid-cols-1 gap-3 md:grid-cols-6">
              <input
                type="date"
                value={ovDate}
                onChange={(e) => setOvDate(e.target.value)}
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
              />
              <select
                value={ovType}
                onChange={(e) => setOvType(e.target.value as typeof ovType)}
                className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs font-semibold"
              >
                <option value="replace_subject">单节临时调课</option>
                <option value="cancel">取消该节课程</option>
                <option value="holiday">全天节假日 / 特殊停课</option>
              </select>
              {ovType !== 'holiday' && (
                <select
                  value={ovSlotId}
                  onChange={(e) => setOvSlotId(e.target.value)}
                  className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs"
                >
                  {bundle.time_slots.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.name} ({s.start_time})
                    </option>
                  ))}
                </select>
              )}
              {ovType === 'replace_subject' && (
                <select
                  value={ovSubId}
                  onChange={(e) => setOvSubId(e.target.value)}
                  className="rounded-xl border border-stone-300 bg-white px-3 py-2 text-xs"
                >
                  {bundle.subjects.map((s) => (
                    <option key={s.id} value={s.id}>
                      改为：{s.name}
                    </option>
                  ))}
                </select>
              )}
              <input
                value={ovNote}
                onChange={(e) => setOvNote(e.target.value)}
                placeholder="备注（如：语文数学互换 / 运动会）"
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
              />
              <button
                onClick={createOverride}
                className="rounded-xl bg-amber-600 px-4 py-2 text-xs font-bold text-white"
              >
                添加生效
              </button>
            </div>
          </div>

          <div className="space-y-2">
            {bundle.overrides.length === 0 ? (
              <div className="firefly-card rounded-2xl p-6 text-center text-xs text-stone-500">
                暂无临时调课或节假日覆盖记录
              </div>
            ) : (
              bundle.overrides.map((ov) => {
                const slot = bundle.time_slots.find((s) => s.id === ov.time_slot_id);
                const sub = bundle.subjects.find((s) => s.id === ov.subject_id);
                return (
                  <div
                    key={ov.id}
                    className="firefly-card flex items-center justify-between rounded-2xl px-4 py-3 text-xs"
                  >
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="rounded bg-amber-100 px-2 py-0.5 font-mono font-bold text-amber-900">
                        {ov.override_date}
                      </span>
                      <span className="font-bold text-stone-900">
                        {ov.override_type === 'holiday'
                          ? '全天节假日 / 特殊停课'
                          : ov.override_type === 'cancel'
                            ? `取消 ${slot?.name || ov.time_slot_id}`
                            : `${slot?.name || ov.time_slot_id} 调为 ${sub?.name || ''}`}
                      </span>
                      <span className="text-stone-500">{ov.note}</span>
                    </div>
                    <button
                      onClick={async () => {
                        await api.deleteOverride(ov.id);
                        onToast('已删除该临时覆盖，恢复常规课表');
                        await loadBundle();
                        await onRefresh();
                      }}
                      className="inline-flex items-center gap-1 rounded-lg bg-rose-50 px-2.5 py-1 font-bold text-rose-700"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      撤销
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {/* Sub-tab 3: Time Slots */}
      {subTab === 'slots' && (
        <div className="firefly-card space-y-4 rounded-3xl p-5">
          <h2 className="flex items-center gap-2 text-sm font-bold text-stone-900">
            <Clock className="h-4 w-4 text-amber-600" />
            作息时间表配置
          </h2>
          <div className="space-y-2">
            {bundle.time_slots.map((slot) => (
              <div
                key={slot.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-2xl bg-stone-50 px-4 py-2.5 text-xs"
              >
                <div className="flex items-center gap-3">
                  <span className="font-mono text-stone-400">#{slot.sort_order}</span>
                  <span className="font-bold text-stone-900">{slot.name}</span>
                  <span className="font-mono text-stone-600">
                    {slot.start_time} - {slot.end_time}
                  </span>
                </div>
                <button
                  onClick={async () => {
                    await api.deleteTimeSlot(slot.id);
                    onToast(`已删除时段「${slot.name}」`);
                    await loadBundle();
                    await onRefresh();
                  }}
                  className="text-stone-400 hover:text-rose-600"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            ))}
          </div>

          <div className="grid grid-cols-2 gap-2 border-t border-stone-200 pt-4 md:grid-cols-5">
            <input
              value={slotName}
              onChange={(e) => setSlotName(e.target.value)}
              placeholder="时段名（如 第七节）"
              className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
            />
            <input
              type="time"
              value={slotStart}
              onChange={(e) => setSlotStart(e.target.value)}
              className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
            />
            <input
              type="time"
              value={slotEnd}
              onChange={(e) => setSlotEnd(e.target.value)}
              className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
            />
            <input
              type="number"
              value={slotOrder}
              onChange={(e) => setSlotOrder(Number(e.target.value))}
              className="rounded-xl border border-stone-300 px-3 py-2 text-xs"
            />
            <button
              onClick={() => saveTimeSlot()}
              className="inline-flex items-center justify-center gap-1 rounded-xl bg-amber-600 px-3 py-2 text-xs font-bold text-white"
            >
              <Plus className="h-3.5 w-3.5" />
              新增作息时段
            </button>
          </div>
        </div>
      )}

      {/* Sub-tab 4: Subjects & Prep Notes */}
      {subTab === 'subjects' && (
        <div className="space-y-4">
          <div className="firefly-card rounded-3xl p-5">
            <h2 className="text-sm font-bold text-stone-900">
              {editSubId ? '编辑学科与课前准备' : '新增学科与课前准备提醒'}
            </h2>
            <div className="mt-3 grid grid-cols-1 gap-2.5 md:grid-cols-12">
              <input
                value={subName}
                onChange={(e) => setSubName(e.target.value)}
                placeholder="学科名（如 信息科技）"
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs md:col-span-2"
              />
              <input
                value={subShort}
                onChange={(e) => setSubShort(e.target.value)}
                placeholder="简称（1字）"
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs md:col-span-1"
              />
              <input
                type="color"
                value={subColor}
                onChange={(e) => setSubColor(e.target.value)}
                className="h-9 w-full rounded-xl border border-stone-300 p-1 md:col-span-1"
              />
              <input
                value={subPrep}
                onChange={(e) => setSubPrep(e.target.value)}
                placeholder="课前准备提醒（展示在大屏当前/下节课程卡片中）"
                className="rounded-xl border border-stone-300 px-3 py-2 text-xs md:col-span-6"
              />
              <button
                onClick={saveSubject}
                className="inline-flex items-center justify-center gap-1 rounded-xl bg-amber-600 px-3 py-2 text-xs font-bold text-white md:col-span-2"
              >
                <Save className="h-3.5 w-3.5" />
                {editSubId ? '保存修改' : '添加学科'}
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {bundle.subjects.map((s) => (
              <div key={s.id} className="firefly-card flex items-start justify-between gap-3 rounded-2xl p-4">
                <div className="flex items-start gap-3">
                  <span
                    className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-sm font-bold text-white"
                    style={{ backgroundColor: s.color }}
                  >
                    {s.short_name}
                  </span>
                  <div>
                    <div className="text-sm font-bold text-stone-900">{s.name}</div>
                    <div className="mt-0.5 text-xs text-stone-600">
                      课前准备：{s.prep_note || '未设置'}
                    </div>
                  </div>
                </div>
                <div className="flex gap-1.5">
                  <button
                    onClick={() => startEditSubject(s)}
                    className="rounded-lg border border-stone-200 bg-white px-2.5 py-1 text-xs font-semibold text-stone-700"
                  >
                    编辑
                  </button>
                  <button
                    onClick={async () => {
                      await api.deleteSubject(s.id);
                      onToast(`已删除学科「${s.name}」`);
                      await loadBundle();
                      await onRefresh();
                    }}
                    className="rounded-lg bg-rose-50 px-2 py-1 text-rose-700"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Sub-tab 5: JSON / CSV Import & Export */}
      {subTab === 'io' && (
        <div className="firefly-card space-y-4 rounded-3xl p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-sm font-bold text-stone-900">课表 JSON / CSV 导入与导出</h2>
              <p className="text-xs text-stone-500">
                JSON 含完整学科、作息、周课表与调课覆盖；CSV 格式为 `星期,单双周,节次,学科,教室`。
              </p>
            </div>
            <div className="flex gap-2">
              <button
                onClick={exportJson}
                className="inline-flex items-center gap-1.5 rounded-xl bg-stone-800 px-3.5 py-2 text-xs font-bold text-white"
              >
                <Download className="h-3.5 w-3.5" />
                导出 JSON
              </button>
              <button
                onClick={exportCsv}
                className="inline-flex items-center gap-1.5 rounded-xl bg-teal-600 px-3.5 py-2 text-xs font-bold text-white"
              >
                <Download className="h-3.5 w-3.5" />
                导出 CSV
              </button>
            </div>
          </div>

          <div className="flex items-center gap-2 border-t border-stone-200 pt-4">
            <span className="text-xs font-bold text-stone-700">导入格式：</span>
            <button
              onClick={() => setImportFormat('csv')}
              className={`rounded-lg px-3 py-1 text-xs font-bold ${
                importFormat === 'csv' ? 'bg-amber-600 text-white' : 'bg-stone-100 text-stone-700'
              }`}
            >
              CSV 粘贴导入
            </button>
            <button
              onClick={() => setImportFormat('json')}
              className={`rounded-lg px-3 py-1 text-xs font-bold ${
                importFormat === 'json' ? 'bg-amber-600 text-white' : 'bg-stone-100 text-stone-700'
              }`}
            >
              JSON 完整导入
            </button>
          </div>
          <textarea
            rows={6}
            value={importText}
            onChange={(e) => setImportText(e.target.value)}
            placeholder={
              importFormat === 'csv'
                ? '星期,单双周,节次,学科,教室\n1,全周,第一节,语文,四(1)教室\n1,单周,第二节,数学,四(1)教室'
                : '粘贴导出的 JSON 课表内容...'
            }
            className="w-full rounded-xl border border-stone-300 bg-stone-50 p-3 font-mono text-xs"
          />
          <button
            onClick={handleImport}
            className="inline-flex items-center gap-1.5 rounded-xl bg-amber-600 px-4 py-2 text-xs font-bold text-white"
          >
            <Upload className="h-4 w-4" />
            确认导入并同步大屏
          </button>
        </div>
      )}
    </div>
  );
}
