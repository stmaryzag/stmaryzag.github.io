import { useState, useEffect, useMemo } from 'react';
import { collection, query, where, onSnapshot, doc, updateDoc, writeBatch, deleteDoc, QueryConstraint } from 'firebase/firestore';
import { db } from '../lib/firebase';
import { useAuth } from '../contexts/AuthContext';
import { resolveEffectiveGroupId } from '../lib/groups';
import { Bell, Award, Sparkles, Trophy, Trash2, CheckCheck, Filter, AlertCircle, RefreshCw } from 'lucide-react';
import clsx from 'clsx';

type ColorTag = 'blue' | 'green' | 'red' | 'yellow';
type ScopeFilter = 'all' | 'unread';

/** Format a notification's age as a human-readable Arabic relative time. */
const getRelativeTime = (isoDate?: string): string => {
  if (!isoDate) return '';
  const then = new Date(isoDate).getTime();
  if (isNaN(then)) return '';
  const diffMs = Date.now() - then;
  if (diffMs < 0) return 'الآن';
  const sec = Math.floor(diffMs / 1000);
  if (sec < 60) return 'الآن';
  const min = Math.floor(sec / 60);
  if (min < 60) return `منذ ${min} دقيقة`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `منذ ${hr} ساعة`;
  const day = Math.floor(hr / 24);
  if (day < 7) return `منذ ${day} يوم`;
  const week = Math.floor(day / 7);
  if (week < 4) return `منذ ${week} أسبوع`;
  const month = Math.floor(day / 30);
  if (month < 12) return `منذ ${month} شهر`;
  const year = Math.floor(day / 365);
  return `منذ ${year} سنة`;
};

