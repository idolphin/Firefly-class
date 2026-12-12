import type {
  BoardCard,
  BoardConfig,
  BoardPayload,
  CardColor,
  PairedDeviceInfo,
  PairingCodeResponse,
  TimetablePeriod,
} from "./types";

const TOKEN_STORAGE_KEY = "firefly_board_mobile_token";

export function getApiBase(): string {
  const { protocol, hostname, port } = window.location;
  // Tauri bundled production asset protocol or Vite dev server connects to local 47820
  if (
    protocol === "tauri:" ||
    protocol === "asset:" ||
    hostname === "tauri.localhost" ||
    port === "5173"
  ) {
    return "http://127.0.0.1:47820";
  }
  return "";
}

export function getWsUrl(token?: string | null): string {
  const base = getApiBase();
  let wsBase: string;
  if (base) {
    wsBase = base.replace(/^http/, "ws");
  } else {
    const wsProto = window.location.protocol === "https:" ? "wss:" : "ws:";
    wsBase = `${wsProto}//${window.location.host}`;
  }
  const suffix = token ? `?token=${encodeURIComponent(token)}` : "";
  return `${wsBase}/ws${suffix}`;
}

export function getSavedMobileToken(): string | null {
  try {
    return window.localStorage.getItem(TOKEN_STORAGE_KEY);
  } catch {
    return null;
  }
}

export function saveMobileToken(token: string | null): void {
  try {
    if (token) {
      window.localStorage.setItem(TOKEN_STORAGE_KEY, token);
    } else {
      window.localStorage.removeItem(TOKEN_STORAGE_KEY);
    }
  } catch {
    // ignore storage failures
  }
}

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function request<T>(
  path: string,
  options: RequestInit = {},
  token?: string | null,
): Promise<T> {
  const headers = new Headers(options.headers);
  if (options.body && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  if (token) {
    headers.set("Authorization", `Bearer ${token}`);
  }

  const res = await fetch(`${getApiBase()}${path}`, {
    ...options,
    headers,
  });

  if (!res.ok) {
    let msg = `请求失败 (${res.status})`;
    try {
      const data = (await res.json()) as { error?: string };
      if (data?.error) msg = data.error;
    } catch {
      // ignore json parse error
    }
    throw new ApiError(res.status, msg);
  }

  return (await res.json()) as T;
}

export const boardApi = {
  fetchBoard(token?: string | null): Promise<BoardPayload> {
    return request<BoardPayload>("/api/board", { method: "GET" }, token);
  },

  createCard(
    input: {
      title: string;
      content: string;
      color: CardColor;
      column_index: number;
      sort_order?: number;
    },
    token?: string | null,
  ): Promise<BoardCard> {
    return request<BoardCard>(
      "/api/cards",
      { method: "POST", body: JSON.stringify(input) },
      token,
    );
  },

  updateCard(
    id: string,
    input: Partial<{
      title: string;
      content: string;
      color: CardColor;
      column_index: number;
      sort_order: number;
    }>,
    token?: string | null,
  ): Promise<BoardCard> {
    return request<BoardCard>(
      `/api/cards/${encodeURIComponent(id)}`,
      { method: "PATCH", body: JSON.stringify(input) },
      token,
    );
  },

  deleteCard(id: string, token?: string | null): Promise<{ deleted: boolean }> {
    return request<{ deleted: boolean }>(
      `/api/cards/${encodeURIComponent(id)}`,
      { method: "DELETE" },
      token,
    );
  },

  saveTimetable(
    periods: TimetablePeriod[],
    token?: string | null,
  ): Promise<{ periods: TimetablePeriod[] }> {
    return request<{ periods: TimetablePeriod[] }>(
      "/api/timetable",
      { method: "PUT", body: JSON.stringify({ periods }) },
      token,
    );
  },

  updateConfig(
    patch: Partial<BoardConfig>,
    token?: string | null,
  ): Promise<{ config: BoardConfig; message: string }> {
    return request<{ config: BoardConfig; message: string }>(
      "/api/config",
      { method: "PATCH", body: JSON.stringify(patch) },
      token,
    );
  },

  createPairingCode(): Promise<PairingCodeResponse> {
    return request<PairingCodeResponse>("/api/pairing/code", { method: "POST" });
  },

  completePairing(
    code: string,
    deviceName: string,
  ): Promise<{ token: string; device_id: string; device_name: string }> {
    return request("/api/pairing/complete", {
      method: "POST",
      body: JSON.stringify({ code, device_name: deviceName }),
    });
  },

  listPairedDevices(): Promise<{ devices: PairedDeviceInfo[] }> {
    return request<{ devices: PairedDeviceInfo[] }>("/api/pairing/devices", {
      method: "GET",
    });
  },

  revokePairedDevice(id: string): Promise<{ revoked: boolean }> {
    return request<{ revoked: boolean }>(
      `/api/pairing/devices/${encodeURIComponent(id)}`,
      { method: "DELETE" },
    );
  },
};
