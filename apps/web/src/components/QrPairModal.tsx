import { useCallback, useEffect, useState } from "react";
import QRCode from "qrcode";
import { RefreshCw, Smartphone, Trash2, X } from "lucide-react";
import { boardApi } from "../api";
import type { BoardConfig, LanInfo, PairedDeviceInfo, PairingCodeResponse } from "../types";

interface QrPairModalProps {
  lan: LanInfo;
  config: BoardConfig;
  onToggleRemote: (enabled: boolean) => Promise<void>;
  onClose: () => void;
}

export function QrPairModal({ lan, config, onToggleRemote, onClose }: QrPairModalProps) {
  const [pairing, setPairing] = useState<PairingCodeResponse | null>(null);
  const [qrDataUrl, setQrDataUrl] = useState<string>("");
  const [devices, setDevices] = useState<PairedDeviceInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [codeRes, devRes] = await Promise.all([
        boardApi.createPairingCode(),
        boardApi.listPairedDevices(),
      ]);
      setPairing(codeRes);
      setDevices(devRes.devices);
      const url = await QRCode.toDataURL(codeRes.mobile_pair_url, {
        width: 220,
        margin: 1,
        color: { dark: "#1e293b", light: "#ffffff" },
      });
      setQrDataUrl(url);
    } catch (err) {
      setError(err instanceof Error ? err.message : "生成二维码失败");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const handleRevoke = async (id: string) => {
    await boardApi.revokePairedDevice(id);
    const devRes = await boardApi.listPairedDevices();
    setDevices(devRes.devices);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/35 p-4 backdrop-blur-[2px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="手机扫码编辑"
        className="w-full max-w-md rounded-3xl bg-white p-6 shadow-2xl"
      >
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Smartphone className="h-5 w-5 text-sky-600" />
            <h3 className="text-lg font-bold text-slate-800">手机扫码快捷修改</h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-full p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600"
            aria-label="关闭"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Remote toggle */}
        <div className="mb-4 flex items-center justify-between rounded-2xl bg-slate-50 px-4 py-3">
          <div>
            <div className="text-sm font-semibold text-slate-800">允许手机局域网编辑</div>
            <div className="text-xs text-slate-500">手机与教室电脑连接同一校园 Wi-Fi 即可</div>
          </div>
          <button
            type="button"
            onClick={() => void onToggleRemote(!config.remote_access_enabled)}
            className={[
              "relative h-6 w-11 rounded-full transition-colors",
              config.remote_access_enabled ? "bg-sky-500" : "bg-slate-300",
            ].join(" ")}
            aria-label="切换手机局域网编辑"
          >
            <span
              className={[
                "absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform",
                config.remote_access_enabled ? "left-5" : "left-0.5",
              ].join(" ")}
            />
          </button>
        </div>

        {config.remote_access_enabled ? (
          <div className="flex flex-col items-center rounded-2xl border border-slate-100 bg-slate-50/70 p-4 text-center">
            {loading ? (
              <div className="flex h-[220px] items-center justify-center text-sm text-slate-400">
                正在生成配对二维码…
              </div>
            ) : error ? (
              <div className="py-8 text-sm text-rose-600">{error}</div>
            ) : (
              <>
                {qrDataUrl && (
                  <img
                    src={qrDataUrl}
                    alt="手机扫码配对二维码"
                    className="h-[200px] w-[200px] rounded-xl bg-white p-2 shadow-sm"
                  />
                )}
                <div className="mt-3 text-xs text-slate-500">
                  手机微信/相机扫码即自动配对（5 分钟有效）
                </div>
                {pairing && (
                  <div className="mt-2 flex items-center gap-2">
                    <span className="rounded-lg bg-white px-2.5 py-1 font-mono text-sm font-bold tracking-widest text-slate-800 shadow-xs">
                      配对码 {pairing.code}
                    </span>
                    <button
                      type="button"
                      onClick={() => void loadAll()}
                      className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs font-medium text-sky-600 hover:bg-sky-50"
                    >
                      <RefreshCw className="h-3.5 w-3.5" /> 刷新
                    </button>
                  </div>
                )}
                <div className="mt-2 break-all font-mono text-[11px] text-slate-400">
                  {lan.mobile_url}
                </div>
              </>
            )}
          </div>
        ) : (
          <div className="rounded-2xl bg-slate-50 p-6 text-center text-sm text-slate-500">
            已关闭手机远程编辑，当前仅限教室电脑本机修改。
          </div>
        )}

        {/* Paired devices */}
        <div className="mt-4">
          <div className="mb-2 text-xs font-semibold text-slate-500">
            已配对手机（{devices.length}）
          </div>
          {devices.length === 0 ? (
            <p className="text-xs text-slate-400">暂未配对手机设备</p>
          ) : (
            <div className="max-h-32 space-y-1.5 overflow-y-auto">
              {devices.map((dev) => (
                <div
                  key={dev.id}
                  className="flex items-center justify-between rounded-xl bg-slate-50 px-3 py-2 text-sm"
                >
                  <span className="font-medium text-slate-700">{dev.device_name}</span>
                  <button
                    type="button"
                    onClick={() => void handleRevoke(dev.id)}
                    className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-rose-600 hover:bg-rose-50"
                  >
                    <Trash2 className="h-3.5 w-3.5" /> 移除
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
