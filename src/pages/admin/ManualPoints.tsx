import React, { useState, useEffect, useMemo } from 'react';
import {
  collection, query, where, getDocs, addDoc, onSnapshot, deleteDoc, doc
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import {
  Star, Plus, Loader2, History, Trash2, AlertTriangle, Zap, UserCheck
} from 'lucide-react';
import { UserData } from '../../types';

// ============================================================================
// ManualPoints — lets admins / assistants add or subtract points for deacons
// inside the currently active group. Supports both a detailed manual entry
// mode and a fast "نقاط سريعة" keypad mode. Recent entries are streamed live
// and each can be undone with one click (deleting the points_log doc is
// enough because deacon totals are computed as the sum of points_log).
// ============================================================================

interface PointsLogEntry {
  id: string;
  deaconId: string;
  reason: string;
  points: number;
  date: string;
  addedBy?: string;
  addedByName?: string;
  deaconName?: string;
  monthKey: string;
  groupId?: string;
}

const QUICK_VALUES: Array<{ label: string; value: number; tone: 'pos' | 'neg' }> = [
  { label: '+5', value: 5, tone: 'pos' },
  { label: '+10', value: 10, tone: 'pos' },
  { label: '+25', value: 25, tone: 'pos' },
  { label: '-5', value: -5, tone: 'neg' },
  { label: '-10', value: -10, tone: 'neg' },
  { label: '-25', value: -25, tone: 'neg' },
];

const formatRelativeArabic = (iso?: string): string => {
  if (!iso) return '';
  try {
    const then = new Date(iso).getTime();
    if (Number.isNaN(then)) return '';
    const diff = Math.max(0, Date.now() - then);
    const minutes = Math.floor(diff / 60000);
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);
    if (minutes < 1) return 'الآن';
    if (minutes < 60) return `منذ ${minutes} دقيقة`;
    if (hours < 24) return `منذ ${hours} ساعة`;
    if (days < 30) return `منذ ${days} يوم`;
    const months = Math.floor(days / 30);
    return `منذ ${months} شهر`;
  } catch {
    return '';
  }
};

