// ============================================================================
// ProtectedRoute — premium auth gate with cosmic loading UI + auto-repair.
//
// Behavior:
//   1. Premium loading state — full-screen cosmic background + centered
//      glass card with animated spinner + "جاري التحقق من حسابك..." in
//      text-gradient-gold.
//   2. Timeout — after 8 seconds, show "إعادة المحاولة" button that
//      triggers window.location.reload().
//   3. Error fallback — if currentUser exists but userData is null and
//      loading is false, show a .card-premium error with AlertCircle +
//      "تعذّر تحميل بيانات حسابك" + retry button.
//   4. Auto-assign groupId — if userData has no groupId, patch the user
//      doc with `groupId: DEFAULT_GROUP_ID` (='main') then reloadUserData.
//      Guarded by a `fixingGroup` ref to prevent double-runs in StrictMode.
//   5. First-login gating — preserve existing /setup redirect logic.
// ============================================================================

import { useEffect, useRef, useState } from 'react';
import { Navigate, Outlet, useLocation } from 'react-router-dom';
import { doc, updateDoc } from 'firebase/firestore';
import { useAuth } from '../contexts/AuthContext';
import { db } from '../lib/firebase';
import { DEFAULT_GROUP_ID } from '../types';
import { AlertCircle, Loader2, RefreshCw } from 'lucide-react';

const AUTH_TIMEOUT_SECONDS = 8;

export const ProtectedRoute = () => {
  const { currentUser, userData, loading, reloadUserData } = useAuth();
  const location = useLocation();
  const [elapsed, setElapsed] = useState(0);
  const fixingGroupRef = useRef(false);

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
  // Ref-guard prevents double-runs in React StrictMode / concurrent mode.
  useEffect(() => {
    if (!currentUser || !userData) return;
    if (userData.groupId) return;
    if (fixingGroupRef.current) return;
    fixingGroupRef.current = true;
    (async () => {
      try {
        await updateDoc(doc(db, 'users', userData.id), { groupId: DEFAULT_GROUP_ID });
        await reloadUserData();
      } catch (e) {
        console.warn('ProtectedRoute: auto-assign groupId failed', e);
      } finally {
        fixingGroupRef.current = false;
      }
    })();
  }, [currentUser, userData, reloadUserData]);

  // 1) Loading state — premium cosmic UI with retry button after timeout.
  if (loading) {
    const timedOut = elapsed >= AUTH_TIMEOUT_SECONDS;
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        <div className="card-premium p-8 max-w-md w-full text-center">
          <div className="relative w-16 h-16 mx-auto mb-5 flex items-center justify-center">
            <div
              className="absolute inset-0 rounded-full opacity-40 blur-xl"
              style={{
                background:
                  'radial-gradient(circle, rgba(245,194,66,0.6) 0%, transparent 70%)',
              }}
            />
            <Loader2 className="relative w-12 h-12 text-amber-400 animate-spin animate-pulse-glow" />
          </div>
          <p className="text-base font-black text-gradient-gold">جاري التحقق من حسابك...</p>
          <p className="text-xs text-slate-400 mt-1">نتأكد من صلاحياتك قبل عرض لوحة التحكم</p>
          {timedOut && (
            <div className="mt-5 pt-5 border-t border-white/10 flex flex-col items-center gap-2 animate-fade-in">
              <p className="text-xs text-amber-300">يبدو أن الاتصال يستغرق وقتاً أطول من المعتاد.</p>
              <button
                type="button"
                onClick={() => window.location.reload()}
                className="btn-glow btn-gold inline-flex items-center gap-2"
              >
                <RefreshCw className="w-4 h-4" />
                إعادة المحاولة
              </button>
            </div>
          )}
        </div>
      </div>
    );
  }

  // 2) Authenticated but userData failed to load — premium error card.
  if (currentUser && !userData) {
    return (
      <div className="min-h-screen flex items-center justify-center p-6">
        <div className="card-premium p-8 max-w-md w-full text-center animate-scale-in">
          <div className="w-16 h-16 mx-auto rounded-full bg-rose-500/15 border border-rose-400/30 flex items-center justify-center mb-4">
            <AlertCircle className="w-8 h-8 text-rose-400" />
          </div>
          <p className="text-base font-black text-white">تعذّر تحميل بيانات حسابك</p>
          <p className="text-xs text-slate-400 mt-1 leading-relaxed">
            حدث خطأ أثناء استرجاع بيانات المستخدم. تأكد من اتصالك بالإنترنت ثم حاول مرة أخرى.
          </p>
          <button
            type="button"
            onClick={() => window.location.reload()}
            className="btn-glow btn-gold inline-flex items-center gap-2 mt-5"
          >
            <RefreshCw className="w-4 h-4" />
            إعادة المحاولة
          </button>
        </div>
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
