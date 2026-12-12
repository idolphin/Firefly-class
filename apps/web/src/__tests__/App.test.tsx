import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import type { BoardPayload } from "../types";

const mockBoard: BoardPayload = {
  today_date_label: "11月26日",
  today_iso: "2026-11-26",
  weekday: 4,
  weekday_label: "星期四",
  cards: [
    {
      id: "card-chinese",
      kind: "note",
      title: "语文",
      content: "1. 完成《同步练习》第46—47页。",
      color: "cream",
      column_index: 0,
      sort_order: 10,
      updated_at: "2026-11-26T08:00:00Z",
    },
    {
      id: "card-english",
      kind: "note",
      title: "英语",
      content: "1. 背诵并默写单词。",
      color: "navy",
      column_index: 1,
      sort_order: 10,
      updated_at: "2026-11-26T08:00:00Z",
    },
    {
      id: "card-timetable",
      kind: "timetable",
      title: "今日课表",
      content: "",
      color: "amber",
      column_index: 2,
      sort_order: 10,
      updated_at: "2026-11-26T08:00:00Z",
    },
  ],
  today_schedule: {
    weekday: 4,
    weekday_label: "星期四",
    is_weekend: false,
    morning: [
      { weekday: 4, period_index: 1, section: "morning", label: "第1节", subject: "语文" },
      { weekday: 4, period_index: 2, section: "morning", label: "第2节", subject: "数学" },
    ],
    afternoon: [
      { weekday: 4, period_index: 5, section: "afternoon", label: "第5节", subject: "体育" },
    ],
  },
  weekly_timetable: [
    { weekday: 4, period_index: 1, section: "morning", label: "第1节", subject: "语文" },
    { weekday: 4, period_index: 2, section: "morning", label: "第2节", subject: "数学" },
    { weekday: 4, period_index: 5, section: "afternoon", label: "第5节", subject: "体育" },
  ],
  config: {
    font_scale: 1,
    font_family: "handwriting",
    left_margin_px: 168,
    backdrop_mode: "wallpaper",
    pinned_to_desktop: true,
    remote_access_enabled: true,
  },
  lan: {
    lan_ip: "192.168.1.10",
    port: 47820,
    mobile_url: "http://192.168.1.10:47820/mobile",
    remote_access_enabled: true,
    paired_device_count: 0,
    is_desktop_host: false,
  },
};

class MockWebSocket {
  onopen: (() => void) | null = null;
  onmessage: ((ev: { data: string }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor() {
    setTimeout(() => this.onopen?.(), 0);
  }
  close() {}
}

describe("Firefly Class slim board", () => {
  beforeEach(() => {
    window.history.pushState({}, "", "/");
    vi.stubGlobal("WebSocket", MockWebSocket);
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue({
        ok: true,
        json: async () => mockBoard,
      }),
    );
  });

  it("renders the 3-column card board and opens editor on double-click", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByTestId("board-card-card-chinese")).toBeInTheDocument();
    });

    expect(screen.getByText("今日课表")).toBeInTheDocument();
    expect(screen.getByText("第1节")).toBeInTheDocument();
    expect(screen.getByText("体育")).toBeInTheDocument();

    fireEvent.doubleClick(screen.getByTestId("board-card-card-chinese"));
    expect(screen.getByRole("dialog", { name: "编辑卡片" })).toBeInTheDocument();
  });

  it("opens weekly timetable editor when double-clicking 今日课表", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByTestId("board-card-card-timetable")).toBeInTheDocument();
    });

    fireEvent.doubleClick(screen.getByTestId("board-card-card-timetable"));
    expect(screen.getByRole("dialog", { name: "编辑周课表" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "周四" })).toBeInTheDocument();
  });
});
