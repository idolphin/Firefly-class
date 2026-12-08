import type {
  Announcement,
  Assignment,
  AssignmentSubmissionRow,
  AutomationRule,
  ClassInfo,
  CommandResult,
  Countdown,
  DashboardPayload,
  DiagnosticsResponse,
  DisplayConfig,
  GroupInfo,
  MonitorDescriptor,
  RewardRecord,
  RewardRule,
  RewardStats,
  ScheduleOverride,
  SecurityStatus,
  StudentHomeworkHistory,
  StudentInfo,
  Subject,
  SubmissionStatus,
  TimeSlot,
  TimetableBundle,
} from './types';

const TOKEN_STORAGE_KEY = 'firefly_class_device_token';

export function getApiOrigin(): string {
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

async function apiFetchText(path: string): Promise<string> {
  const token = getSavedToken();
  const headers = new Headers();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  const res = await fetch(`${getApiOrigin()}${path}`, { headers });
  if (!res.ok) {
    throw new ApiError(res.status, `导出失败 (${res.status})`);
  }
  return res.text();
}

export function makeCommandId(prefix = 'cmd'): string {
  const rand = Math.random().toString(36).slice(2, 10);
  return `${prefix}-${Date.now()}-${rand}`;
}

export const api = {
  getDashboard: () => apiFetch<DashboardPayload>('/api/dashboard'),
  updateClass: (body: { name: string; grade: string; academic_year: string; motto: string }) =>
    apiFetch<ClassInfo>('/api/class', { method: 'PATCH', body: JSON.stringify(body) }),

  // Display config & monitors
  getDisplayConfig: () => apiFetch<DisplayConfig>('/api/display/config'),
  updateDisplayConfig: (config: DisplayConfig) =>
    apiFetch<{ config: DisplayConfig; monitor_note: string }>('/api/display/config', {
      method: 'PUT',
      body: JSON.stringify(config),
    }),
  listMonitors: () => apiFetch<MonitorDescriptor[]>('/api/display/monitors'),

  // Students & Groups
  getStudents: () => apiFetch<StudentInfo[]>('/api/students'),
  createStudent: (body: { student_no: string; name: string; gender: string; group_id?: string | null }) =>
    apiFetch<StudentInfo>('/api/students', { method: 'POST', body: JSON.stringify(body) }),
  updateStudent: (
    id: string,
    body: { student_no: string; name: string; gender: string; group_id?: string | null; active: boolean },
  ) => apiFetch<{ ok: boolean }>(`/api/students/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  importStudentsCsv: (csv: string) =>
    apiFetch<{ created: number; updated: number }>('/api/students/import-csv', {
      method: 'POST',
      body: JSON.stringify({ csv }),
    }),
  exportStudentsCsv: () => apiFetchText('/api/students/export-csv'),

  getGroups: () => apiFetch<GroupInfo[]>('/api/groups'),
  createGroup: (body: { name: string; color: string }) =>
    apiFetch<GroupInfo>('/api/groups', { method: 'POST', body: JSON.stringify(body) }),
  updateGroup: (id: string, body: { name: string; color: string; sort_order?: number }) =>
    apiFetch<{ ok: boolean }>(`/api/groups/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteGroup: (id: string) => apiFetch<{ ok: boolean }>(`/api/groups/${id}`, { method: 'DELETE' }),

  // Timetable, Subjects, Time Slots, Overrides & IO
  getTimetable: () => apiFetch<TimetableBundle>('/api/timetable'),
  setTermStartDate: (term_start_date: string) =>
    apiFetch<{ term_start_date: string }>('/api/timetable/term-start', {
      method: 'PUT',
      body: JSON.stringify({ term_start_date }),
    }),
  upsertSubject: (body: { id?: string; name: string; short_name: string; color: string; prep_note: string }) =>
    apiFetch<Subject>('/api/subjects', { method: 'POST', body: JSON.stringify(body) }),
  deleteSubject: (id: string) => apiFetch<{ ok: boolean }>(`/api/subjects/${id}`, { method: 'DELETE' }),
  upsertTimeSlot: (body: {
    id?: string;
    name: string;
    slot_type: string;
    start_time: string;
    end_time: string;
    sort_order: number;
  }) => apiFetch<TimeSlot>('/api/time-slots', { method: 'POST', body: JSON.stringify(body) }),
  deleteTimeSlot: (id: string) => apiFetch<{ ok: boolean }>(`/api/time-slots/${id}`, { method: 'DELETE' }),
  upsertTimetableCell: (body: {
    weekday: number;
    week_parity: string;
    time_slot_id: string;
    subject_id: string | null;
    room?: string;
  }) => apiFetch<{ ok: boolean }>('/api/timetable/cell', { method: 'PUT', body: JSON.stringify(body) }),
  createOverride: (body: {
    override_date: string;
    time_slot_id: string;
    override_type: string;
    subject_id?: string | null;
    note: string;
  }) => apiFetch<ScheduleOverride>('/api/schedule-overrides', { method: 'POST', body: JSON.stringify(body) }),
  deleteOverride: (id: string) => apiFetch<{ ok: boolean }>(`/api/schedule-overrides/${id}`, { method: 'DELETE' }),
  exportTimetableJson: () => apiFetch<TimetableBundle>('/api/timetable/export-json'),
  importTimetableJson: (bundle: TimetableBundle) =>
    apiFetch<{ ok: boolean; entries: number }>('/api/timetable/import-json', {
      method: 'POST',
      body: JSON.stringify(bundle),
    }),
  exportTimetableCsv: () => apiFetchText('/api/timetable/export-csv'),
  importTimetableCsv: (csv: string) =>
    apiFetch<{ imported: number }>('/api/timetable/import-csv', {
      method: 'POST',
      body: JSON.stringify({ csv }),
    }),

  // Announcements
  getAnnouncements: () => apiFetch<Announcement[]>('/api/announcements'),
  createAnnouncement: (body: {
    title: string;
    content: string;
    status: string;
    is_pinned: boolean;
    starts_at?: string | null;
    expires_at?: string | null;
  }) =>
    apiFetch<Announcement>('/api/announcements', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  updateAnnouncement: (
    id: string,
    body: {
      title?: string;
      content?: string;
      status?: string;
      is_pinned?: boolean;
      starts_at?: string | null;
      expires_at?: string | null;
    },
  ) =>
    apiFetch<{ ok: boolean }>(`/api/announcements/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  deleteAnnouncement: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/announcements/${id}`, { method: 'DELETE' }),

  // Countdowns
  getCountdowns: () => apiFetch<Countdown[]>('/api/countdowns'),
  createCountdown: (body: {
    title: string;
    target_date: string;
    color: string;
    priority: number;
    is_featured: boolean;
  }) => apiFetch<Countdown>('/api/countdowns', { method: 'POST', body: JSON.stringify(body) }),
  updateCountdown: (
    id: string,
    body: {
      title: string;
      target_date: string;
      color: string;
      priority: number;
      is_featured: boolean;
      archived: boolean;
    },
  ) => apiFetch<{ ok: boolean }>(`/api/countdowns/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteCountdown: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/countdowns/${id}`, { method: 'DELETE' }),

  // Rewards, Rules & Stats (Phase 2)
  getRewardsHistory: (opts?: { include_revoked?: boolean; target_type?: string; limit?: number }) => {
    const q = new URLSearchParams();
    if (opts?.include_revoked) q.set('include_revoked', 'true');
    if (opts?.target_type) q.set('target_type', opts.target_type);
    if (opts?.limit) q.set('limit', String(opts.limit));
    const qs = q.toString();
    return apiFetch<RewardRecord[]>(`/api/rewards${qs ? `?${qs}` : ''}`);
  },
  grantReward: (body: {
    target_type: 'student' | 'group';
    student_id?: string;
    group_id?: string;
    points: number;
    reason: string;
  }) =>
    apiFetch<RewardRecord>('/api/rewards', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  batchGrantRewards: (body: {
    target_type: 'student' | 'group';
    student_ids?: string[];
    group_ids?: string[];
    points: number;
    category: string;
    reason: string;
  }) =>
    apiFetch<RewardRecord[]>('/api/rewards/batch', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  revokeReward: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/rewards/${id}/revoke`, { method: 'POST' }),
  getRewardStats: () => apiFetch<RewardStats>('/api/rewards/stats'),
  getRewardRules: () => apiFetch<RewardRule[]>('/api/reward-rules'),
  upsertRewardRule: (body: {
    id?: string;
    name: string;
    category: string;
    target_type: string;
    default_points: number;
    enabled: boolean;
  }) =>
    apiFetch<RewardRule>('/api/reward-rules', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  deleteRewardRule: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/reward-rules/${id}`, { method: 'DELETE' }),

  // Assignments, Attachments, 5-State Check-in & Student History (Phase 2)
  getAssignments: (opts?: { date?: string; subject_id?: string }) => {
    const q = new URLSearchParams();
    if (opts?.date) q.set('date', opts.date);
    if (opts?.subject_id) q.set('subject_id', opts.subject_id);
    const qs = q.toString();
    return apiFetch<Assignment[]>(`/api/assignments${qs ? `?${qs}` : ''}`);
  },
  createAssignment: (body: {
    subject_id: string;
    title: string;
    description: string;
    assign_date: string;
    due_at: string;
    attachment?: { filename: string; data_base64: string } | null;
  }) =>
    apiFetch<Assignment>('/api/assignments', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  updateAssignment: (
    id: string,
    body: {
      subject_id: string;
      title: string;
      description: string;
      assign_date: string;
      due_at: string;
      attachment_path?: string | null;
      attachment?: { filename: string; data_base64: string } | null;
    },
  ) =>
    apiFetch<{ ok: boolean }>(`/api/assignments/${id}`, {
      method: 'PATCH',
      body: JSON.stringify(body),
    }),
  deleteAssignment: (id: string) =>
    apiFetch<{ ok: boolean }>(`/api/assignments/${id}`, { method: 'DELETE' }),
  getAssignmentSubmissions: (assignmentId: string) =>
    apiFetch<AssignmentSubmissionRow[]>(`/api/assignments/${assignmentId}/submissions`),
  batchUpdateSubmissions: (
    assignmentId: string,
    body: {
      student_ids?: string[];
      group_id?: string;
      all_active?: boolean;
      status: SubmissionStatus;
      note?: string;
    },
  ) =>
    apiFetch<{ ok: boolean; updated: number }>(`/api/assignments/${assignmentId}/submissions/batch`, {
      method: 'PUT',
      body: JSON.stringify(body),
    }),
  getStudentHomeworkHistory: (studentId: string) =>
    apiFetch<StudentHomeworkHistory>(`/api/students/${studentId}/homework-history`),

  // Automation, Commands, Security, Diagnostics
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
