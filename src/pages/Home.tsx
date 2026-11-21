import { useEffect, useState } from 'react';
import { useAuth } from '../contexts/AuthContext';
import { useGroup } from '../contexts/GroupContext';
import { DeaconDashboard } from './dashboard/DeaconDashboard';
import { ParentDashboard } from './dashboard/ParentDashboard';
import { AssistantDashboard } from './dashboard/AssistantDashboard';
import { AdminDashboard } from './admin/AdminDashboard';
import { RefreshCw, AlertCircle } from 'lucide-react';

/**
 * GroupAwareHome — renders the role-based dashboard once the active group
 * has been loaded by GroupContext. Shows a small "جاري تحميل المجموعة..."
 * spinner while the active group is being fetched, and an error/retry UI
 * if the group failed to load (e.g. due to a permissions error swallowed
 * by lib/groups.fetchActiveGroup).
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
      <div className="min-h-[60vh] flex flex-col items-center justify-center text-slate-500 gap-3">
        <div className="w-9 h-9 border-3 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
        <p className="text-xs font-bold text-slate-600">جاري تحميل المجموعة...</p>
      </div>
    );
  }

  if (loadFailed) {
    return (
      <div className="min-h-[60vh] flex flex-col items-center justify-center text-slate-500 gap-3 px-4 text-center">
        <AlertCircle className="w-10 h-10 text-rose-500" />
        <p className="text-sm font-bold text-slate-700">تعذر تحميل بيانات المجموعة</p>
        <p className="text-xs text-slate-500">قد تكون المشكلة في الصلاحيات أو في الاتصال. حاول مرة أخرى.</p>
        <button
          onClick={() => refreshGroup()}
          className="mt-2 px-4 py-2 bg-indigo-600 hover:bg-indigo-700 text-white rounded-xl text-xs font-bold flex items-center gap-2 transition-colors"
        >
          <RefreshCw className="w-4 h-4" />
          إعادة المحاولة
        </button>
      </div>
    );
  }

  if (userData?.role === 'admin') return <AdminDashboard />;
  if (userData?.role === 'deacon') return <DeaconDashboard />;
  if (userData?.role === 'parent') return <ParentDashboard />;
  if (userData?.role === 'assistant') return <AssistantDashboard />;

  return (
    <div className="min-h-[50vh] flex flex-col items-center justify-center text-slate-500 gap-2">
      <p className="text-sm font-bold text-slate-700">لم يتم تحديد دور الحساب</p>
      <p className="text-xs text-slate-400">يرجى التواصل مع مسؤول النظام</p>
    </div>
  );
};

export const Home = () => {
  const { userData, loading, currentUser } = useAuth();

  if (loading || (currentUser && !userData)) {
    return (
      <div className="min-h-[60vh] flex flex-col items-center justify-center text-slate-500 gap-3">
        <div className="w-9 h-9 border-3 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
        <p className="text-xs font-bold text-slate-600">جاري تحميل لوحة التحكم المخصصة...</p>
      </div>
    );
  }

  if (!userData) {
    return (
      <div className="min-h-[60vh] flex flex-col items-center justify-center text-slate-500 gap-3">
        <div className="w-9 h-9 border-3 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
        <p className="text-xs font-bold text-slate-600">جاري التحقق من الحساب...</p>
      </div>
    );
  }

  // Legacy users (no `groupId` on their doc) are safe here — downstream
  // components call `resolveEffectiveGroupId` which falls back to
  // DEFAULT_GROUP_ID ('main') instead of crashing.
  return <GroupAwareHome />;
};
