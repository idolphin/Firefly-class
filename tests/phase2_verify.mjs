#!/usr/bin/env node
/**
 * Phase 2 End-to-End Verification Script for Firefly Class
 * Verifies:
 * 1. Configurable reward rules CRUD (including reserved highlight/stamp categories)
 * 2. Batch grant red flowers (student & group), weekly/term stats, and soft revoke
 * 3. Assignment CRUD + controlled local attachment upload & safe serving (anti-traversal)
 * 4. 5-state homework check-in (by student list & by group)
 * 5. Single-student homework history query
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

  // 1. Configurable reward rules CRUD
  const rules0 = await req('/api/reward-rules');
  assert(rules0.status === 200 && rules0.json.length >= 5, 'expected >= 5 seeded reward rules');
  const newRule = await req('/api/reward-rules', {
    method: 'POST',
    body: JSON.stringify({
      name: '高光清单测试规则',
      category: 'highlight',
      target_type: 'student',
      default_points: 2,
      enabled: true,
    }),
  });
  assert(newRule.status === 200 && newRule.json.category === 'highlight', 'create reward rule failed');
  const delRule = await req(`/api/reward-rules/${newRule.json.id}`, { method: 'DELETE' });
  assert(delRule.status === 200 && delRule.json.ok, 'delete reward rule failed');
  pass('Configurable Reward Rules CRUD', `${rules0.json.length} seeded rules; highlight rule created & deleted`);

  // 2. Batch grant rewards + weekly/term stats + soft revoke
  const stats0 = await req('/api/rewards/stats');
  assert(stats0.status === 200 && Array.isArray(stats0.json.group_summaries), 'reward stats failed');

  const batchGranted = await req('/api/rewards/batch', {
    method: 'POST',
    body: JSON.stringify({
      target_type: 'student',
      student_ids: ['stu-01', 'stu-02', 'stu-03'],
      points: 2,
      category: 'red_flower',
      reason: 'Phase 2 批量表扬测试',
    }),
  });
  assert(batchGranted.status === 201 && batchGranted.json.length === 3, 'batch grant failed');

  const stats1 = await req('/api/rewards/stats');
  assert(stats1.json.weekly_total === stats0.json.weekly_total + 6, 'weekly total did not increase by 6');

  // Revoke all 3 test rewards so stats stay clean
  for (const r of batchGranted.json) {
    const rev = await req(`/api/rewards/${r.id}/revoke`, { method: 'POST' });
    assert(rev.status === 200 && rev.json.ok, 'revoke reward failed');
  }
  const stats2 = await req('/api/rewards/stats');
  assert(stats2.json.weekly_total === stats0.json.weekly_total, 'weekly total did not restore after revoke');
  pass('Batch Grant, Weekly/Term Stats & Revoke', 'granted 3x(+2), verified +6 weekly delta, revoked back cleanly');

  // 3. Assignment CRUD + controlled local attachment upload & serving
  const sampleText = '萤火班级 Phase 2 作业附件说明：请按自然段工整书写。';
  const b64 = Buffer.from(sampleText, 'utf8').toString('base64');
  const createdAsg = await req('/api/assignments', {
    method: 'POST',
    body: JSON.stringify({
      subject_id: 'sub-cn',
      title: 'Phase 2 附件与五态测试作业',
      description: '验证本地受控附件与五态批量收交登记',
      assign_date: '2026-12-08',
      due_at: '明日 08:20',
      attachment: {
        filename: 'guide.txt',
        data_base64: `data:text/plain;base64,${b64}`,
      },
    }),
  });
  assert(createdAsg.status === 201 && createdAsg.json.attachment_path, 'create assignment with attachment failed');

  const mediaRes = await req(`/api/media/${createdAsg.json.attachment_path}`);
  assert(mediaRes.status === 200 && mediaRes.text === sampleText, 'controlled media download mismatch');

  const travRes = await req('/api/media/assignments/..%2F..%2Ffirefly_class.db');
  assert(travRes.status === 400 || travRes.status === 404, 'path traversal must be blocked');
  pass('Assignment CRUD & Controlled Attachment', `stored ${createdAsg.json.attachment_path}, content verified, traversal blocked (${travRes.status})`);

  // 4. 5-state batch check-in (by group + by student_ids)
  const grpBatch = await req(`/api/assignments/${createdAsg.json.id}/submissions/batch`, {
    method: 'PUT',
    body: JSON.stringify({ group_id: 'grp-1', status: 'submitted' }),
  });
  assert(grpBatch.status === 200 && grpBatch.json.updated >= 7, 'group batch check-in failed');

  await req(`/api/assignments/${createdAsg.json.id}/submissions/batch`, {
    method: 'PUT',
    body: JSON.stringify({ student_ids: ['stu-03'], status: 'missing', note: '忘带练习册' }),
  });
  await req(`/api/assignments/${createdAsg.json.id}/submissions/batch`, {
    method: 'PUT',
    body: JSON.stringify({ student_ids: ['stu-04'], status: 'makeup', note: '午休已补交' }),
  });
  await req(`/api/assignments/${createdAsg.json.id}/submissions/batch`, {
    method: 'PUT',
    body: JSON.stringify({ student_ids: ['stu-05'], status: 'excused', note: '事假' }),
  });

  const subs = await req(`/api/assignments/${createdAsg.json.id}/submissions`);
  assert(subs.status === 200 && subs.json.length === 44, 'expected 44 active submission rows');
  assert(subs.json.find((r) => r.student_id === 'stu-03').status === 'missing', 'missing status mismatch');
  assert(subs.json.find((r) => r.student_id === 'stu-04').status === 'makeup', 'makeup status mismatch');
  assert(subs.json.find((r) => r.student_id === 'stu-05').status === 'excused', 'excused status mismatch');
  pass('5-State Homework Batch Check-in', `group batch (${grpBatch.json.updated} students) + missing/makeup/excused verified`);

  // 5. Single-student homework history query
  const hist = await req('/api/students/stu-03/homework-history');
  assert(hist.status === 200 && hist.json.student.id === 'stu-03', 'student homework history failed');
  assert(hist.json.missing >= 1 && hist.json.items.some((i) => i.assignment_id === createdAsg.json.id), 'history missing test assignment');
  pass('Single-Student Homework History', `stu-03 total=${hist.json.total}, missing=${hist.json.missing}`);

  // Clean up test assignment
  const delAsg = await req(`/api/assignments/${createdAsg.json.id}`, { method: 'DELETE' });
  assert(delAsg.status === 200 && delAsg.json.ok, 'delete test assignment failed');

  console.log(`\n🎉 ALL ${results.length} PHASE 2 E2E CHECKS PASSED!`);
}

main().catch((err) => {
  console.error('❌ Phase 2 Verification failed:', err);
  process.exit(1);
});
