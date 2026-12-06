import React, { useState, useEffect, useMemo } from 'react';
import {
  collection, query, where, onSnapshot, getDocs, getDoc, setDoc, doc
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import { Trophy, Medal, Crown, Loader2, Sparkles, Bell, Layers, Users } from 'lucide-react';
import clsx from 'clsx';
import { sendOneSignalPush } from '../../utils/onesignal';
import { UserData, Group } from '../../types';

// ----------------------------------------------------------------------------
// Stable per-team color palette. We hash the teamId to pick a color so the
// same team always gets the same color across renders without requiring the
// team document to declare a color. Used to draw the colored photo border on
// Hall of Fame winner cards.
// ----------------------------------------------------------------------------
const TEAM_COLORS = [
  '#0ea5e9', '#f59e0b', '#10b981', '#a855f7',
  '#ef4444', '#6366f1', '#ec4899', '#14b8a6',
  '#f97316', '#84cc16', '#06b6d4', '#8b5cf6'
];

const teamColorFor = (teamId?: string): string => {
  if (!teamId) return '#94a3b8'; // slate-400 fallback for deacons without a team
  let hash = 0;
  for (let i = 0; i < teamId.length; i++) {
    hash = (hash * 31 + teamId.charCodeAt(i)) | 0;
  }
  return TEAM_COLORS[Math.abs(hash) % TEAM_COLORS.length];
};

// ---------------------------------------------------------------------------
// WinnerCard — renders a single top-3 winner. Shows photo (or initials
// fallback) ringed in their team color, plus name + total points + medal.
// ---------------------------------------------------------------------------
const WinnerCard: React.FC<{
  winner: {
    deaconId?: string;
    deaconName?: string;
    photoUrl?: string;
    teamId?: string;
    totalPoints?: number;
    rank?: number;
  };
  index: number;
}> = ({ winner, index }) => {
  const teamColor = teamColorFor(winner.teamId);
  const rank = winner.rank ?? (index + 1);

  return (
    <div className={clsx(
      'flex flex-col items-center p-4 rounded-2xl border transition-all',
      rank === 1 ? 'border-yellow-300 bg-yellow-50 scale-105 shadow-md' :
      rank === 2 ? 'border-slate-200 bg-slate-50' :
                   'border-orange-200 bg-orange-50'
    )}>
      {/* Photo / initials with team-colored ring */}
      <div className="relative mb-2">
        {winner.photoUrl ? (
          <img
            src={winner.photoUrl}
            alt={winner.deaconName || 'شماس'}
            className="w-16 h-16 rounded-full object-cover border-4 shadow-sm"
            style={{ borderColor: teamColor }}
          />
        ) : (
          <div
            className="w-16 h-16 rounded-full flex items-center justify-center font-black text-lg border-4 shadow-sm"
            style={{ borderColor: teamColor, backgroundColor: `${teamColor}20`, color: teamColor }}
          >
            {winner.deaconName?.charAt(0) || 'ش'}
          </div>
        )}
        {/* Medal badge over the photo */}
        <div className={clsx(
          'absolute -bottom-1 -right-1 w-7 h-7 rounded-full flex items-center justify-center shadow-md border-2 border-white',
          rank === 1 ? 'bg-yellow-400' : rank === 2 ? 'bg-slate-300' : 'bg-orange-400'
        )}>
          <span className="text-[10px] font-black text-white">{rank}</span>
        </div>
      </div>

      <h3 className="font-bold text-slate-800 text-sm mb-1 text-center truncate max-w-full">
        {winner.deaconName || 'شماس'}
      </h3>
      <div className="bg-white px-3 py-1 rounded-full text-xs font-bold shadow-sm text-emerald-700">
        {winner.totalPoints || 0} نقطة
      </div>
      <Medal className={clsx(
        'w-4 h-4 mt-1.5',
        rank === 1 ? 'text-yellow-500' :
        rank === 2 ? 'text-slate-400' :
                     'text-orange-500'
      )} />
    </div>
  );
};

// ---------------------------------------------------------------------------
// MonthBlock — renders one month's winners (top3). Used both for the
// "current month" panel and for each entry in the archive list.
// ---------------------------------------------------------------------------
const MonthBlock: React.FC<{
  monthData: any;
  groupName?: string;
  showGroupNameBadge?: boolean;
}> = ({ monthData, groupName, showGroupNameBadge }) => (
  <div className="bg-white rounded-2xl shadow-sm border border-amber-100 overflow-hidden">
    <div className="bg-amber-50 px-6 py-3 border-b border-amber-100 font-bold text-amber-800 flex items-center justify-between">
      <span>شهر {monthData.monthKey}</span>
      {showGroupNameBadge && groupName && (
        <span className="inline-flex items-center gap-1 text-[10px] px-2 py-0.5 bg-white rounded-full border border-amber-200 text-amber-700">
          <Layers className="w-3 h-3" />
          {groupName}
        </span>
      )}
    </div>
    <div className="p-6">
      {Array.isArray(monthData.top3) && monthData.top3.length > 0 ? (
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {monthData.top3.map((winner: any, index: number) => (
            <WinnerCard key={winner.deaconId || index} winner={winner} index={index} />
          ))}
        </div>
      ) : (
        <div className="text-center py-6 text-xs text-slate-400">
          لم يتم إعلان الفائزين لهذا الشهر بعد.
        </div>
      )}
    </div>
  </div>
);

// ---------------------------------------------------------------------------
// HallOfFame — admin page to compute + declare monthly top-3 winners per
// group, view the archive, and toggle an inter-group (all-groups) read-only
// hall of fame.
// ---------------------------------------------------------------------------
export const HallOfFame = () => {
  const { activeGroupId, activeGroup } = useGroup();

  // `allGroupsWinners` mode shows winners from EVERY group side-by-side.
  // It is strictly read-only (admins declare per-group winners only).
  const [allGroupsMode, setAllGroupsMode] = useState(false);

  // Selected month for declaring new winners — defaults to the current month.
  const currentMonthKey = new Date().toISOString().slice(0, 7);
  const [selectedMonth, setSelectedMonth] = useState(currentMonthKey);

  // Active group's winners (and a quick lookup of the previous month's
  // winners for the side-by-side context block at the top).
  const [winners, setWinners] = useState<any[]>([]);
  const [computing, setComputing] = useState(false);
  const [sendingCongrats, setSendingCongrats] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{ kind: 'success' | 'error' | 'info'; text: string } | null>(null);

  // Inter-group mode: list of all groups (for header badges) + all monthly
  // winners across groups.
  const [allGroups, setAllGroups] = useState<Group[]>([]);
  const [allGroupsWinnersList, setAllGroupsWinnersList] = useState<any[]>([]);

  // -------------------------------------------------------------------------
  // Subscribe to monthly_winners for the active group (or all groups when in
  // inter-group mode).
  // -------------------------------------------------------------------------
  useEffect(() => {
    // In inter-group mode we read ALL monthly_winners (no groupId filter) so
    // admins can browse every group's winners. Otherwise we filter strictly
    // by the active group.
    // NOTE: combining where('groupId') with orderBy('monthKey') would require
    // a composite index that does NOT exist in this project (silent runtime
    // failure) — so we filter ONLY by groupId (equality, single-field index)
    // and sort by monthKey desc client-side after the docs arrive.
    const baseRef = collection(db, 'monthly_winners');
    const q = allGroupsMode
      ? query(baseRef)
      : query(baseRef, where('groupId', '==', activeGroupId));

    const unsub = onSnapshot(
      q,
      (snapshot) => {
        const list = snapshot.docs
          .map(d => ({ id: d.id, ...d.data() }))
          .sort((a: any, b: any) => String(b.monthKey || '').localeCompare(String(a.monthKey || '')));
        if (allGroupsMode) {
          setAllGroupsWinnersList(list);
        } else {
          setWinners(list);
        }
      },
      (err) => {
        // Surface subscription failures through the page's status banner — a
        // rules/index failure must not render as a silent "no winners" state.
        console.error('HallOfFame: monthly_winners subscription error:', err);
        setStatusMsg({
          kind: 'error',
          text: 'تعذر تحميل الفائزين الشهريين من قاعدة البيانات: ' + (err?.message || 'خطأ غير معروف')
        });
      }
    );
    return () => unsub();
  }, [activeGroupId, allGroupsMode]);

  // -------------------------------------------------------------------------
  // When in inter-group mode, also subscribe to the groups collection so we
  // can show each winner's group name in the header badge.
  // -------------------------------------------------------------------------
  useEffect(() => {
    if (!allGroupsMode) {
      setAllGroups([]);
      setAllGroupsWinnersList([]);
      return;
    }
    const unsub = onSnapshot(
      collection(db, 'groups'),
      (snap) => {
        const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Omit<Group, 'id'>) }));
        setAllGroups(list);
      },
      (err) => console.error('HallOfFame: groups subscription error:', err)
    );
    return () => unsub();
  }, [allGroupsMode]);

  // -------------------------------------------------------------------------
  // Compute top-3 winners for the selected month using points_log records
  // scoped to the active group. Saves a single monthly_winners document with
  // a deterministic id (`{groupId}_{monthKey}`) so re-declaring overwrites
  // cleanly instead of producing duplicates.
  // -------------------------------------------------------------------------
  const handleComputeWinners = async () => {
    if (!selectedMonth) {
      setStatusMsg({ kind: 'error', text: 'يرجى اختيار الشهر أولاً' });
      return;
    }
    if (!window.confirm(`سيتم حساب أفضل 3 شمامسة لشهر ${selectedMonth} في المجموعة النشطة (${activeGroup?.name || activeGroupId}). متابعة؟`)) return;

    setComputing(true);
    setStatusMsg(null);
    try {
      // 1. Fetch points_log for the active group + selected month (group-scoped
      //    so a deacon in group A's points can't leak into group B's ranking).
      //    Two equality filters are supported by Firestore single-field
      //    indexes — no composite index needed.
      const q = query(
        collection(db, 'points_log'),
        where('groupId', '==', activeGroupId),
        where('monthKey', '==', selectedMonth)
      );
      const snap = await getDocs(q);

      // 2. Aggregate by deaconId (sum points)
      const pointsByDeacon: Record<string, number> = {};
      snap.docs.forEach(d => {
        const data = d.data();
        if (!data.deaconId) return;
        const pts = Number(data.points) || 0;
        pointsByDeacon[data.deaconId] = (pointsByDeacon[data.deaconId] || 0) + pts;
      });

      const sortedIds = Object.entries(pointsByDeacon)
        .sort((a, b) => b[1] - a[1])
        .slice(0, 3);

      if (sortedIds.length === 0) {
        setStatusMsg({ kind: 'error', text: `لا توجد نقاط مسجلة لشهر ${selectedMonth} في هذه المجموعة.` });
        return;
      }

      // 3. Fetch the top-3 deacon user docs (for full name, photo, team).
      //    Only consider deacons that are actually in the active group — this
      //    is the multi-group safety check so a deacon from another group
      //    (whose points somehow leaked) is rejected.
      const deaconLookups = await Promise.all(
        sortedIds.map(async ([deaconId, totalPoints]) => {
          try {
            const userSnap = await getDoc(doc(db, 'users', deaconId));
            const u = userSnap.exists() ? (userSnap.data() as UserData) : null;
            // Drop the deacon if their groupId doesn't match the active group.
            if (u && u.groupId !== activeGroupId) {
              return null;
            }
            return {
              deaconId,
              deaconName: u?.fullName || 'شماس',
              photoUrl: u?.photoUrl || '',
              teamId: u?.teamId || '',
              totalPoints
            };
          } catch (err) {
            console.error('HallOfFame: deacon lookup failed for', deaconId, err);
            return {
              deaconId,
              deaconName: 'شماس',
              photoUrl: '',
              teamId: '',
              totalPoints
            };
          }
        })
      );

      // Re-assign ranks cleanly (in case some lookups failed/were dropped)
      const top3 = deaconLookups
        .filter((w): w is NonNullable<typeof w> => w !== null)
        .sort((a, b) => b.totalPoints - a.totalPoints)
        .slice(0, 3)
        .map((w, i) => ({ ...w, rank: i + 1 }));

      // 4. Save with a deterministic id so re-declaring the same month
      //    overwrites instead of creating duplicates.
      const winnerDocId = `${activeGroupId}_${selectedMonth}`;
      await setDoc(doc(db, 'monthly_winners', winnerDocId), {
        monthKey: selectedMonth,
        groupId: activeGroupId,
        top3,
        declaredAt: new Date().toISOString(),
        declaredBy: activeGroup?.name || activeGroupId
      });

      setStatusMsg({
        kind: 'success',
        text: `تم إعلان الفائزين لشهر ${selectedMonth}: ${top3.map(w => `${w.deaconName} (${w.totalPoints}ن)`).join('، ')}`
      });
    } catch (err: any) {
      console.error('HallOfFame: compute winners failed', err);
      setStatusMsg({ kind: 'error', text: 'حدث خطأ أثناء حساب الفائزين: ' + (err?.message || 'خطأ غير معروف') });
    } finally {
      setComputing(false);
    }
  };

  // -------------------------------------------------------------------------
  // "تهنئة جماعية" — sends a OneSignal push notification to all subscribed
  // devices announcing the freshly-declared winners for the selected month.
  // Uses the existing sendOneSignalPush helper from utils/onesignal.ts.
  // -------------------------------------------------------------------------
  const handleMassCongratulate = async () => {
    // The most-recent winners doc (sorted desc by monthKey) for the active group.
    const latestMonth = winners[0];
    if (!latestMonth?.top3?.length) {
      setStatusMsg({ kind: 'error', text: 'لا يوجد فائزين معلنون لتهمئتهم بعد. احسب الفائزين أولاً.' });
      return;
    }

    if (!window.confirm(`سيتم إرسال إشعار تهنئة لكل الأجهزة المشتركة بمناسبة إعلان فائزي شهر ${latestMonth.monthKey}. متابعة؟`)) return;

    setSendingCongrats(true);
    setStatusMsg(null);
    try {
      const names = latestMonth.top3.map((w: any, i: number) =>
        `${['🥇', '🥈', '🥉'][i] || '🏅'} ${w.deaconName || 'شماس'}`
      ).join('، ');

      const result = await sendOneSignalPush({
        title: '🏆 إعلان الفائزين',
        body: `مبروك للفائزين في ${latestMonth.monthKey}: ${names} 🎉`,
        includedSegments: ['Subscribed Users'],
        url: '/#/admin/hall-of-fame',
        data: { type: 'hall_of_fame', monthKey: latestMonth.monthKey, groupId: activeGroupId }
      });

      const recipients = result?.result?.recipients ?? result?.recipients;
      if (recipients === 0 || (Array.isArray(result?.result?.errors) && result.result.errors.includes('All included players are not subscribed'))) {
        setStatusMsg({ kind: 'info', text: 'تم حفظ البيانات، لكن لا يوجد أجهزة مشتركة حالياً في OneSignal. تأكد من تفعيل الإشعارات على الأجهزة.' });
      } else {
        setStatusMsg({
          kind: 'success',
          text: `تم إرسال التهنئة بنجاح${recipients ? ` لـ ${recipients} جهاز` : ''}! 🚀`
        });
      }
    } catch (err: any) {
      console.error('HallOfFame: mass congratulate failed', err);
      setStatusMsg({ kind: 'error', text: 'فشل إرسال التهنئة: ' + (err?.message || 'خطأ غير معروف') });
    } finally {
      setSendingCongrats(false);
    }
  };

  // -------------------------------------------------------------------------
  // Derive the previous month key for the side-by-side context block.
  // -------------------------------------------------------------------------
  const previousMonthKey = useMemo(() => {
    const [y, m] = selectedMonth.split('-').map(Number);
    if (!y || !m) return '';
    const d = new Date(y, m - 1, 1);
    d.setMonth(d.getMonth() - 1);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;
  }, [selectedMonth]);

  // For the active-group archive, `winners` is sorted desc by monthKey — the
  // first entry is the latest declared month. We use the selectedMonth for
  // declaring new winners but the archive shows everything.
  const currentMonthData = winners.find(w => w.monthKey === selectedMonth);
  const previousMonthData = winners.find(w => w.monthKey === previousMonthKey);

  // Inter-group view: group winners by monthKey, then within each month by group.
  const allGroupsByMonth = useMemo(() => {
    if (!allGroupsMode) return [];
    const byMonth: Record<string, any[]> = {};
    allGroupsWinnersList.forEach(w => {
      if (!byMonth[w.monthKey]) byMonth[w.monthKey] = [];
      byMonth[w.monthKey].push(w);
    });
    return Object.entries(byMonth)
      .sort((a, b) => b[0].localeCompare(a[0]))
      .map(([monthKey, list]) => ({ monthKey, list }));
  }, [allGroupsMode, allGroupsWinnersList]);

  const groupNameFor = (gid: string) =>
    allGroups.find(g => g.id === gid)?.name || gid;

  return (
    <div className="space-y-6">
      {/* Header Banner */}
      <div className="bg-gradient-to-r from-yellow-500 to-amber-500 p-6 rounded-2xl shadow-sm text-white flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div className="flex items-center gap-4">
          <div className="p-3 bg-white/20 rounded-xl">
            <Trophy className="w-8 h-8" />
          </div>
          <div>
            <h2 className="text-2xl font-bold">قاعة الشرف</h2>
            <p className="text-yellow-50 text-sm">
              أرشيف الشمامسة الفائزين بالمراكز الأولى شهرياً
            </p>
          </div>
        </div>

        {/* "كل المجموعات" inter-group toggle */}
        <label className="flex items-center gap-2 bg-white/15 hover:bg-white/25 transition-colors px-3 py-2 rounded-xl border border-white/20 cursor-pointer select-none">
          <Layers className="w-4 h-4" />
          <span className="text-xs font-bold">كل المجموعات</span>
          <input
            type="checkbox"
            checked={allGroupsMode}
            onChange={(e) => setAllGroupsMode(e.target.checked)}
            className="sr-only peer"
          />
          <div className="w-9 h-5 bg-white/30 rounded-full peer peer-checked:bg-emerald-400 peer-checked:after:-translate-x-full after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all relative" />
        </label>
      </div>

      {/* Control bar — hidden in inter-group (read-only) mode */}
      {!allGroupsMode && (
        <div className="bg-white p-5 rounded-2xl shadow-sm border border-amber-100 flex flex-col lg:flex-row lg:items-end gap-4">
          <div className="flex-1">
            <label className="block text-xs font-bold text-slate-700 mb-1.5">
              الشهر المراد إعلان الفائزين فيه
            </label>
            <input
              type="month"
              value={selectedMonth}
              onChange={(e) => setSelectedMonth(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-800 focus:outline-none focus:border-amber-500 font-mono"
            />
          </div>

          <button
            type="button"
            onClick={handleComputeWinners}
            disabled={computing}
            className="px-4 py-2.5 bg-amber-500 hover:bg-amber-600 text-white rounded-2xl text-xs font-bold flex items-center justify-center gap-2 transition-all shadow-sm disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {computing ? <Loader2 className="w-4 h-4 animate-spin" /> : <Sparkles className="w-4 h-4" />}
            احسب وأعلن الفائزين (المجموعة النشطة)
          </button>

          <button
            type="button"
            onClick={handleMassCongratulate}
            disabled={sendingCongrats || winners.length === 0}
            className="px-4 py-2.5 bg-emerald-600 hover:bg-emerald-700 text-white rounded-2xl text-xs font-bold flex items-center justify-center gap-2 transition-all shadow-sm disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {sendingCongrats ? <Loader2 className="w-4 h-4 animate-spin" /> : <Bell className="w-4 h-4" />}
            تهنئة جماعية
          </button>
        </div>
      )}

      {/* Status message */}
      {statusMsg && (
        <div className={clsx(
          'p-4 rounded-2xl border text-xs font-bold text-center',
          statusMsg.kind === 'success' && 'bg-emerald-50 text-emerald-800 border-emerald-200',
          statusMsg.kind === 'error' && 'bg-rose-50 text-rose-800 border-rose-200',
          statusMsg.kind === 'info' && 'bg-blue-50 text-blue-800 border-blue-200'
        )}>
          {statusMsg.text}
        </div>
      )}

      {/* Inter-group read-only view */}
      {allGroupsMode ? (
        <div className="space-y-6">
          <div className="bg-blue-50 border border-blue-200 rounded-2xl p-4 flex items-center gap-2 text-xs text-blue-800 font-bold">
            <Users className="w-4 h-4" />
            عرض القاعة المجمعة لكل المجموعات — للقراءة فقط. يمكن للمدير إعلان الفائزين من داخل كل مجموعة على حدة عبر زر «احسب وأعلن الفائزين» بعد إيقاف هذا الوضع.
          </div>

          {allGroupsByMonth.map(({ monthKey, list }) => (
            <div key={monthKey} className="space-y-3">
              <div className="text-sm font-black text-slate-800 px-2">
                شهر {monthKey}
              </div>
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                {list.map((monthData: any) => (
                  <MonthBlock
                    key={monthData.id}
                    monthData={monthData}
                    groupName={groupNameFor(monthData.groupId)}
                    showGroupNameBadge
                  />
                ))}
              </div>
            </div>
          ))}

          {allGroupsByMonth.length === 0 && (
            <div className="text-center p-12 bg-white rounded-2xl border border-slate-100 text-slate-500 text-sm">
              لا يوجد فائزين معلنون في أي مجموعة بعد.
            </div>
          )}
        </div>
      ) : (
        <>
          {/* Current + previous month side-by-side */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <div className="space-y-2">
              <div className="flex items-center gap-2 text-xs font-bold text-amber-700 px-2">
                <Crown className="w-4 h-4" />
                الشهر المختار: {selectedMonth}
              </div>
              {currentMonthData ? (
                <MonthBlock monthData={currentMonthData} />
              ) : (
                <div className="bg-white rounded-2xl border border-dashed border-amber-200 p-6 text-center text-xs text-slate-500">
                  لم يتم إعلان الفائزين لشهر {selectedMonth} بعد. اضغط «احسب وأعلن الفائزين».
                </div>
              )}
            </div>

            <div className="space-y-2">
              <div className="flex items-center gap-2 text-xs font-bold text-slate-500 px-2">
                <Medal className="w-4 h-4" />
                الشهر السابق: {previousMonthKey || '—'}
              </div>
              {previousMonthData ? (
                <MonthBlock monthData={previousMonthData} />
              ) : (
                <div className="bg-white rounded-2xl border border-dashed border-slate-200 p-6 text-center text-xs text-slate-400">
                  لا يوجد فائزون معلنون لشهر {previousMonthKey || 'السابق'}.
                </div>
              )}
            </div>
          </div>

          {/* Full archive (active group only) */}
          <div className="space-y-4">
            <div className="text-sm font-bold text-slate-700 px-2">
              أرشيف الأشهر السابقة — المجموعة النشطة ({activeGroup?.name || activeGroupId})
            </div>
            <div className="space-y-4">
              {winners.map(monthData => (
                <MonthBlock key={monthData.id} monthData={monthData} />
              ))}
              {winners.length === 0 && (
                <div className="text-center p-12 bg-white rounded-2xl border border-slate-100 text-slate-500 text-sm">
                  لم يتم إصدار أي نتائج شهرية بعد.
                </div>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
};
