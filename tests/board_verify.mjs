import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const PORT = 47921;
const BASE = `http://127.0.0.1:${PORT}`;
const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "firefly-board-test-"));

async function waitForHealth(timeoutMs = 15000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`${BASE}/api/health`);
      if (res.ok) return;
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error("Server failed to become healthy within timeout");
}

async function run() {
  const server = spawn("cargo", ["run", "-q", "-p", "firefly-server"], {
    env: {
      ...process.env,
      FIREFLY_PORT: String(PORT),
      FIREFLY_DATA_DIR: tmpDir,
      FIREFLY_WEB_DIR: path.resolve("apps/web/dist"),
    },
    stdio: ["ignore", "pipe", "pipe"],
  });

  try {
    await waitForHealth();

    // 1. Initial seeded board has 8 cards + weekly timetable
    const boardRes = await fetch(`${BASE}/api/board`);
    assert.equal(boardRes.status, 200);
    const board = await boardRes.json();
    assert.equal(board.cards.length, 8);
    assert.ok(board.cards.some((c) => c.kind === "timetable" && c.title === "今日课表"));
    assert.equal(board.weekly_timetable.length, 30);

    // 2. Create, update, and delete a custom card
    const createRes = await fetch(`${BASE}/api/cards`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        title: "科学",
        content: "1. 准备放大镜。",
        color: "coral",
        column_index: 1,
      }),
    });
    assert.equal(createRes.status, 201);
    const created = await createRes.json();

    const patchRes = await fetch(`${BASE}/api/cards/${created.id}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content: "1. 准备放大镜和记录本。" }),
    });
    assert.equal(patchRes.status, 200);
    const patched = await patchRes.json();
    assert.equal(patched.content, "1. 准备放大镜和记录本。");

    const delRes = await fetch(`${BASE}/api/cards/${created.id}`, { method: "DELETE" });
    assert.equal(delRes.status, 200);

    // 3. Weekly timetable save
    const ttRes = await fetch(`${BASE}/api/timetable`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        periods: [
          { weekday: 1, period_index: 1, section: "morning", label: "第1节", subject: "语文" },
          { weekday: 1, period_index: 5, section: "afternoon", label: "第5节", subject: "美术" },
        ],
      }),
    });
    assert.equal(ttRes.status, 200);

    // 4. Pairing flow & device revoke
    const pairCodeRes = await fetch(`${BASE}/api/pairing/code`, { method: "POST" });
    assert.equal(pairCodeRes.status, 200);
    const { code } = await pairCodeRes.json();
    assert.equal(code.length, 6);

    const completeRes = await fetch(`${BASE}/api/pairing/complete`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ code, device_name: "测试手机" }),
    });
    assert.equal(completeRes.status, 200);
    const { token, device_id } = await completeRes.json();
    assert.ok(token.startsWith("ff-"));

    const revokeRes = await fetch(`${BASE}/api/pairing/devices/${device_id}`, {
      method: "DELETE",
    });
    assert.equal(revokeRes.status, 200);

    // 5. Static frontend routes serve HTML
    const htmlRes = await fetch(`${BASE}/`);
    assert.equal(htmlRes.status, 200);
    const html = await htmlRes.text();
    assert.ok(html.includes("Firefly Class"));

    console.log("PASS: Firefly Class v0.2 slim board end-to-end verification succeeded.");
  } finally {
    server.kill("SIGTERM");
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