export const ManualPoints = () => {
  const { userData } = useAuth();
  const { activeGroupId } = useGroup();

  const [deacons, setDeacons] = useState<UserData[]>([]);
  const [recentLogs, setRecentLogs] = useState<PointsLogEntry[]>([]);

  // Manual mode state
  const [selectedDeacon, setSelectedDeacon] = useState('');
  const [points, setPoints] = useState('');
  const [reason, setReason] = useState('');
  const [loading, setLoading] = useState(false);
  const [success, setSuccess] = useState('');
  const [error, setError] = useState('');

  // Quick keypad mode state
  const [quickMode, setQuickMode] = useState(false);
  const [quickSelectedId, setQuickSelectedId] = useState('');
  const [quickReason, setQuickReason] = useState('نقاط سريعة');
  const [quickProcessing, setQuickProcessing] = useState(false);

  // Undo processing
  const [undoingId, setUndoingId] = useState<string | null>(null);

  // ---- Load deacons for the active group ----
  useEffect(() => {
    const fetchDeacons = async () => {
      setError('');
      try {
        const q = query(
          collection(db, 'users'),
          where('role', '==', 'deacon'),
          where('groupId', '==', activeGroupId)
        );
        const snap = await getDocs(q);
        const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) } as UserData));
        list.sort((a, b) => (a.fullName || '').localeCompare(b.fullName || '', 'ar'));
        setDeacons(list);
      } catch (err) {
        console.error('ManualPoints: fetchDeacons error:', err);
        setError('تعذر تحميل قائمة الشمامسة.');
      }
    };
    fetchDeacons();
  }, [activeGroupId]);

  // ---- Live subscription to last 20 points_log entries for the active group ----
  useEffect(() => {
    const q = query(
      collection(db, 'points_log'),
      where('groupId', '==', activeGroupId)
    );
    const unsub = onSnapshot(
      q,
      (snap) => {
        const entries: PointsLogEntry[] = snap.docs.map(d => ({
          id: d.id,
          ...(d.data() as any),
        }));
        entries.sort((a, b) => new Date(b.date || 0).getTime() - new Date(a.date || 0).getTime());
        setRecentLogs(entries.slice(0, 20));
      },
      (err) => {
        console.error('ManualPoints: points_log subscription error:', err);
      }
    );
    return () => unsub();
  }, [activeGroupId]);

  const selectedDeaconData = useMemo(
    () => deacons.find(d => d.id === selectedDeacon) || null,
    [deacons, selectedDeacon]
  );

  const isAdminSelected =
    !!selectedDeaconData &&
    (selectedDeaconData.role === 'admin' || selectedDeaconData.role === 'assistant');

  const buildLogEntry = (deaconId: string, pointsValue: number, reasonText: string) => {
    const deacon = deacons.find(d => d.id === deaconId);
    const monthKey = new Date().toISOString().slice(0, 7);
    return {
      deaconId,
      deaconName: deacon?.fullName || '',
      reason: reasonText.trim() || 'نقاط سريعة',
      points: pointsValue,
      date: new Date().toISOString(),
      addedBy: userData?.id || '',
      addedByName: userData?.fullName || '',
      monthKey,
      groupId: activeGroupId,
    };
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setSuccess('');
    if (!selectedDeacon || !points || !reason.trim()) return;
    if (isAdminSelected) {
      setError('⚠️ لا يمكن إضافة نقاط لمدير أو مساعد. اختر شماساً عادياً.');
      return;
    }
    const pointsNum = parseInt(points, 10);
    if (Number.isNaN(pointsNum)) {
      setError('عدد النقاط غير صحيح.');
      return;
    }

    setLoading(true);
    try {
      await addDoc(collection(db, 'points_log'), buildLogEntry(selectedDeacon, pointsNum, reason));
      setSuccess('تمت إضافة النقاط بنجاح!');
      setSelectedDeacon('');
      setPoints('');
      setReason('');
      setTimeout(() => setSuccess(''), 3000);
    } catch (err) {
      console.error('ManualPoints: handleSubmit error:', err);
      setError('حدث خطأ أثناء إضافة النقاط.');
    } finally {
      setLoading(false);
    }
  };

  const handleQuickAdd = async (delta: number) => {
    setError('');
    setSuccess('');
    if (!quickSelectedId) {
      setError('اختر الشماس أولاً من القائمة.');
      return;
    }
    const deacon = deacons.find(d => d.id === quickSelectedId);
    if (!deacon) {
      setError('الشماس غير موجود.');
      return;
    }
    if (deacon.role === 'admin' || deacon.role === 'assistant') {
      setError('⚠️ لا يمكن إضافة نقاط لمدير أو مساعد.');
      return;
    }
    setQuickProcessing(true);
    try {
      await addDoc(
        collection(db, 'points_log'),
        buildLogEntry(quickSelectedId, delta, quickReason || 'نقاط سريعة')
      );
      setSuccess(`تم ${delta > 0 ? 'إضافة' : 'خصم'} ${Math.abs(delta)} نقطة لـ ${deacon.fullName}!`);
      setTimeout(() => setSuccess(''), 2500);
    } catch (err) {
      console.error('ManualPoints: handleQuickAdd error:', err);
      setError('حدث خطأ أثناء تسجيل النقاط السريعة.');
    } finally {
      setQuickProcessing(false);
    }
  };

  const handleUndo = async (logId: string) => {
    if (!window.confirm('سيتم حذف هذا السجل وتراجع أثره على إجمالي نقاط الشماس. متابعة؟')) return;
    setUndoingId(logId);
    setError('');
    try {
      await deleteDoc(doc(db, 'points_log', logId));
      setSuccess('تم التراجع بنجاح. ستُعاد حساب النقاط تلقائياً.');
      setTimeout(() => setSuccess(''), 2500);
    } catch (err) {
      console.error('ManualPoints: handleUndo error:', err);
      setError('تعذر التراجع. حاول مرة أخرى.');
    } finally {
      setUndoingId(null);
    }
  };

  const resolveDeaconName = (entry: PointsLogEntry) => {
    if (entry.deaconName) return entry.deaconName;
    const d = deacons.find(x => x.id === entry.deaconId);
    return d?.fullName || 'غير معروف';
  };

  const resolveAddedByName = (entry: PointsLogEntry) => {
    if (entry.addedByName) return entry.addedByName;
    const d = deacons.find(x => x.id === entry.addedBy);
    if (d) return d.fullName;
    return entry.addedBy === 'system' ? 'النظام' : 'مدير';
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100 flex items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="p-3 bg-yellow-100 text-yellow-600 rounded-xl">
            <Star className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-xl font-bold text-slate-800">إضافة نقاط يدوياً</h2>
            <p className="text-sm text-slate-500">تصحيح أو إضافة نقاط استثنائية لأي شماس في المجموعة النشطة</p>
          </div>
        </div>
        <button
          type="button"
          onClick={() => setQuickMode(v => !v)}
          className={`px-4 py-2.5 rounded-xl font-bold text-xs flex items-center gap-2 transition-all ${
            quickMode
              ? 'bg-yellow-500 text-white hover:bg-yellow-600'
              : 'bg-yellow-50 text-yellow-700 border border-yellow-200 hover:bg-yellow-100'
          }`}
        >
          <Zap className="w-4 h-4" />
          {quickMode ? 'إيقاف النقاط السريعة' : 'نقاط سريعة'}
        </button>
      </div>

      {/* Shared status messages */}
      {success && (
        <div className="p-4 bg-green-50 text-green-700 rounded-xl border border-green-100 font-bold text-center">
          {success}
        </div>
      )}
      {error && (
        <div className="p-4 bg-red-50 text-red-700 rounded-xl border border-red-100 font-bold text-center flex items-center justify-center gap-2">
          <AlertTriangle className="w-5 h-5 shrink-0" />
          {error}
        </div>
      )}

      {quickMode ? (
        <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100 space-y-5">
          <div className="flex items-center gap-2">
            <Zap className="w-5 h-5 text-yellow-500" />
            <h3 className="font-bold text-slate-800">نقاط سريعة</h3>
          </div>
          <p className="text-xs text-slate-500 -mt-3">
            اختر الشماس ثم اضغط على زر القيمة لإضافة أو خصم النقاط فوراً.
          </p>

          <div>
            <label className="block text-sm font-medium text-slate-700 mb-1">السبب (اختياري)</label>
            <input
              type="text"
              value={quickReason}
              onChange={(e) => setQuickReason(e.target.value)}
              placeholder="نقاط سريعة"
              className="w-full px-4 py-3 border border-slate-200 rounded-xl focus:outline-none focus:border-yellow-500"
            />
          </div>

          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">اختر الشماس</label>
            <div className="max-h-56 overflow-y-auto rounded-xl border border-slate-100 p-1">
              {deacons.length === 0 ? (
                <div className="text-center text-xs text-slate-400 p-6">لا يوجد شمامسة في هذه المجموعة.</div>
              ) : (
                <div className="grid grid-cols-2 sm:grid-cols-3 gap-1.5">
                  {deacons.map(d => {
                    const isActive = quickSelectedId === d.id;
                    return (
                      <button
                        key={d.id}
                        type="button"
                        onClick={() => setQuickSelectedId(d.id)}
                        className={`px-3 py-2 rounded-lg text-xs font-bold transition-all flex items-center gap-1.5 border ${
                          isActive
                            ? 'bg-yellow-500 text-white border-yellow-600 shadow-sm'
                            : 'bg-slate-50 text-slate-700 hover:bg-slate-100 border-slate-200'
                        }`}
                      >
                        {isActive && <UserCheck className="w-3.5 h-3.5" />}
                        <span className="truncate">{d.fullName}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          </div>

          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">لوحة القيم</label>
            <div className="grid grid-cols-3 gap-2">
              {QUICK_VALUES.map(v => (
                <button
                  key={v.label}
                  type="button"
                  disabled={!quickSelectedId || quickProcessing}
                  onClick={() => handleQuickAdd(v.value)}
                  className={`py-4 rounded-xl font-black text-lg transition-all disabled:opacity-40 disabled:cursor-not-allowed ${
                    v.tone === 'pos'
                      ? 'bg-emerald-500 hover:bg-emerald-600 text-white shadow-sm'
                      : 'bg-rose-500 hover:bg-rose-600 text-white shadow-sm'
                  }`}
                >
                  {v.label}
                </button>
              ))}
            </div>
            {quickProcessing && (
              <div className="flex items-center justify-center gap-2 mt-3 text-xs text-slate-500">
                <Loader2 className="w-4 h-4 animate-spin" />
                جاري الحفظ...
              </div>
            )}
          </div>
        </div>
      ) : (
        <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100 max-w-2xl">
          <form onSubmit={handleSubmit} className="space-y-5">
            <div>
              <label className="block text-sm font-medium text-slate-700 mb-1">اختر الشماس</label>
              <select
                required
                value={selectedDeacon}
                onChange={(e) => setSelectedDeacon(e.target.value)}
                className="w-full px-4 py-3 border border-slate-200 rounded-xl focus:outline-none focus:border-yellow-500 bg-white"
              >
                <option value="">-- اختر --</option>
                {deacons.map(d => (
                  <option key={d.id} value={d.id}>{d.fullName}</option>
                ))}
              </select>
              {isAdminSelected && (
                <p className="mt-2 text-xs text-red-600 font-bold flex items-center gap-1.5">
                  <AlertTriangle className="w-4 h-4" />
                  تحذير: لا يمكن إضافة نقاط لمدير أو مساعد.
                </p>
              )}
            </div>

            <div>
              <label className="block text-sm font-medium text-slate-700 mb-1">السبب / البيان</label>
              <input
                type="text"
                required
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                placeholder="مثال: تصحيح درجات، مكافأة مسابقة..."
                className="w-full px-4 py-3 border border-slate-200 rounded-xl focus:outline-none focus:border-yellow-500"
              />
            </div>

            <div>
              <label className="block text-sm font-medium text-slate-700 mb-1">عدد النقاط</label>
              <input
                type="number"
                required
                value={points}
                onChange={(e) => setPoints(e.target.value)}
                placeholder="يمكن إضافة قيمة سالبة للخصم"
                dir="ltr"
                className="w-full px-4 py-3 border border-slate-200 rounded-xl focus:outline-none focus:border-yellow-500 text-left"
              />
            </div>

            <button
              type="submit"
              disabled={loading || !selectedDeacon || !points || !reason.trim() || isAdminSelected}
              className="w-full bg-yellow-500 hover:bg-yellow-600 text-white px-6 py-4 rounded-xl font-bold flex items-center justify-center gap-2 disabled:opacity-50 transition-colors mt-4"
            >
              {loading ? <Loader2 className="w-5 h-5 animate-spin" /> : <Plus className="w-5 h-5" />}
              إضافة السجل
            </button>
          </form>
        </div>
      )}

      {/* Recent points (last 20) for the active group */}
      <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100">
        <div className="flex items-center gap-2 mb-4 pb-3 border-b border-slate-100">
          <History className="w-5 h-5 text-slate-500" />
          <h3 className="font-bold text-slate-800">آخر النقاط المُضافة</h3>
          <span className="text-xs text-slate-400 mr-auto">(آخر 20 سجل)</span>
        </div>

        {recentLogs.length === 0 ? (
          <div className="text-center text-xs text-slate-400 p-6">
            لا توجد نقاط مُسجّلة لهذه المجموعة بعد.
          </div>
        ) : (
          <div className="space-y-2">
            {recentLogs.map(entry => {
              const isPos = (entry.points || 0) >= 0;
              const isUndoing = undoingId === entry.id;
              return (
                <div
                  key={entry.id}
                  className="flex items-center justify-between gap-3 p-3 rounded-xl border border-slate-100 bg-slate-50/50 hover:bg-slate-50 transition-colors"
                >
                  <div className="flex items-center gap-3 min-w-0 flex-1">
                    <div
                      className={`shrink-0 px-2.5 py-1.5 rounded-lg text-xs font-black ${
                        isPos
                          ? 'bg-emerald-100 text-emerald-700'
                          : 'bg-rose-100 text-rose-700'
                      }`}
                    >
                      {isPos ? '+' : ''}{entry.points}
                    </div>
                    <div className="min-w-0">
                      <div className="text-sm font-bold text-slate-800 truncate">
                        {resolveDeaconName(entry)}
                      </div>
                      <div className="text-xs text-slate-500 truncate">
                        {entry.reason}
                      </div>
                      <div className="text-[10px] text-slate-400 mt-0.5 flex items-center gap-1.5 flex-wrap">
                        <span>👤 {resolveAddedByName(entry)}</span>
                        <span>•</span>
                        <span>{formatRelativeArabic(entry.date)}</span>
                        {entry.date && (
                          <>
                            <span>•</span>
                            <span dir="ltr">{new Date(entry.date).toLocaleString('ar-EG', { dateStyle: 'short', timeStyle: 'short' })}</span>
                          </>
                        )}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={isUndoing}
                    onClick={() => handleUndo(entry.id)}
                    title="تراجع"
                    className="shrink-0 p-2 rounded-lg text-rose-600 hover:bg-rose-100 disabled:opacity-50 transition-colors"
                  >
                    {isUndoing ? <Loader2 className="w-4 h-4 animate-spin" /> : <Trash2 className="w-4 h-4" />}
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
