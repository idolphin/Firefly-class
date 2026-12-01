import { BrowserRouter, Link, Navigate, Route, Routes } from 'react-router-dom';
import { Monitor, ShieldCheck, Smartphone } from 'lucide-react';
import { BrandLogo } from './components/BrandLogo';
import { AdminPage } from './pages/AdminPage';
import { MobilePage } from './pages/MobilePage';
import { ScreenPage } from './pages/ScreenPage';

function LandingPage() {
  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-[#fbf8f1] p-6">
      <BrandLogo />
      <h1 className="mt-5 text-center text-3xl font-extrabold text-stone-900">
        Firefly Class · 萤火班级 V0.1（Phase 0 原型）
      </h1>
      <p className="mt-2 max-w-xl text-center text-sm text-stone-600">
        请选择要进入的界面。学生大屏与教师端严格分离，所有数据存储在本地 SQLite 数据库中并经 WebSocket 实时同步。
      </p>
      <div className="mt-8 grid w-full max-w-3xl grid-cols-1 gap-4 sm:grid-cols-3">
        <Link
          to="/screen"
          className="firefly-card flex flex-col gap-3 rounded-3xl p-6 transition hover:-translate-y-0.5 hover:border-amber-400"
        >
          <Monitor className="h-8 w-8 text-amber-600" />
          <div className="text-lg font-bold text-stone-900">学生大屏</div>
          <p className="text-xs text-stone-500">全屏今日看板、课表浮条、听写/朗读/背诵独立活动界面</p>
        </Link>
        <Link
          to="/admin"
          className="firefly-card flex flex-col gap-3 rounded-3xl p-6 transition hover:-translate-y-0.5 hover:border-amber-400"
        >
          <ShieldCheck className="h-8 w-8 text-teal-600" />
          <div className="text-lg font-bold text-stone-900">教师管理后台</div>
          <p className="text-xs text-stone-500">44人学生名单、通知草稿/上屏分离、自动化与全屏避让、二维码配对</p>
        </Link>
        <Link
          to="/mobile"
          className="firefly-card flex flex-col gap-3 rounded-3xl p-6 transition hover:-translate-y-0.5 hover:border-amber-400"
        >
          <Smartphone className="h-8 w-8 text-indigo-600" />
          <div className="text-lg font-bold text-stone-900">手机遥控端</div>
          <p className="text-xs text-stone-500">适配 Android Chrome / iOS Safari，随时控屏、小喇叭、发红花与听写</p>
        </Link>
      </div>
    </div>
  );
}

export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<LandingPage />} />
        <Route path="/screen" element={<ScreenPage />} />
        <Route path="/admin" element={<AdminPage />} />
        <Route path="/mobile" element={<MobilePage />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </BrowserRouter>
  );
}

export default App;
