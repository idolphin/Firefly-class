export type DisplayMode = 'today_board' | 'floating_bar' | 'activity' | 'hidden';
export type ActivityType = 'dictation' | 'reading' | 'recitation';
export type ScreenTheme = 'firefly_warm' | 'classroom_high_contrast' | 'evening_dark';
export type ScreenLayout = 'standard' | 'compact';
export type CommandStatus =
  | 'applied'
  | 'shown_without_focus'
  | 'deferred_by_fullscreen'
  | 'deferred_by_dnd'
  | 'expired'
  | 'duplicate'
  | 'error';

export interface DisplayConfig {
  theme: ScreenTheme | string;
  layout: ScreenLayout | string;
  font_scale: number;
  target_display: string;
  show_announcements: boolean;
  show_timetable: boolean;
  show_current_next: boolean;
  show_assignments: boolean;
  show_countdowns: boolean;
  show_rewards: boolean;
  show_motto: boolean;
}

export interface MonitorDescriptor {
  id: string;
  name: string;
  width: number;
  height: number;
  is_primary: boolean;
}

export interface ActiveActivity {
  activity_type: ActivityType;
  title: string;
  subtitle: string;
  step_index: number;
  step_total: number;
  visible_text: string | null;
  hide_mode: string | null;
  paused: boolean;
  reveal_answer: boolean;
}

export interface ScreenState {
  mode: DisplayMode;
  previous_mode: DisplayMode;
  dnd_until: string | null;
  dnd_reason: string | null;
  auto_restore_at: string | null;
  auto_restore_rule_name: string | null;
  spotlight_announcement_id: string | null;
  active_activity: ActiveActivity | null;
  fullscreen_detected: boolean;
  foreground_app_name: string | null;
  simulated_fullscreen_app: string | null;
  tts_speaking: boolean;
  tts_current_text: string | null;
  font_scale: number;
  display_config: DisplayConfig;
  updated_at: string;
}

export interface ClassInfo {
  id: string;
  name: string;
  grade: string;
  academic_year: string;
  motto: string;
}

export interface Subject {
  id: string;
  class_id: string;
  name: string;
  short_name: string;
  color: string;
  prep_note: string;
}

export interface TimeSlot {
  id: string;
  class_id: string;
  name: string;
  slot_type: string;
  start_time: string;
  end_time: string;
  sort_order: number;
}

export interface TimetableEntry {
  id: string;
  class_id: string;
  weekday: number;
  week_parity: 'all' | 'odd' | 'even' | string;
  time_slot_id: string;
  subject_id: string;
  room: string;
}

export interface ScheduleOverride {
  id: string;
  class_id: string;
  override_date: string;
  time_slot_id: string;
  override_type: 'replace_subject' | 'cancel' | 'holiday' | 'special_event' | string;
  subject_id: string | null;
  note: string;
}

export interface TimetableBundle {
  term_start_date: string;
  subjects: Subject[];
  time_slots: TimeSlot[];
  entries: TimetableEntry[];
  overrides: ScheduleOverride[];
}

export interface ResolvedPeriod {
  time_slot_id: string;
  slot_name: string;
  start_time: string;
  end_time: string;
  subject_id: string;
  subject_name: string;
  short_name: string;
  color: string;
  prep_note: string;
  is_overridden: boolean;
  override_note: string | null;
  status: 'past' | 'current' | 'upcoming' | string;
}

export interface ScheduleSnapshot {
  date: string;
  weekday: number;
  weekday_label: string;
  week_number: number;
  week_parity: 'odd' | 'even' | string;
  week_parity_label: string;
  holiday_note: string | null;
  phase: 'before_school' | 'in_class' | 'break' | 'after_school' | 'weekend' | 'holiday';
  phase_label: string;
  current_period: ResolvedPeriod | null;
  next_period: ResolvedPeriod | null;
  minutes_until_next: number | null;
  today_periods: ResolvedPeriod[];
}

export interface Announcement {
  id: string;
  class_id: string;
  title: string;
  content: string;
  status: 'draft' | 'published' | 'recalled' | string;
  is_pinned: boolean;
  starts_at: string | null;
  expires_at: string | null;
  updated_at: string;
}

export interface Countdown {
  id: string;
  class_id: string;
  title: string;
  target_date: string;
  color: string;
  priority: number;
  is_featured: boolean;
  archived: boolean;
}

export type SubmissionStatus = 'pending' | 'submitted' | 'missing' | 'makeup' | 'excused';

