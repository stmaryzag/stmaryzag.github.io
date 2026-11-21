import { useEffect, useState } from 'react';
import { Navigate, Outlet, useNavigate } from 'react-router-dom';
import { useAuth } from '../contexts/AuthContext';

const FORBIDDEN_TOAST_MS = 1500;

export const AdminRoute = () => {
  const { userData, loading } = useAuth();
  const navigate = useNavigate();
  const [forbidden, setForbidden] = useState(false);

  // Once userData has loaded and the user is NOT admin/assistant, surface
  // a short "ليس لديك صلاحية الوصول لهذه الصفحة" toast then redirect to "/".
  useEffect(() => {
    if (loading) return;
    if (!userData) return;
    if (userData.role === 'admin' || userData.role === 'assistant') return;
    setForbidden(true);
    const t = setTimeout(() => navigate('/', { replace: true }), FORBIDDEN_TOAST_MS);
    return () => clearTimeout(t);
  }, [loading, userData, navigate]);

  if (loading) {
    return (
      <div className="min-h-screen flex flex-col items-center justify-center bg-slate-50 gap-3">
        <div className="w-10 h-10 border-4 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
        <p className="font-bold text-xs text-slate-600">صلاحية مطلوبة...</p>
      </div>
    );
  }

  // Only allow admin or assistant to access the admin routes.
  if (userData && (userData.role === 'admin' || userData.role === 'assistant')) {
    return <Outlet />;
  }

  // Forbidden: show toast inline before the scheduled redirect fires.
  if (forbidden || !userData) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-slate-50">
        <div className="fixed top-6 left-1/2 -translate-x-1/2 z-50 px-4 py-3 rounded-2xl bg-rose-600 text-white text-sm font-bold shadow-lg">
          ليس لديك صلاحية الوصول لهذه الصفحة
        </div>
      </div>
    );
  }

  // Fallback safety net (shouldn't normally reach here).
  return <Navigate to="/" replace />;
};
