// ============================================================================
// Home — premium role-aware dispatcher.
//
// Renders the role-based dashboard once the active group has been loaded
// by GroupContext. Inner <GroupAwareHome> component ensures useGroup()
// runs inside the <GroupProvider> tree (App.tsx wraps the routes in
// <GroupProvider> so we're safe).
//
// UX states:
//   1. Auth loading        → cosmic spinner with "جاري تحميل لوحة التحكم..."
//   2. Group loading      → cosmic spinner with pulse-glow + same copy
//   3. Group fetch failed → .card-premium error with AlertCircle + retry
//   4. Role dispatch      → wrapped in animate-fade-in for a welcome reveal
// ============================================================================

import { useEffect, useState } from 'react';
import { useAuth } from '../contexts/AuthContext';
import { useGroup } from '../contexts/GroupContext';
import { DeaconDashboard } from './dashboard/DeaconDashboard';
import { ParentDashboard } from './dashboard/ParentDashboard';
import { AssistantDashboard } from './dashboard/AssistantDashboard';
import { AdminDashboard } from './admin/AdminDashboard';
// ChorusAdminDashboard is created by a parallel sub-agent task. The import
// path is correct; suppress the "module not found" lint error until the
// file lands.
// @ts-ignore — see UPGRADE_NOTES.md (multi-chorus migration)
import { ChorusAdminDashboard } from './dashboard/ChorusAdminDashboard';
import { RefreshCw, AlertCircle, Loader2 } from 'lucide-react';

/**
 * GroupAwareHome — renders the role-based dashboard once the active group
 * has been loaded by GroupContext. Shows a premium cosmic spinner while
 * loading, and a .card-premium error/retry UI if the group failed to load
 * (e.g. due to a permissions error swallowed by lib/groups.fetchActiveGroup).
 *
 * `useGroup()` is safe to call here because App.tsx wraps the routes in
 * `<GroupProvider>`. Legacy users (no `groupId` on their doc) won't crash:
 * `resolveEffectiveGroupId` falls back to DEFAULT_GROUP_ID ('main') for them.
 */
const GroupAwareHome = () => {
  const { userData } = useAuth();
  const { activeGroup, loadingGroup, refreshGroup } = useGroup();
  const [loadFailed, setLoadFailed] = useState(false);

  // If loading finished but no group was resolved, treat it as a failure
  // (e.g. Firestore permissions error swallowed in lib/groups.fetchActiveGroup).
  useEffect(() => {
    setLoadFailed(!loadingGroup && !activeGroup);
  }, [loadingGroup, activeGroup]);

  if (loadingGroup) {
    return (
      <div className="min-h-[70vh] flex flex-col items-center justify-center gap-5 px-4">
        {/* Cosmic gradient halo behind the spinner */}
        <div className="relative flex items-center justify-center">
          <div
            className="absolute w-32 h-32 rounded-full opacity-40 blur-2xl"
            style={{
              background:
                'radial-gradient(circle, rgba(245,194,66,0.5) 0%, transparent 70%)',
            }}
          />
          <div className="relative w-16 h-16 rounded-full border-4 border-purple-500/30 border-t-amber-400 animate-spin animate-pulse-glow" />
        </div>
        <div className="text-center">
          <p className="text-sm font-black text-gradient-gold">جاري تحميل لوحة التحكم...</p>
          <p className="text-[11px] text-slate-400 mt-1">نُجهّز بيانات المجموعة النشطة</p>
        </div>
      </div>
    );
  }

  if (loadFailed) {
    return (
      <div className="min-h-[70vh] flex items-center justify-center px-4">
        <div className="card-premium p-8 max-w-md w-full text-center animate-scale-in">
          <div className="w-16 h-16 mx-auto rounded-full bg-rose-500/15 border border-rose-400/30 flex items-center justify-center mb-4">
            <AlertCircle className="w-8 h-8 text-rose-400" />
          </div>
          <p className="text-base font-black text-white mb-1">تعذر تحميل بيانات المجموعة</p>
          <p className="text-xs text-slate-400 leading-relaxed mb-5">
            قد تكون المشكلة في الصلاحيات أو في الاتصال بقاعدة البيانات. حاول مرة أخرى.
          </p>
          <button
            onClick={() => refreshGroup()}
            className="btn-glow btn-gold inline-flex items-center gap-2"
          >
            <RefreshCw className="w-4 h-4" />
            إعادة المحاولة
          </button>
        </div>
      </div>
    );
  }

  // Role dispatch — wrap in animate-fade-in for a subtle welcome reveal.
  const renderDashboard = () => {
    if (userData?.role === 'admin') return <AdminDashboard />;
    if (userData?.role === 'chorus_admin') return <ChorusAdminDashboard />;
    if (userData?.role === 'assistant') return <AssistantDashboard />;
    if (userData?.role === 'deacon') return <DeaconDashboard />;
    if (userData?.role === 'parent') return <ParentDashboard />;

    return (
      <div className="min-h-[50vh] flex items-center justify-center px-4">
        <div className="card-premium p-8 max-w-md w-full text-center">
          <div className="w-14 h-14 mx-auto rounded-full bg-amber-500/15 border border-amber-400/30 flex items-center justify-center mb-3">
            <AlertCircle className="w-7 h-7 text-amber-400" />
          </div>
          <p className="text-sm font-black text-white">لم يتم تحديد دور الحساب</p>
          <p className="text-xs text-slate-400 mt-1">يرجى التواصل مع مسؤول النظام لمراجعة صلاحياتك</p>
        </div>
      </div>
    );
  };

  return <div className="animate-fade-in">{renderDashboard()}</div>;
};

export const Home = () => {
  const { userData, loading, currentUser } = useAuth();

  // Auth state loading — premium cosmic spinner.
  if (loading || (currentUser && !userData)) {
    return (
      <div className="min-h-[70vh] flex flex-col items-center justify-center gap-5 px-4">
        <div className="relative flex items-center justify-center">
          <div
            className="absolute w-32 h-32 rounded-full opacity-40 blur-2xl"
            style={{
              background:
                'radial-gradient(circle, rgba(139,92,246,0.5) 0%, transparent 70%)',
            }}
          />
          <Loader2 className="relative w-10 h-10 text-amber-400 animate-spin animate-pulse-glow" />
        </div>
        <p className="text-sm font-black text-gradient-gold">جاري تحميل لوحة التحكم...</p>
      </div>
    );
  }

  if (!userData) {
    return (
      <div className="min-h-[70vh] flex flex-col items-center justify-center gap-5 px-4">
        <div className="relative flex items-center justify-center">
          <div
            className="absolute w-32 h-32 rounded-full opacity-40 blur-2xl"
            style={{
              background:
                'radial-gradient(circle, rgba(244,63,94,0.4) 0%, transparent 70%)',
            }}
          />
          <Loader2 className="relative w-10 h-10 text-rose-400 animate-spin animate-pulse-glow" />
        </div>
        <p className="text-sm font-black text-gradient-gold">جاري التحقق من الحساب...</p>
      </div>
    );
  }

  // Legacy users (no `groupId` on their doc) are safe here — downstream
  // components call `resolveEffectiveGroupId` which falls back to
  // DEFAULT_GROUP_ID ('main') instead of crashing.
  return <GroupAwareHome />;
};
