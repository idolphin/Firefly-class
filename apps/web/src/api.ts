import type {
  Announcement,
  AutomationRule,
  CommandResult,
  DashboardPayload,
  DiagnosticsResponse,
  GroupInfo,
  SecurityStatus,
  StudentInfo,
} from './types';

const TOKEN_STORAGE_KEY = 'firefly_class_device_token';

export function getApiOrigin(): string {
  // When running inside Tauri production webview (tauri://localhost or http://tauri.localhost),
  // talk directly to the embedded local server on 127.0.0.1:47820.
  if (
    window.location.protocol === 'tauri:' ||
    window.location.hostname === 'tauri.localhost'
  ) {
    return 'http://127.0.0.1:47820';
  }
  return '';
}

export function getWsUrl(): string {
  const token = getSavedToken();
  const q = token ? `?token=${encodeURIComponent(token)}` : '';
  const origin = getApiOrigin();
  if (origin) {
    return `${origin.replace(/^http/, 'ws')}/ws${q}`;
  }
  const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
  return `${proto}//${window.location.host}/ws${q}`;
}

export function getSavedToken(): string | null {
  try {
    return window.localStorage.getItem(TOKEN_STORAGE_KEY);
  } catch {
    return null;
  }
}

export function saveToken(token: string | null): void {
  try {
    if (token) {
      window.localStorage.setItem(TOKEN_STORAGE_KEY, token);
    } else {
      window.localStorage.removeItem(TOKEN_STORAGE_KEY);
    }
  } catch {
    // ignore storage errors
  }
}

export class ApiError extends Error {
  status: number;
  code?: string;
  constructor(status: number, message: string, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = getSavedToken();
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type') && init.body) {
    headers.set('Content-Type', 'application/json');
  }
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }
  const res = await fetch(`${getApiOrigin()}${path}`, { ...init, headers });
  const text = await res.text();
  let json: Record<string, unknown> = {};
  try {
    json = text ? JSON.parse(text) : {};
  } catch {
    // non-json response
  }
  if (!res.ok) {
    throw new ApiError(
      res.status,
      String(json.message || json.error || `请求失败 (${res.status})`),
      typeof json.error === 'string' ? json.error : undefined,
    );
  }
  return json as T;
}

export function makeCommandId(prefix = 'cmd'): string {
  const rand = Math.random().toString(36).slice(2, 10);
  return `${prefix}-${Date.now()}-${rand}`;
}

export const api = {
  getDashboard: () => apiFetch<DashboardPayload>('/api/dashboard'),
  getStudents: () => apiFetch<StudentInfo[]>('/api/students'),
  getGroups: () => apiFetch<GroupInfo[]>('/api/groups'),
  getAnnouncements: () => apiFetch<Announcement[]>('/api/announcements'),
  createAnnouncement: (body: {
    title: string;
    content: string;
    status: string;
    is_pinned: boolean;
  }) =>
    apiFetch<Announcement>('/api/announcements', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  updateAnnouncement: (id: string, body: { status: string; is_pinned?: boolean }) =>
    apiFetch<{ ok: boolean }>(`/api/announcements/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  grantReward: (body: {
    target_type: 'student' | 'group';
    student_id?: string;
    group_id?: string;
    points: number;
    reason: string;
  }) =>
    apiFetch('/api/rewards', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  getAutomationRules: () => apiFetch<AutomationRule[]>('/api/automation/rules'),
  toggleAutomationRule: (id: string, enabled: boolean) =>
    apiFetch<{ ok: boolean }>(`/api/automation/rules/${id}`, {
      method: 'PATCH',
      body: JSON.stringify({ enabled }),
    }),
  sendCommand: (action: Record<string, unknown>, ttlSeconds = 30) => {
    const now = new Date();
    const expires = new Date(now.getTime() + ttlSeconds * 1000);
    return apiFetch<CommandResult>('/api/commands', {
      method: 'POST',
      body: JSON.stringify({
        command_id: makeCommandId(),
        issued_at: now.toISOString(),
        expires_at: expires.toISOString(),
        action,
      }),
    });
  },
  getSecurityStatus: () => apiFetch<SecurityStatus>('/api/security/status'),
  setRemoteAccess: (enabled: boolean) =>
    apiFetch<{ remote_access_enabled: boolean }>('/api/security/remote-access', {
      method: 'POST',
      body: JSON.stringify({ enabled }),
    }),
  generatePairingCode: () =>
    apiFetch<{ code: string; expires_at: string; url: string; remote_access_enabled: boolean }>(
      '/api/security/pairing-code',
      { method: 'POST' },
    ),
  pairDevice: (code: string, deviceName: string, deviceType = 'mobile') =>
    apiFetch<{ token: string; device: { id: string; device_name: string } }>('/api/security/pair', {
      method: 'POST',
      body: JSON.stringify({ code, device_name: deviceName, device_type: deviceType }),
    }),
  revokeDevice: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/security/devices/${id}`, { method: 'DELETE' }),
  getDiagnostics: () => apiFetch<DiagnosticsResponse>('/api/system/diagnostics'),
  createBackup: () =>
    apiFetch<{ ok: boolean; path: string; bytes: number }>('/api/system/backup', {
      method: 'POST',
    }),
  setAutostart: (enabled: boolean) =>
    apiFetch<{ autostart_enabled: boolean }>('/api/system/autostart', {
      method: 'POST',
      body: JSON.stringify({ enabled }),
    }),
};