export interface Assignment {
  id: string;
  class_id: string;
  subject_id: string;
  subject_name: string;
  title: string;
  description: string;
  assign_date: string;
  due_at: string;
  attachment_path: string | null;
  submitted_count: number;
  missing_count: number;
  makeup_count: number;
  excused_count: number;
  pending_count: number;
  total_students: number;
}

export interface AssignmentSubmissionRow {
  assignment_id: string;
  student_id: string;
  student_no: string;
  student_name: string;
  group_id: string | null;
  group_name: string | null;
  status: SubmissionStatus;
  note: string;
  updated_at: string | null;
}

export interface StudentHomeworkHistoryItem {
  assignment_id: string;
  assign_date: string;
  subject_name: string;
  title: string;
  due_at: string;
  status: SubmissionStatus;
  note: string;
  updated_at: string | null;
}

export interface StudentHomeworkHistory {
  student: StudentInfo;
  total: number;
  submitted: number;
  makeup: number;
  missing: number;
  excused: number;
  pending: number;
  items: StudentHomeworkHistoryItem[];
}

export interface RewardRecord {
  id: string;
  class_id: string;
  target_type: 'student' | 'group' | string;
  student_id: string | null;
  group_id: string | null;
  target_name: string;
  points: number;
  category: 'red_flower' | 'highlight' | 'stamp' | 'wish_reward' | string;
  reason: string;
  created_at: string;
  revoked_at: string | null;
}

export interface RewardRule {
  id: string;
  class_id: string;
  name: string;
  category: string;
  target_type: 'student' | 'group' | 'both' | string;
  default_points: number;
  sort_order: number;
  enabled: boolean;
}

export interface GroupRewardSummary {
  group_id: string;
  group_name: string;
  color: string;
  weekly_points: number;
  term_points: number;
}

export interface StudentRewardSummary {
  student_id: string;
  student_no: string;
  student_name: string;
  group_name: string | null;
  weekly_points: number;
  term_points: number;
}

export interface RewardStats {
  week_start_date: string;
  term_start_date: string;
  weekly_total: number;
  term_total: number;
  group_summaries: GroupRewardSummary[];
  student_summaries: StudentRewardSummary[];
}

export interface DashboardPayload {
  class_info: ClassInfo;
  screen_state: ScreenState;
  schedule: ScheduleSnapshot;
  announcements: Announcement[];
  countdowns: Countdown[];
  assignments: Assignment[];
  recent_rewards: RewardRecord[];
  weekly_flower_total: number;
  student_count: number;
  server_time: string;
}

export interface StudentInfo {
  id: string;
  class_id: string;
  student_no: string;
  name: string;
  gender: string;
  group_id: string | null;
  group_name: string | null;
  active: boolean;
}

export interface GroupInfo {
  id: string;
  class_id: string;
  name: string;
  color: string;
  sort_order: number;
  member_count: number;
}

export interface AutomationRule {
  id: string;
  class_id: string;
  name: string;
  trigger_type: string;
  trigger_config: Record<string, unknown>;
  action_type: string;
  action_config: Record<string, unknown>;
  duration_sec: number;
  priority: number;
  respect_fullscreen: boolean;
  enabled: boolean;
}

export interface PairedDevice {
  id: string;
  device_name: string;
  device_type: string;
  created_at: string;
  last_seen_at: string | null;
  revoked_at: string | null;
}

export interface SecurityStatus {
  is_local_client: boolean;
  remote_access_enabled: boolean;
  lan_ip: string;
  port: number;
  mobile_url: string;
  admin_url: string;
  active_pairing: {
    code: string;
    expires_at: string;
    url: string;
  } | null;
  paired_devices: PairedDevice[];
}

export interface OperationLog {
  id: string;
  command_id: string | null;
  actor: string;
  action: string;
  result_status: string;
  result_message: string;
  created_at: string;
}

export interface DiagnosticsResponse {
  os: string;
  arch: string;
  desktop_host: boolean;
  autostart_enabled: boolean | null;
  db_path: string;
  tts: {
    available: boolean;
    engine: string;
    voices: string[];
    selected_voice: string | null;
    platform_note: string;
  };
  fullscreen: {
    is_fullscreen: boolean;
    app_name: string | null;
    detection_source: string;
    is_teaching_app: boolean;
    os: string;
    notes: string;
  };
  recent_logs: OperationLog[];
}

export interface CommandResult {
  command_id: string;
  status: CommandStatus;
  message: string;
  executed_at: string;
  screen_state: ScreenState;
}
