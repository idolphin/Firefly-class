import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { ScreenView } from '../pages/ScreenPage';
import type { DashboardPayload } from '../types';

const mockDashboard: DashboardPayload = {
  class_info: {
    id: 'class-401',
    name: '四年级（1）班',
    grade: '四年级',
    academic_year: '2026-2027学年第一学期',
    motto: '微光成炬，向阳生长',
  },
  screen_state: {
    mode: 'today_board',
    previous_mode: 'today_board',
    dnd_until: null,
    dnd_reason: null,
    auto_restore_at: null,
    auto_restore_rule_name: null,
    spotlight_announcement_id: null,
    active_activity: null,
    fullscreen_detected: false,
    foreground_app_name: null,
    simulated_fullscreen_app: null,
    tts_speaking: false,
    tts_current_text: null,
    font_scale: 1.0,
    display_config: {
      theme: 'firefly_warm',
      layout: 'standard',
      font_scale: 1.0,
      target_display: 'primary',
      show_announcements: true,
      show_timetable: true,
      show_current_next: true,
      show_assignments: true,
      show_countdowns: true,
      show_rewards: true,
      show_motto: true,
    },
    updated_at: '2026-12-07T01:00:00Z',
  },
  schedule: {
    date: '2026-12-07',
    weekday: 1,
    weekday_label: '星期一',
    week_number: 15,
    week_parity: 'odd',
    week_parity_label: '单周',
    holiday_note: null,
    phase: 'in_class',
    phase_label: '上课中',
    current_period: {
      time_slot_id: 'slot-1',
      slot_name: '第一节',
      start_time: '08:30',
      end_time: '09:10',
      subject_id: 'sub-cn',
      subject_name: '语文',
      short_name: '语',
      color: '#d97706',
      prep_note: '请拿出语文课本',
      is_overridden: false,
      override_note: null,
      status: 'current',
    },
    next_period: {
      time_slot_id: 'slot-2',
      slot_name: '第二节',
      start_time: '09:20',
      end_time: '10:00',
      subject_id: 'sub-math',
      subject_name: '数学',
      short_name: '数',
      color: '#2563eb',
      prep_note: '请准备数学书和直尺',
      is_overridden: false,
      override_note: null,
      status: 'upcoming',
    },
    minutes_until_next: 35,
    today_periods: [],
  },
  announcements: [
    {
      id: 'ann-1',
      class_id: 'class-401',
      title: '今日大课间温馨提醒',
      content: '请同学们按小组整理桌面书籍。',
      status: 'published',
      is_pinned: true,
      starts_at: null,
      expires_at: null,
      updated_at: '2026-12-07T01:00:00Z',
    },
  ],
  countdowns: [
    {
      id: 'cd-1',
      class_id: 'class-401',
      title: '四年级朗读与古诗文展示周',
      target_date: '2026-12-18',
      color: '#d97706',
      priority: 10,
      is_featured: true,
      archived: false,
    },
  ],
  assignments: [
    {
      id: 'asg-1',
      class_id: 'class-401',
      subject_id: 'sub-cn',
      subject_name: '语文',
      title: '《观潮》生字词摘抄',
      description: '工整抄写重点词语两遍',
      assign_date: '2026-12-07',
      due_at: '明日 08:20',
      attachment_path: 'assignments/sample_guide.txt',
      submitted_count: 36,
      missing_count: 3,
      makeup_count: 2,
      excused_count: 1,
      pending_count: 2,
      total_students: 44,
    },
  ],
  recent_rewards: [],
  weekly_flower_total: 12,
  student_count: 44,
  server_time: '2026-12-07T01:00:00Z',
};

describe('Student Screen privacy, display modes & Phase 1 configuration', () => {
  it('renders Today Board without exposing missing homework counts or student names', () => {
    render(<ScreenView dashboard={mockDashboard} now={new Date('2026-12-07T08:45:00')} connection="connected" />);
    expect(screen.getByText('四年级（1）班')).toBeInTheDocument();
    expect(screen.getByText('今日大课间温馨提醒')).toBeInTheDocument();
    expect(screen.getByText('《观潮》生字词摘抄')).toBeInTheDocument();
    expect(screen.getByText(/第 15 周 · 单周/)).toBeInTheDocument();
    expect(screen.queryByText(/36\/44/)).not.toBeInTheDocument();
    expect(screen.queryByText(/未交/)).not.toBeInTheDocument();
  });

  it('hides dictation answer on Student Screen until teacher explicitly reveals it', () => {
    const dictDash: DashboardPayload = {
      ...mockDashboard,
      screen_state: {
        ...mockDashboard.screen_state,
        mode: 'activity',
        active_activity: {
          activity_type: 'dictation',
          title: '第一单元听写',
          subtitle: '学生大屏默认隐藏答案',
          step_index: 2,
          step_total: 5,
          visible_text: '奇观',
          hide_mode: null,
          paused: false,
          reveal_answer: false,
        },
      },
    };
    render(<ScreenView dashboard={dictDash} now={new Date('2026-12-07T08:45:00')} connection="connected" />);
    expect(screen.getByText(/第 2/)).toBeInTheDocument();
    expect(screen.queryByText('奇观')).not.toBeInTheDocument();
  });

  it('respects module visibility switches, compact layout, and dark theme', () => {
    const customDash: DashboardPayload = {
      ...mockDashboard,
      screen_state: {
        ...mockDashboard.screen_state,
        display_config: {
          ...mockDashboard.screen_state.display_config,
          theme: 'evening_dark',
          layout: 'compact',
          show_rewards: false,
          show_countdowns: false,
          show_motto: false,
        },
      },
    };
    const { container } = render(
      <ScreenView dashboard={customDash} now={new Date('2026-12-07T08:45:00')} connection="connected" />,
    );
    const root = container.firstElementChild;
    expect(root?.getAttribute('data-theme')).toBe('evening_dark');
    expect(root?.getAttribute('data-layout')).toBe('compact');
    expect(screen.queryByText('近期表扬与小组成果')).not.toBeInTheDocument();
    expect(screen.queryByText('班级倒数日')).not.toBeInTheDocument();
    expect(screen.queryByText('微光成炬，向阳生长')).not.toBeInTheDocument();
  });
});
