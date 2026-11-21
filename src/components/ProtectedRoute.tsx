import { useEffect, useState } from 'react';
import { Navigate, Outlet, useLocation } from 'react-router-dom';
import { doc, updateDoc } from 'firebase/firestore';
import { useAuth } from '../contexts/AuthContext';
import { db } from '../lib/firebase';
import { DEFAULT_GROUP_ID } from '../types';

const AUTH_TIMEOUT_SECONDS = 8;

export const ProtectedRoute = () => {
  const { currentUser, userData, loading, reloadUserData } = useAuth();
  const location = useLocation();
  const [elapsed, setElapsed] = useState(0);
  const [fixingGroup, setFixingGroup] = useState(false);

  // Track how long we've been loading so we can surface a retry button
  // if auth / userData fetch is stalling (e.g. flaky network).
  useEffect(() => {
    if (!loading) {
      setElapsed(0);
      return;
    }
    const start = Date.now();
    const id = setInterval(() => {
      setElapsed(Math.floor((Date.now() - start) / 1000));
    }, 500);
    return () => clearInterval(id);
  }, [loading]);

  // Multi-group migration: legacy user docs created before the groups
  // feature may not have a `groupId` field. Auto-assign them to the
  // default "main" group so they keep working transparently.
  useEffect(() => {
    if (!currentUser || !userData) return;
    if (userData.groupId) return;
    if (fixingGroup) return;
    setFixingGroup(true);
    (async () => {
      try {
        await updateDoc(doc(db, 'users', userData.id), { groupId: DEFAULT_GROUP_ID });
        await reloadUserData();
      } catch (e) {
        console.warn('ProtectedRoute: auto-assign groupId failed', e);
      } finally {
        setFixingGroup(false);
      }
    })();
  }, [currentUser, userData, fixingGroup, reloadUserData]);

  // 1) Loading state — clearer Arabic copy + spinner, with a retry
  //    button that appears after AUTH_TIMEOUT_SECONDS.
  if (loading) {
    const timedOut = elapsed >= AUTH_TIMEOUT_SECONDS;
    return (
      <div className="min-h-screen flex flex-col items-center justify-center bg-slate-50 text-slate-600 gap-4 p-6">
        <div className="w-12 h-12 border-4 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
        <p className="font-bold text-sm text-slate-700">جاري التحقق من حسابك...</p>
        {timedOut && (
          <div className="flex flex-col items-center gap-2 mt-1">
            <p className="text-xs text-amber-600">يبدو أن الاتصال يستغرق وقتاً أطول من المعتاد.</p>
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="px-4 py-2 rounded-xl bg-indigo-600 text-white text-xs font-bold hover:bg-indigo-700 transition-colors"
            >
              إعادة المحاولة
            </button>
          </div>
        )}
      </div>
    );
  }

  // 2) Authenticated but userData failed to load — show a friendly error
  //    instead of getting stuck on a blank loading screen.
  if (currentUser && !userData) {
    return (
      <div className="min-h-screen flex flex-col items-center justify-center bg-slate-50 text-slate-700 gap-3 p-6 text-center">
        <div className="w-14 h-14 rounded-full bg-rose-100 text-rose-600 flex items-center justify-center text-2xl">⚠️</div>
        <p className="font-bold text-slate-800">تعذّر تحميل بيانات حسابك</p>
        <p className="text-xs text-slate-500 max-w-xs">
          حدث خطأ أثناء استرجاع بيانات المستخدم. تأكد من اتصالك بالإنترنت ثم حاول مرة أخرى.
        </p>
        <button
          type="button"
          onClick={() => window.location.reload()}
          className="mt-2 px-4 py-2 rounded-xl bg-indigo-600 text-white text-xs font-bold hover:bg-indigo-700 transition-colors"
        >
          إعادة المحاولة
        </button>
      </div>
    );
  }

  // 3) Not authenticated at all — bounce to login.
  if (!currentUser) {
    return <Navigate to="/login" replace />;
  }

  // 4) First-login setup flow gating.
  const isFirstLogin = userData && userData.role !== 'admin' && userData.isFirstLogin === true;

  if (isFirstLogin && location.pathname !== '/setup') {
    return <Navigate to="/setup" replace />;
  }

  if (!isFirstLogin && location.pathname === '/setup') {
    return <Navigate to="/" replace />;
  }

  return <Outlet />;
};
