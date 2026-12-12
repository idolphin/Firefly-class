import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, boardApi, getWsUrl } from "../api";
import type { BoardPayload } from "../types";

interface UseBoardSyncOptions {
  token?: string | null;
  enabled?: boolean;
  onOpenQr?: () => void;
  onAuthError?: (message: string) => void;
}

export function useBoardSync(options: UseBoardSyncOptions = {}) {
  const { token = null, enabled = true, onOpenQr, onAuthError } = options;
  const [board, setBoard] = useState<BoardPayload | null>(null);
  const [connected, setConnected] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const onOpenQrRef = useRef(onOpenQr);
  onOpenQrRef.current = onOpenQr;
  const onAuthErrorRef = useRef(onAuthError);
  onAuthErrorRef.current = onAuthError;

  const refresh = useCallback(async () => {
    if (!enabled) return;
    try {
      const data = await boardApi.fetchBoard(token);
      setBoard(data);
      setError(null);
    } catch (err) {
      if (err instanceof ApiError && (err.status === 401 || err.status === 403)) {
        onAuthErrorRef.current?.(err.message);
      }
      setError(err instanceof Error ? err.message : "无法连接到本地看板服务");
    } finally {
      setLoading(false);
    }
  }, [enabled, token]);

  useEffect(() => {
    if (!enabled) {
      setLoading(false);
      return;
    }

    let disposed = false;
    let ws: WebSocket | null = null;
    let retryTimer: number | null = null;

    void refresh();

    const connect = () => {
      if (disposed) return;
      try {
        ws = new WebSocket(getWsUrl(token));
        ws.onopen = () => {
          if (!disposed) setConnected(true);
        };
        ws.onmessage = (event) => {
          if (disposed) return;
          try {
            const msg = JSON.parse(event.data as string) as {
              type?: string;
              payload?: BoardPayload;
            };
            if (msg.type === "board_updated" && msg.payload) {
              setBoard(msg.payload);
              setError(null);
              setLoading(false);
            } else if (msg.type === "open_qr_modal") {
              onOpenQrRef.current?.();
            }
          } catch {
            // ignore malformed frames
          }
        };
        ws.onclose = () => {
          if (disposed) return;
          setConnected(false);
          retryTimer = window.setTimeout(connect, 2500);
        };
        ws.onerror = () => {
          ws?.close();
        };
      } catch {
        retryTimer = window.setTimeout(connect, 2500);
      }
    };

    connect();

    return () => {
      disposed = true;
      if (retryTimer !== null) window.clearTimeout(retryTimer);
      ws?.close();
    };
  }, [enabled, token, refresh]);

  return { board, connected, loading, error, refresh };
}
