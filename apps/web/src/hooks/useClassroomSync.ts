import { useCallback, useEffect, useRef, useState } from 'react';
import { api, ApiError, getWsUrl } from '../api';
import type { DashboardPayload } from '../types';

export type ConnectionState = 'connecting' | 'connected' | 'reconnecting' | 'auth_required' | 'disabled';

export function useClassroomSync() {
  const [dashboard, setDashboard] = useState<DashboardPayload | null>(null);
  const [connection, setConnection] = useState<ConnectionState>('connecting');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const retryRef = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const data = await api.getDashboard();
      setDashboard(data);
      setErrorMessage(null);
      return true;
    } catch (err) {
      if (err instanceof ApiError) {
        setErrorMessage(err.message);
        if (err.status === 401) {
          setConnection('auth_required');
          return false;
        }
        if (err.status === 403) {
          setConnection('disabled');
          return false;
        }
      } else {
        setErrorMessage('无法连接到教室电脑本地服务');
      }
      return false;
    }
  }, []);

  useEffect(() => {
    let disposed = false;

    const connectWs = async () => {
      const ok = await refresh();
      if (!ok || disposed) return;

      try {
        const ws = new WebSocket(getWsUrl());
        wsRef.current = ws;

        ws.onopen = () => {
          if (!disposed) setConnection('connected');
        };

        ws.onmessage = (evt) => {
          try {
            const msg = JSON.parse(evt.data);
            if (msg.type === 'dashboard_snapshot' && msg.payload) {
              setDashboard(msg.payload as DashboardPayload);
              setErrorMessage(null);
            }
          } catch {
            // ignore malformed ws message
          }
        };

        ws.onclose = () => {
          if (disposed) return;
          setConnection((prev) =>
            prev === 'auth_required' || prev === 'disabled' ? prev : 'reconnecting',
          );
          retryRef.current = window.setTimeout(connectWs, 2500);
        };

        ws.onerror = () => {
          ws.close();
        };
      } catch {
        if (!disposed) {
          setConnection('reconnecting');
          retryRef.current = window.setTimeout(connectWs, 3000);
        }
      }
    };

    connectWs();

    return () => {
      disposed = true;
      if (retryRef.current) window.clearTimeout(retryRef.current);
      wsRef.current?.close();
    };
  }, [refresh]);

  return { dashboard, connection, errorMessage, refresh };
}
