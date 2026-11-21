// ============================================================================
// AdminRoute — premium role-gate for /admin/* routes.
//
// Behavior:
//   1. Role check — admin OR assistant OR chorus_admin may pass.
//   2. Premium loading UI — "صلاحية مطلوبة..." with cosmic spinner.
//   3. Forbidden redirect — if a deacon/parent hits /admin/*, show a rose
//      toast "ليس لديك صلاحية الوصول لهذه الصفحة" for 1.5s then redirect
//      to "/".
//   4. Safety net — final <Navigate to="/" replace /> for the edge case
//      where !userData after loading has finished.
// ============================================================================

import { useEffect, useState } from 'react';
import { Navigate, Outlet, useNavigate } from 'react-router-dom';
import { useAuth } from '../contexts/AuthContext';
import { Loader2, ShieldAlert } from 'lucide-react';

const FORBIDDEN_TOAST_MS = 1500;

export const AdminRoute = () => {
  const { userData, loading } = useAuth();
  const navigate = useNavigate();
  const [forbidden, setForbidden] = useState(false);

  // Once userData has loaded and the user is NOT admin/assistant/chorus_admin,
  // surface a short "ليس لديك صلاحية الوصول لهذه الصفحة" toast then redirect
  // to "/".
  useEffect(() => {
    if (loading) return;
    if (!userData) return;
    if (
      userData.role === 'admin' ||
      userData.role === 'assistant' ||
      userData.role === 'chorus_admin'
    ) {
      return;
    }
    setForbidden(true);
    const t = setTimeout(() => navigate('/', { replace: true }), FORBIDDEN_TOAST_MS);
    return () => clearTimeout(t);
  }, [loading, userData, navigate]);

  // 1) Premium loading UI — "صلاحية مطلوبة..." with cosmic spinner.
  if (loading) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        <div className="card-premium p-8 max-w-md w-full text-center">
          <div className="relative w-14 h-14 mx-auto mb-4 flex items-center justify-center">
            <div
              className="absolute inset-0 rounded-full opacity-40 blur-xl"
              style={{
                background:
                  'radial-gradient(circle, rgba(245,194,66,0.55) 0%, transparent 70%)',
              }}
            />
            <Loader2 className="relative w-10 h-10 text-amber-400 animate-spin animate-pulse-glow" />
          </div>
          <p className="text-base font-black text-gradient-gold">صلاحية مطلوبة...</p>
          <p className="text-xs text-slate-400 mt-1">نتحقق من صلاحيات الإدارة الخاصة بك</p>
        </div>
      </div>
    );
  }

  // 2) Allow admin / assistant / chorus_admin to pass.
  if (
    userData &&
    (userData.role === 'admin' ||
      userData.role === 'assistant' ||
      userData.role === 'chorus_admin')
  ) {
    return <Outlet />;
  }

  // 3) Forbidden: show rose toast inline before the scheduled redirect fires.
  if (forbidden || !userData) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        {/* Rose toast */}
        <div className="fixed top-6 left-1/2 -translate-x-1/2 z-50 px-4 py-3 rounded-2xl bg-gradient-to-r from-rose-600 to-rose-500 text-white text-sm font-bold shadow-lg shadow-rose-500/30 flex items-center gap-2 animate-fade-in-up">
          <ShieldAlert className="w-4 h-4" />
          ليس لديك صلاحية الوصول لهذه الصفحة
        </div>
        <div className="card-premium p-8 max-w-md w-full text-center">
          <div className="w-14 h-14 mx-auto rounded-full bg-rose-500/15 border border-rose-400/30 flex items-center justify-center mb-3">
            <ShieldAlert className="w-7 h-7 text-rose-400" />
          </div>
          <p className="text-sm font-black text-white">الوصول محظور</p>
          <p className="text-xs text-slate-400 mt-1">سيتم تحويلك للصفحة الرئيسية...</p>
        </div>
      </div>
    );
  }

  // 4) Fallback safety net (shouldn't normally reach here — covers the
  //    edge case where !userData after loading has finished).
  return <Navigate to="/" replace />;
};
