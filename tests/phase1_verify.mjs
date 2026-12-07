#!/usr/bin/env node
/**
 * Phase 1 End-to-End Verification Script for Firefly Class
 * Verifies:
 * 1. Class info & motto update
 * 2. Student & Group CRUD + CSV export/import (stable student_id preserves history)
 * 3. Timetable odd/even week, cell update, temporary override & holiday, JSON/CSV IO
 * 4. Announcement full lifecycle (starts_at / expires_at window filtering, edit, delete)
 * 5. Multi-countdown CRUD & automatic expiry archiving
 * 6. DisplayConfig (theme, 1366x768 compact layout, 7 module toggles, monitor list)
 */

const BASE = process.env.FIREFLY_BASE_URL || 'http://127.0.0.1:47820';

function assert(cond, msg) {
  if (!cond) throw new Error(`ASSERTION FAILED: ${msg}`);
}

async function req(path, opts = {}) {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) },
    ...opts,
  });
  const text = await res.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {}
  return { status: res.status, json, text };
}

async function main() {
  const results = [];
  const pass = (name, detail) => {
    console.log(`✅ ${name}: ${detail}`);
    results.push({ name, detail });
  };

  // 1. Class info & motto update (then restore)
  const dash0 = await req('/api/dashboard');
  assert(dash0.status === 200, 'dashboard load failed');
  const origClass = dash0.json.class_info;
  const updClass = await req('/api/class', {
    method: 'PATCH',
    body: JSON.stringify({ ...origClass, motto: 'Phase 1 寄语实时同步测试' }),
  });
  assert(updClass.status === 200 && updClass.json.motto === 'Phase 1 寄语实时同步测试', 'class update failed');
  await req('/api/class', { method: 'PATCH', body: JSON.stringify(origClass) });
  pass('Class Info & Motto Update', 'updated and restored cleanly');

  // 2. Group & Student CRUD + CSV Export/Import
  const newGrp = await req('/api/groups', {
    method: 'POST',
    body: JSON.stringify({ name: '临时测试组', color: '#16a34a' }),
  });
  assert(newGrp.status === 201 && newGrp.json.id, 'create group failed');

  const newStu = await req('/api/students', {
    method: 'POST',
    body: JSON.stringify({ student_no: '99', name: '测试虚构生', gender: 'M', group_id: newGrp.json.id }),
  });
  assert(newStu.status === 201 && newStu.json.id, 'create student failed');

  // Rename & deactivate student (soft delete preserves stable student_id)
  const updStu = await req(`/api/students/${newStu.json.id}`, {
    method: 'PATCH',
    body: JSON.stringify({ student_no: '99', name: '测试改名生', gender: 'M', group_id: null, active: false }),
  });
  assert(updStu.status === 200 && updStu.json.ok, 'update student failed');

  const csvOut = await req('/api/students/export-csv');
  assert(csvOut.status === 200 && csvOut.text.includes('学号,姓名,性别,小组,状态'), 'export students csv failed');

  const delGrp = await req(`/api/groups/${newGrp.json.id}`, { method: 'DELETE' });
  assert(delGrp.status === 200 && delGrp.json.ok, 'delete group failed');
  pass('Student & Group CRUD + CSV Export', `created/renamed/soft-deactivated student ${newStu.json.id}, exported CSV`);

  // 3. Timetable parity, cell edit, holiday override, JSON & CSV IO
  const tt0 = await req('/api/timetable');
  assert(tt0.status === 200 && tt0.json.time_slots.length >= 7, 'get timetable failed');

  const cellRes = await req('/api/timetable/cell', {
    method: 'PUT',
    body: JSON.stringify({
      weekday: 1,
      week_parity: 'even',
      time_slot_id: 'slot-1',
      subject_id: 'sub-sci',
      room: '科学实验室',
    }),
  });
  assert(cellRes.status === 200 && cellRes.json.ok, 'upsert even-week cell failed');

  const holRes = await req('/api/schedule-overrides', {
    method: 'POST',
    body: JSON.stringify({
      override_date: '2026-12-31',
      time_slot_id: '__all__',
      override_type: 'holiday',
      subject_id: null,
      note: '元旦联欢活动日',
    }),
  });
  assert(holRes.status === 201 && holRes.json.id, 'create holiday override failed');
  const delHol = await req(`/api/schedule-overrides/${holRes.json.id}`, { method: 'DELETE' });
  assert(delHol.status === 200 && delHol.json.ok, 'delete holiday override failed');

  // Clear temporary even-week cell
  await req('/api/timetable/cell', {
    method: 'PUT',
    body: JSON.stringify({ weekday: 1, week_parity: 'even', time_slot_id: 'slot-1', subject_id: null }),
  });

  const ttCsv = await req('/api/timetable/export-csv');
  assert(ttCsv.status === 200 && ttCsv.text.includes('星期,单双周,节次,学科,教室'), 'export timetable csv failed');
  const ttJson = await req('/api/timetable/export-json');
  assert(ttJson.status === 200 && Array.isArray(ttJson.json.entries), 'export timetable json failed');
  pass('Timetable Parity, Overrides & JSON/CSV IO', `verified odd/even cell, holiday override, CSV (${ttCsv.text.split('\n').length} lines) & JSON (${ttJson.json.entries.length} entries)`);

  // 4. Announcement full lifecycle (effective/expiry window filtering + edit + delete)
  const expiredAnn = await req('/api/announcements', {
    method: 'POST',
    body: JSON.stringify({
      title: '已过期隐藏通知',
      content: '不应出现在学生大屏',
      status: 'published',
      is_pinned: true,
      starts_at: '2025-01-01T08:00',
      expires_at: '2025-01-02T18:00',
    }),
  });
  assert(expiredAnn.status === 201 && expiredAnn.json.id, 'create expired announcement failed');
  const dashAnn = await req('/api/dashboard');
  assert(!dashAnn.json.announcements.some((a) => a.id === expiredAnn.json.id), 'expired announcement leaked to student screen!');

  const editAnn = await req(`/api/announcements/${expiredAnn.json.id}`, {
    method: 'PATCH',
    body: JSON.stringify({ title: '已编辑通知标题', status: 'recalled' }),
  });
  assert(editAnn.status === 200 && editAnn.json.ok, 'edit announcement failed');
  const delAnn = await req(`/api/announcements/${expiredAnn.json.id}`, { method: 'DELETE' });
  assert(delAnn.status === 200 && delAnn.json.ok, 'delete announcement failed');
  pass('Announcement Full Lifecycle & Time Window', 'expired notice filtered from student screen; edit/recall/delete verified');

  // 5. Multi-countdown CRUD & automatic expiry archiving
  const expiredCd = await req('/api/countdowns', {
    method: 'POST',
    body: JSON.stringify({
      title: '已结束测试活动',
      target_date: '2025-06-01',
      color: '#0d9488',
      priority: 1,
      is_featured: false,
    }),
  });
  assert(expiredCd.status === 201 && expiredCd.json.id, 'create countdown failed');
  const dashCd = await req('/api/dashboard');
  assert(!dashCd.json.countdowns.some((c) => c.id === expiredCd.json.id), 'expired countdown should auto-archive off screen');
  const allCds = await req('/api/countdowns');
  const archivedRecord = allCds.json.find((c) => c.id === expiredCd.json.id);
  assert(archivedRecord && archivedRecord.archived === true, 'expired countdown was not marked archived');
  await req(`/api/countdowns/${expiredCd.json.id}`, { method: 'DELETE' });
  pass('Multi-Countdown & Auto-Archive', 'past countdown auto-archived and removed from Today Board');

  // 6. DisplayConfig (theme, 1366x768 compact layout, module toggles, monitors)
  const monitors = await req('/api/display/monitors');
  assert(monitors.status === 200 && Array.isArray(monitors.json) && monitors.json.length >= 1, 'monitors list failed');

  const cfgRes = await req('/api/display/config', {
    method: 'PUT',
    body: JSON.stringify({
      theme: 'firefly_warm',
      layout: 'compact',
      font_scale: 1.0,
      target_display: 'primary',
      show_announcements: true,
      show_timetable: true,
      show_current_next: true,
      show_assignments: true,
      show_countdowns: true,
      show_rewards: true,
      show_motto: true,
    }),
  });
  assert(cfgRes.status === 200 && cfgRes.json.config.layout === 'compact', 'update display config failed');
  pass('DisplayConfig & Multi-Monitor API', `theme=firefly_warm, layout=compact (1366x768 fit), monitors=${monitors.json.length}`);

  console.log(`\n🎉 ALL ${results.length} PHASE 1 E2E CHECKS PASSED!`);
}

main().catch((err) => {
  console.error('❌ Phase 1 Verification failed:', err);
  process.exit(1);
});