export const Notifications = () => {
  const { userData } = useAuth();
  const [notifications, setNotifications] = useState<any[]>([]);
  const [loadError, setLoadError] = useState<string | null>(null);

  // Filter state — all/unread + by color tag
  const [scopeFilter, setScopeFilter] = useState<ScopeFilter>('all');
  const [colorFilter, setColorFilter] = useState<ColorTag | ''>('');

  // Resolve the effective group for this user. For admins/assistants this
  // follows the active-group switcher; for deacons/parents it's their own
  // groupId. `resolveEffectiveGroupId` always returns a non-empty string
  // (falls back to 'main' for legacy users).
  const effectiveGroupId = useMemo(
    () => resolveEffectiveGroupId(userData || null),
    [userData]
  );

  useEffect(() => {
    if (!userData?.id) return;

    // Build a group-aware query: notifications belong to the user AND
    // belong to their effective group. This prevents leakage between
    // groups for admins/assistants who manage multiple choirs.
    //
    // NOTE: Firestore requires a composite index on (userId, groupId)
    // for this query. If the index is missing, onSnapshot's error
    // callback will receive a "FAILED_PRECONDITION" error containing
    // a link to create the index in the Firebase Console.
    const constraints: QueryConstraint[] = [
      where('userId', '==', userData.id),
      where('groupId', '==', effectiveGroupId)
    ];
    const q = query(collection(db, 'notifications_inbox'), ...constraints);

    setLoadError(null);
    const unsub = onSnapshot(q, (snapshot) => {
      const list = snapshot.docs.map(d => ({ id: d.id, ...d.data() }));
      list.sort((a: any, b: any) => new Date(b.createdAt || 0).getTime() - new Date(a.createdAt || 0).getTime());
      setNotifications(list);
    }, (error) => {
      console.error('Notifications subscription error:', error);
      const msg = error?.message || String(error);
      if (msg.includes('FAILED_PRECONDITION') || msg.includes('index')) {
        setLoadError('يتطلب هذا الاستعلام فهارس مركبة في Firestore. راجع console لإنشاء الفهرس.');
      } else {
        setLoadError('تعذر تحميل الإشعارات. تحقق من الصلاحيات أو الاتصال.');
      }
    });

    return () => unsub();
  }, [userData?.id, effectiveGroupId]);

  const markAsRead = async (id: string) => {
    try {
      await updateDoc(doc(db, 'notifications_inbox', id), { read: true });
    } catch (error) {
      console.error('markAsRead failed:', error);
    }
  };

  const markAllAsRead = async () => {
    try {
      const unread = notifications.filter(n => !n.read);
      if (unread.length === 0) return;
      const batch = writeBatch(db);
      unread.forEach(n => {
        const ref = doc(db, 'notifications_inbox', n.id);
        batch.update(ref, { read: true });
      });
      await batch.commit();
    } catch (error) {
      console.error('markAllAsRead failed:', error);
      alert('تعذر تعليم الكل كمقروء. حاول مرة أخرى.');
    }
  };

  const deleteRead = async () => {
    try {
      const readNotifs = notifications.filter(n => n.read);
      if (readNotifs.length === 0) {
        alert('لا توجد إشعارات مقروءة لحذفها.');
        return;
      }
      const confirmDelete = window.confirm(`سيتم حذف ${readNotifs.length} إشعار مقروء. هل أنت متأكد؟`);
      if (!confirmDelete) return;

      const batch = writeBatch(db);
      readNotifs.forEach(n => {
        const ref = doc(db, 'notifications_inbox', n.id);
        batch.delete(ref);
      });
      await batch.commit();
    } catch (error) {
      console.error('deleteRead failed:', error);
      alert('تعذر حذف الإشعارات المقروءة. حاول مرة أخرى.');
    }
  };

  const deleteSingle = async (id: string) => {
    try {
      await deleteDoc(doc(db, 'notifications_inbox', id));
    } catch (error) {
      console.error('deleteSingle failed:', error);
    }
  };

  // Apply client-side filters (scope + color tag)
  const filteredNotifications = notifications.filter(n => {
    if (scopeFilter === 'unread' && n.read) return false;
    if (colorFilter && n.colorTag !== colorFilter) return false;
    return true;
  });

  const unreadCount = notifications.filter(n => !n.read).length;
  const readCount = notifications.filter(n => n.read).length;

  return (
    <div className="space-y-6 max-w-4xl mx-auto">
      <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 flex items-center justify-between gap-4 flex-wrap">
        <div className="flex items-center gap-3">
          <div className="p-3 bg-indigo-50 text-indigo-600 rounded-2xl">
            <Bell className="w-6 h-6" />
          </div>
          <div>
            <h2 className="text-xl font-bold text-slate-800">صندوق الإشعارات والجوائز</h2>
            <p className="text-xs text-slate-500 mt-0.5">سجل التنبيهات، النقاط، والمراكز المتقدمة</p>
          </div>
        </div>
        <div className="flex items-center gap-2 flex-wrap">
          {unreadCount > 0 && (
            <button
              onClick={markAllAsRead}
              className="text-xs font-bold text-indigo-600 hover:text-indigo-800 bg-indigo-50 px-3.5 py-2 rounded-xl transition-colors flex items-center gap-1.5"
              title="تعليم كل الإشعارات كمقروءة"
            >
              <CheckCheck className="w-4 h-4" />
              تعليم الكل كمقروء
            </button>
          )}
          {readCount > 0 && (
            <button
              onClick={deleteRead}
              className="text-xs font-bold text-rose-600 hover:text-rose-800 bg-rose-50 px-3.5 py-2 rounded-xl transition-colors flex items-center gap-1.5"
              title="حذف كل الإشعارات المقروءة"
            >
              <Trash2 className="w-4 h-4" />
              حذف المقروء ({readCount})
            </button>
          )}
        </div>
      </div>

      {/* Filters: scope tabs + color tag filter */}
      <div className="bg-white p-3 rounded-2xl shadow-sm border border-slate-100 flex items-center justify-between gap-3 flex-wrap">
        <div className="flex items-center gap-2 bg-slate-100 p-1 rounded-2xl">
          <button
            type="button"
            onClick={() => setScopeFilter('all')}
            className={clsx(
              'px-3.5 py-1.5 rounded-xl text-xs font-bold transition-all',
              scopeFilter === 'all' ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'
            )}
          >
            الكل ({notifications.length})
          </button>
          <button
            type="button"
            onClick={() => setScopeFilter('unread')}
            className={clsx(
              'px-3.5 py-1.5 rounded-xl text-xs font-bold transition-all',
              scopeFilter === 'unread' ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'
            )}
          >
            غير المقروء ({unreadCount})
          </button>
        </div>

        <div className="flex items-center gap-2">
          <Filter className="w-4 h-4 text-slate-400" />
          <select
            value={colorFilter}
            onChange={(e) => setColorFilter(e.target.value as ColorTag | '')}
            className="px-3 py-1.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-700 focus:outline-none focus:border-blue-500"
          >
            <option value="">كل الألوان</option>
            <option value="blue">أزرق</option>
            <option value="green">أخضر</option>
            <option value="red">أحمر</option>
            <option value="yellow">أصفر</option>
          </select>
        </div>
      </div>

      {loadError && (
        <div className="p-4 rounded-2xl text-sm flex items-center gap-2 bg-amber-50 text-amber-800 border border-amber-200">
          <AlertCircle className="w-5 h-5 shrink-0" />
          <span className="text-xs">{loadError}</span>
        </div>
      )}

      <div className="space-y-3">
        {filteredNotifications.map(notif => {
          const isAward = notif.isAward;
          const ageLabel = getRelativeTime(notif.createdAt);

          return (
            <div
              key={notif.id}
              onClick={() => !notif.read && markAsRead(notif.id)}
              className={clsx(
                'p-5 rounded-3xl border transition-all flex gap-4 cursor-pointer hover:shadow-md',
                isAward
                  ? 'bg-gradient-to-r from-amber-50/90 via-yellow-50/50 to-orange-50/90 border-amber-300 shadow-sm'
                  : !notif.read
                    ? 'bg-white border-indigo-100 shadow-sm'
                    : 'bg-slate-50 border-slate-100 opacity-80'
              )}
            >
              {isAward ? (
                <div className="w-10 h-10 rounded-2xl bg-amber-500 text-white flex items-center justify-center shrink-0 shadow-xs">
                  <Trophy className="w-5 h-5" />
                </div>
              ) : (
                <div className={clsx(
                  'w-2 rounded-full shrink-0',
                  notif.colorTag === 'red' ? 'bg-red-500' :
                  notif.colorTag === 'green' ? 'bg-green-500' :
                  notif.colorTag === 'yellow' ? 'bg-yellow-500' : 'bg-blue-500'
                )}></div>
              )}

              <div className="flex-1 min-w-0">
                <div className="flex justify-between items-start mb-1 gap-2">
                  <div className="flex items-center gap-2 flex-wrap min-w-0">
                    <h4 className={clsx('font-bold text-sm truncate', isAward ? 'text-amber-950 font-black' : !notif.read ? 'text-slate-900' : 'text-slate-700')}>
                      {notif.title}
                    </h4>
                    {isAward && (
                      <span className="px-2 py-0.5 bg-amber-200/80 text-amber-900 text-[10px] font-black rounded-md shrink-0">
                        وسام التميز الشهري
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    {ageLabel && (
                      <span className="text-[10px] text-slate-400 font-medium whitespace-nowrap">
                        {ageLabel}
                      </span>
                    )}
                    {!notif.read && <div className="w-2.5 h-2.5 bg-indigo-500 rounded-full mt-1"></div>}
                    {notif.read && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          deleteSingle(notif.id);
                        }}
                        className="text-slate-300 hover:text-rose-500 transition-colors"
                        title="حذف هذا الإشعار"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    )}
                  </div>
                </div>
                <p className={clsx('text-xs leading-relaxed', isAward ? 'text-amber-900 font-medium' : !notif.read ? 'text-slate-600 font-medium' : 'text-slate-500')}>
                  {notif.body}
                </p>
                <p className="text-[10px] text-slate-400 mt-2.5 font-mono">
                  {notif.createdAt ? new Date(notif.createdAt).toLocaleString('ar-EG', { dateStyle: 'long', timeStyle: 'short' }) : ''}
                </p>
              </div>
            </div>
          );
        })}

        {filteredNotifications.length === 0 && !loadError && (
          <div className="text-center p-12 bg-white rounded-3xl text-slate-500 border border-slate-100 border-dashed">
            <Bell className="w-12 h-12 text-slate-400 mx-auto mb-4" />
            <p className="text-xs">
              {notifications.length === 0
                ? 'لا توجد إشعارات في الوقت الحالي.'
                : 'لا توجد إشعارات مطابقة للفلتر المختار.'}
            </p>
          </div>
        )}
      </div>
    </div>
  );
};
