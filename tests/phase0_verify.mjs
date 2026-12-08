#!/usr/bin/env node
/**
 * Phase 0 End-to-End Verification Script for Firefly Class
 * Verifies: Health, 44 Fictional Students, SQLite Persistence, WebSocket Real-Time Control,
 * Fullscreen Deferral vs Force Show, Command Idempotency & Expiry, Offline Chinese Stoppable TTS,
 * One-Time Pairing & Revocation, and Consistent SQLite Snapshot Backup.
 */

const BASE = process.env.FIREFLY_BASE_URL || 'http://127.0.0.1:47820';

function assert(cond, msg) {
  if (!cond) {
    throw new Error(`ASSERTION FAILED: ${msg}`);
  }
}

async function req(path, opts = {}) {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) },
    ...opts,
  });
  const text = await res.text();
  let json = null;
  try { json = text ? JSON.parse(text) : null; } catch {}
  return { status: res.status, json, text };
}

async function sendCmd(action, extra = {}) {
  const now = new Date();
  const body = {
    command_id: extra.command_id || `verify-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    issued_at: now.toISOString(),
    expires_at: extra.expires_at ?? new Date(now.getTime() + 30000).toISOString(),
    action,
  };
  return req('/api/commands', { method: 'POST', body: JSON.stringify(body) });
}

async function main() {
  const results = [];
  const record = (name, detail) => {
    console.log(`✅ ${name}: ${detail}`);
    results.push({ name, status: 'PASS', detail });
  };

  // 1. Health check
  const health = await req('/api/health');
  assert(health.status === 200 && health.json.app === 'Firefly Class', 'health endpoint failed');
  record('Health API', `v${health.json.version}, os=${health.json.os}/${health.json.arch}, lan=${health.json.lan_ip}:${health.json.port}`);

  // 2. 44 active fictional students + 6 groups
  const students = await req('/api/students');
  const groups = await req('/api/groups');
  const activeStudents = (students.json || []).filter((s) => s.active);
  assert(students.status === 200 && activeStudents.length === 44, `expected 44 active students, got ${activeStudents.length}`);
  assert(groups.status === 200 && groups.json.length === 6, `expected 6 groups, got ${groups.json?.length}`);
  record('44 Fictional Students & Groups', `${activeStudents.length} active students across ${groups.json.length} groups`);

  // 3. WebSocket live sync + mode switching
  const wsUrl = BASE.replace(/^http/, 'ws') + '/ws';
  const wsModes = [];
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('WS connect timeout')), 5000);
    ws.addEventListener('open', () => { clearTimeout(timer); resolve(); });
    ws.addEventListener('error', (e) => { clearTimeout(timer); reject(e); });
  });
  ws.addEventListener('message', (evt) => {
    const msg = JSON.parse(evt.data);
    if (msg.type === 'dashboard_snapshot') {
      wsModes.push(msg.payload.screen_state.mode);
    }
  });

  const toBar = await sendCmd({ type: 'show_floating_bar' });
  assert(toBar.json.status === 'applied' && toBar.json.screen_state.mode === 'floating_bar', 'floating_bar failed');
  const toHidden = await sendCmd({ type: 'hide_screen' });
  assert(toHidden.json.status === 'applied' && toHidden.json.screen_state.mode === 'hidden', 'hidden failed');
  const toBoard = await sendCmd({ type: 'show_today_board', force: true });
  assert(toBoard.json.status === 'applied' && toBoard.json.screen_state.mode === 'today_board', 'today_board failed');

  await new Promise((r) => setTimeout(r, 300));
  ws.close();
  assert(wsModes.includes('floating_bar') && wsModes.includes('hidden') && wsModes.includes('today_board'), `WS missed modes: ${wsModes.join(',')}`);
  record('WebSocket Real-Time Mode Control', `observed live transitions: ${wsModes.join(' -> ')}`);

  // 4. Fullscreen avoidance vs teacher forced show + timed auto-restore rule
  await sendCmd({ type: 'set_simulated_fullscreen', app_name: '希沃白板 EasiNote5' });
  const deferredRule = await sendCmd({ type: 'trigger_automation_rule', rule_id: 'rule-1' });
  assert(deferredRule.json.status === 'deferred_by_fullscreen', `expected deferred_by_fullscreen, got ${deferredRule.json.status}`);
  const forcedShow = await sendCmd({ type: 'show_today_board', force: true });
  assert(forcedShow.json.status === 'applied', 'teacher force show should succeed');
  await sendCmd({ type: 'set_simulated_fullscreen', app_name: null });
  const firedRule = await sendCmd({ type: 'trigger_automation_rule', rule_id: 'rule-1' });
  assert(firedRule.json.status === 'applied' && firedRule.json.screen_state.auto_restore_at, 'automation rule should set auto_restore_at');
  record('Fullscreen Avoidance & Automation Rule', `deferred when Seewo fullscreen; fired with timed auto_restore_at=${firedRule.json.screen_state.auto_restore_at}`);

  // Reset to clean today_board
  await sendCmd({ type: 'show_today_board', force: true });

  // 5. Idempotency & expiry protection
  const dupId = `idem-${Date.now()}`;
  const first = await sendCmd({ type: 'show_today_board', force: true }, { command_id: dupId });
  const second = await sendCmd({ type: 'show_today_board', force: true }, { command_id: dupId });
  assert(first.json.status === 'applied' && second.json.status === 'duplicate', 'idempotency check failed');

  const expired = await sendCmd(
    { type: 'show_floating_bar' },
    { expires_at: new Date(Date.now() - 60000).toISOString() },
  );
  assert(expired.json.status === 'expired', 'expired command must be rejected');
  record('Command Idempotency & Expiry Protection', 'duplicate ignored; expired command rejected');

  // 6. Offline Chinese TTS & immediate stop
  const speakRes = await sendCmd({
    type: 'speak_text',
    text: '萤火班级零阶段离线中文语音播报验证，测试立即停止功能。',
    rate: 1.0,
    volume: 1.0,
  });
  assert(speakRes.json.status === 'applied', `TTS speak failed: ${speakRes.json.message}`);
  await new Promise((r) => setTimeout(r, 400));
  const stopRes = await sendCmd({ type: 'stop_speaking' });
  assert(stopRes.json.status === 'applied', `TTS stop failed: ${stopRes.json.message}`);
  record('Offline Chinese Stoppable TTS', `${speakRes.json.message} -> ${stopRes.json.message}`);

  // 7. One-time pairing & device revocation
  const pairGen = await req('/api/security/pairing-code', { method: 'POST' });
  assert(pairGen.status === 200 && pairGen.json.code.length === 6, 'pairing code generation failed');
  const paired = await req('/api/security/pair', {
    method: 'POST',
    body: JSON.stringify({ code: pairGen.json.code, device_name: 'Phase0 Verify Phone', device_type: 'mobile' }),
  });
  assert(paired.status === 200 && paired.json.token && paired.json.device.id, 'pairing exchange failed');
  const reuse = await req('/api/security/pair', {
    method: 'POST',
    body: JSON.stringify({ code: pairGen.json.code, device_name: 'Replay Phone', device_type: 'mobile' }),
  });
  assert(reuse.status === 400, 'reusing one-time pairing code must fail');
  const revoked = await req(`/api/security/devices/${paired.json.device.id}`, { method: 'DELETE' });
  assert(revoked.status === 200 && revoked.json.ok, 'device revocation failed');
  record('One-Time Pairing & Device Revocation', `code=${pairGen.json.code} consumed once, replay rejected (400), device revoked`);

  // 8. Consistent SQLite backup snapshot
  const backup = await req('/api/system/backup', { method: 'POST' });
  assert(backup.status === 200 && backup.json.ok && backup.json.bytes > 0, 'SQLite backup failed');
  record('SQLite Consistent Backup Snapshot', `${backup.json.path} (${(backup.json.bytes / 1024).toFixed(1)} KB)`);

  console.log(`\n🎉 ALL ${results.length} PHASE 0 E2E CHECKS PASSED!`);
}

main().catch((err) => {
  console.error('❌ Verification failed:', err);
  process.exit(1);
});
