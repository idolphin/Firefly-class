export type CardKind = "note" | "timetable";

export type CardColor =
  | "cream"
  | "navy"
  | "amber"
  | "sky"
  | "teal"
  | "mint"
  | "snow"
  | "coral";

export type BackdropMode = "wallpaper" | "transparent";

export type FontFamily = "handwriting" | "wenkai" | "sans";

export const FONT_FAMILY_OPTIONS: { id: FontFamily; label: string; stack: string }[] = [
  {
    id: "handwriting",
    label: "悠哉手写",
    stack: '"Yozai", "LXGW WenKai Lite", "Hannotate SC", "KaiTi", "STKaiti", cursive, sans-serif',
  },
  {
    id: "wenkai",
    label: "霞鹜文楷",
    stack: '"LXGW WenKai Lite", "KaiTi", "STKaiti", serif',
  },
  {
    id: "sans",
    label: "系统黑体",
    stack: '"PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Microsoft YaHei", system-ui, sans-serif',
  },
];

export function resolveFontStack(family?: FontFamily): string {
  const found = FONT_FAMILY_OPTIONS.find((f) => f.id === (family ?? "handwriting"));
  return found?.stack ?? FONT_FAMILY_OPTIONS[0].stack;
}

export interface BoardCard {
  id: string;
  kind: CardKind;
  title: string;
  content: string;
  color: CardColor;
  column_index: number;
  sort_order: number;
  updated_at: string;
}

export interface TimetablePeriod {
  weekday: number;
  period_index: number;
  section: "morning" | "afternoon";
  label: string;
  subject: string;
}

export interface TodaySchedule {
  weekday: number;
  weekday_label: string;
  is_weekend: boolean;
  morning: TimetablePeriod[];
  afternoon: TimetablePeriod[];
}

export interface BoardConfig {
  font_scale: number;
  font_family: FontFamily;
  left_margin_px: number;
  backdrop_mode: BackdropMode;
  pinned_to_desktop: boolean;
  remote_access_enabled: boolean;
}

export interface LanInfo {
  lan_ip: string;
  port: number;
  mobile_url: string;
  remote_access_enabled: boolean;
  paired_device_count: number;
  is_desktop_host: boolean;
}

export interface PairedDeviceInfo {
  id: string;
  device_name: string;
  created_at: string;
  last_seen_at?: string | null;
}

export interface BoardPayload {
  today_date_label: string;
  today_iso: string;
  weekday: number;
  weekday_label: string;
  cards: BoardCard[];
  today_schedule: TodaySchedule;
  weekly_timetable: TimetablePeriod[];
  config: BoardConfig;
  lan: LanInfo;
}

export interface PairingCodeResponse {
  code: string;
  expires_at: string;
  mobile_pair_url: string;
  lan_ip: string;
  port: number;
}

export interface CardColorTheme {
  id: CardColor;
  label: string;
  bg: string;
  title: string;
  body: string;
  muted: string;
  ring: string;
}

export const CARD_COLORS: Record<CardColor, CardColorTheme> = {
  cream: {
    id: "cream",
    label: "暖米白",
    bg: "#f3f1ea",
    title: "#22262a",
    body: "#2c3136",
    muted: "#6d737a",
    ring: "#d8d3c4",
  },
  navy: {
    id: "navy",
    label: "深藏青",
    bg: "#2b3e60",
    title: "#ffffff",
    body: "#eef3fa",
    muted: "#bccae0",
    ring: "#4c6799",
  },
  amber: {
    id: "amber",
    label: "暖明黄",
    bg: "#f5be4e",
    title: "#241f15",
    body: "#2b2416",
    muted: "#6d551e",
    ring: "#d69d2c",
  },
  sky: {
    id: "sky",
    label: "晴空蓝",
    bg: "#68b5e0",
    title: "#112838",
    body: "#163245",
    muted: "#2d5570",
    ring: "#4a99c7",
  },
  teal: {
    id: "teal",
    label: "青黛绿",
    bg: "#4a8383",
    title: "#ffffff",
    body: "#edfafa",
    muted: "#c5e4e4",
    ring: "#6ea6a6",
  },
  mint: {
    id: "mint",
    label: "浅薄荷",
    bg: "#cde4dc",
    title: "#1e332d",
    body: "#243c35",
    muted: "#4f6e64",
    ring: "#a2c9bc",
  },
  snow: {
    id: "snow",
    label: "素雅白",
    bg: "#f4f7fa",
    title: "#202934",
    body: "#2e3946",
    muted: "#677586",
    ring: "#d2dce6",
  },
  coral: {
    id: "coral",
    label: "浅暖橘",
    bg: "#f2a68d",
    title: "#2e1610",
    body: "#3b1d15",
    muted: "#743e2e",
    ring: "#d98468",
  },
};

export const CARD_COLOR_LIST: CardColorTheme[] = Object.values(CARD_COLORS);

export const WEEKDAY_TABS: { weekday: number; label: string; short: string }[] = [
  { weekday: 1, label: "星期一", short: "周一" },
  { weekday: 2, label: "星期二", short: "周二" },
  { weekday: 3, label: "星期三", short: "周三" },
  { weekday: 4, label: "星期四", short: "周四" },
  { weekday: 5, label: "星期五", short: "周五" },
  { weekday: 6, label: "星期六", short: "周六" },
  { weekday: 7, label: "星期日", short: "周日" },
];
