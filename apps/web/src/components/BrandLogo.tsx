import { useEffect, useState } from 'react';
import QRCode from 'qrcode';

export function BrandLogo({ compact = false }: { compact?: boolean }) {
  return (
    <div className="inline-flex items-center gap-2.5 select-none">
      <span className="relative flex h-9 w-9 items-center justify-center rounded-xl bg-[#242a2e] shadow-sm">
        <span className="h-4 w-4 rounded-full bg-amber-400 shadow-[0_0_14px_4px_rgba(251,191,36,0.75)]" />
        <span className="absolute h-2 w-2 rounded-full bg-amber-100" />
      </span>
      {!compact && (
        <div className="leading-tight">
          <div className="text-base font-bold tracking-tight text-stone-900">萤火班级</div>
          <div className="text-[11px] font-medium tracking-wide text-amber-700">Firefly Class</div>
        </div>
      )}
    </div>
  );
}

export function QrCodeSvg({ value, size = 180 }: { value: string; size?: number }) {
  const [svg, setSvg] = useState<string>('');

  useEffect(() => {
    let active = true;
    QRCode.toString(value, { type: 'svg', width: size, margin: 1, color: { dark: '#1e2421', light: '#ffffff' } })
      .then((res) => {
        if (active) setSvg(res);
      })
      .catch(() => {
        if (active) setSvg('');
      });
    return () => {
      active = false;
    };
  }, [value, size]);

  if (!svg) {
    return (
      <div
        style={{ width: size, height: size }}
        className="flex items-center justify-center rounded-xl border border-stone-200 bg-stone-50 text-xs text-stone-400"
      >
        生成二维码中...
      </div>
    );
  }

  return (
    <div
      className="inline-block overflow-hidden rounded-xl border border-amber-200 bg-white p-2 shadow-sm"
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
