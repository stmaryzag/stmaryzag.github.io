import React, { useState, useEffect } from 'react';
import { collection, query, where, onSnapshot, getDocs, setDoc, doc, deleteDoc } from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import { CheckCircle2, UserCheck, Calendar, Filter, Search, CheckCheck, Loader2, Award, Zap, XCircle, Users } from 'lucide-react';
import { UserData, ActivityType } from '../../types';
import { awardAfteqadPointsOnAttendance, revertAfteqadPointsOnAttendanceCancel, getLiturgicalWeekKey } from '../../utils/afetqadHelper';

// Inline SVG sparkline showing a deacon's last-4-weeks attendance pattern.
// We render 4 small bars; filled emerald = attended that liturgical week,
// short slate = missed. No external chart lib needed.
const AttendanceSparkline: React.FC<{
  deaconId: string;
  weeklyPatternMap: Record<string, Set<string>>;
  selectedDate: string;
}> = ({ deaconId, weeklyPatternMap, selectedDate }) => {
  // Compute the last 4 liturgical week keys ending at the selectedDate.
  const weekKeys: string[] = [];
  const cursor = new Date(selectedDate);
  for (let i = 0; i < 4; i++) {
    weekKeys.push(getLiturgicalWeekKey(cursor));
    cursor.setDate(cursor.getDate() - 7);
  }
  weekKeys.reverse(); // oldest -> newest

  const attended = weekKeys.map(wk => weeklyPatternMap[deaconId]?.has(wk) || false);
  const attendedCount = attended.filter(Boolean).length;

  return (
    <div className="flex items-center gap-1.5" title={`حضر ${attendedCount} من آخر 4 أسابيع`}>
      <div className="flex items-end gap-[2px] h-3.5">
        {attended.map((a, i) => (
          <div
            key={i}
            className={`w-[3px] rounded-sm transition-all ${a ? 'bg-emerald-500' : 'bg-slate-200'}`}
            style={{ height: a ? '100%' : '30%' }}
          />
        ))
        }
      </div>
      <span className="text-[9px] font-bold text-slate-400 tabular-nums">{attendedCount}/4</span>
    </div>
  );
};

export const FastAttendance = () => {
  const { userData } = useAuth();
  const { activeGroupId } = useGroup();
  
  const [deacons, setDeacons] = useState<UserData[]>([]);
  const [activities, setActivities] = useState<ActivityType[]>([]);
  const [selectedActivityId, setSelectedActivityId] = useState('');
  const [selectedDate, setSelectedDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [filterAssistant, setFilterAssistant] = useState('all');
  const [assistants, setAssistants] = useState<UserData[]>([]);
  
  const [searchTerm, setSearchTerm] = useState('');
  const [recordedMap, setRecordedMap] = useState<Record<string, boolean>>({});
  const [weeklyPatternMap, setWeeklyPatternMap] = useState<Record<string, Set<string>>>({});
  const [quickMode, setQuickMode] = useState(false);
  const [loading, setLoading] = useState(false);
  const [batchLoading, setBatchLoading] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');

  const [deaconLoading, setDeaconLoading] = useState<Record<string, boolean>>({});

  // 1. Fetch activities (group-scoped so deacons in group A don't see group B's activities)
  useEffect(() => {
    const unsubActivities = onSnapshot(
      query(
        collection(db, 'activity_types'),
        where('active', '==', true),
        where('groupId', '==', activeGroupId)
      ),
      (snap) => {
        const list = snap.docs.map(d => ({ id: d.id, ...d.data() } as ActivityType));
        setActivities(list);
      },
      (err) => console.error('FastAttendance: activities subscription error:', err)
    );

    return () => {
      unsubActivities();
    };
  }, [activeGroupId]);

  // When activities list changes (e.g. group switch), make sure selectedActivityId
  // still points to a valid activity — otherwise default to "قداس الأحد" or first.
  useEffect(() => {
    if (activities.length === 0) return;
    setSelectedActivityId(prev => {
      if (prev && activities.find(a => a.id === prev)) return prev;
      const sundayLiturgy = activities.find(a => (a.name || '').includes('قداس الأحد'));
      return (sundayLiturgy || activities[0]).id;
    });
  }, [activities]);

  // 1b. Fetch deacons & assistants (group-scoped)
  useEffect(() => {
    const unsubUsers = onSnapshot(
      query(collection(db, 'users'), where('groupId', '==', activeGroupId)),
      (snap) => {
        const all = snap.docs.map(d => ({ id: d.id, ...d.data() } as UserData));
        setDeacons(all.filter(u => u.role === 'deacon'));
        let allAssistants = all.filter(u => u.role === 'assistant' || u.role === 'admin');
        // Always include the current admin/assistant in the dropdown even if their
        // own user doc lives in another group (admins manage multiple groups).
        if (userData && (userData.role === 'admin' || userData.role === 'assistant')
            && !allAssistants.find(u => u.id === userData.id)) {
          allAssistants = [userData, ...allAssistants];
        }
        setAssistants(allAssistants);
      },
      (err) => console.error('FastAttendance: users subscription error:', err)
    );
    return () => unsubUsers();
  }, [activeGroupId, userData]);

  // Quick mode: force the activity to the default "قداس الأحد" activity.
  useEffect(() => {
    if (!quickMode) return;
    const sundayLiturgy = activities.find(a => (a.name || '').includes('قداس الأحد'));
    if (sundayLiturgy) {
      setSelectedActivityId(sundayLiturgy.id);
    } else if (activities.length > 0) {
      setSelectedActivityId(activities[0].id);
    }
  }, [quickMode, activities]);

  // 2. Fetch existing attendance records for the selected activity and date (group-scoped).
  //    Also builds the per-deacon sparkline map of the last 4 weeks from the SAME records.
  useEffect(() => {
    if (!selectedActivityId || !selectedDate || !activeGroupId) return;

    const fetchExisting = async () => {
      try {
        // Group-scoped query: only records for the active group + selected activity.
        // (Two equality filters are supported by Firestore single-field indexes — no
        // composite index needed.)
        const q = query(
          collection(db, 'attendance_records'),
          where('activityTypeId', '==', selectedActivityId),
          where('groupId', '==', activeGroupId)
        );
        const snap = await getDocs(q);

        const map: Record<string, boolean> = {};
        const weeklyMap: Record<string, Set<string>> = {};
        const fourWeeksAgo = new Date(selectedDate);
        fourWeeksAgo.setDate(fourWeeksAgo.getDate() - 28);
        const fourWeeksAgoMs = fourWeeksAgo.getTime();

        snap.docs.forEach(d => {
          const data = d.data();
          if (!data.date || !data.deaconId) return;
          // Existing records for selected date
          if (data.date.startsWith(selectedDate)) {
            map[data.deaconId] = true;
          }
          // Sparkline: any attendance within the last 4 weeks for THIS activity
          try {
            const recDate = new Date(data.date);
            if (recDate.getTime() >= fourWeeksAgoMs) {
              const wk = getLiturgicalWeekKey(recDate);
              if (!weeklyMap[data.deaconId]) weeklyMap[data.deaconId] = new Set();
              weeklyMap[data.deaconId].add(wk);
            }
          } catch {
            /* skip malformed date strings */
          }
        });

        setRecordedMap(map);
        setWeeklyPatternMap(weeklyMap);
      } catch (err) {
        console.error('FastAttendance: error fetching existing attendance:', err);
      }
    };

    fetchExisting();
  }, [selectedActivityId, selectedDate, activeGroupId]);

  const activeActivity = activities.find(a => a.id === selectedActivityId);

  // Filter deacons
  const filteredDeacons = deacons.filter(d => {
    if (filterAssistant !== 'all' && d.assignedAssistantId !== filterAssistant) return false;
    if (searchTerm.trim()) {
      const term = searchTerm.toLowerCase();
      const matchName = d.fullName?.toLowerCase().includes(term);
      const matchUser = d.username?.toLowerCase().includes(term);
      const matchPhone = d.ownPhone?.includes(term) || d.parentPhone?.includes(term);
      return matchName || matchUser || matchPhone;
    }
    return true;
  });

  const handleToggleAttendance = async (deacon: UserData) => {
    if (!activeActivity) {
      alert('يرجى اختيار النشاط أولاً');
      return;
    }

    if (deaconLoading[deacon.id]) return; // Prevent double clicks
    
    const isAlreadyRecorded = !!recordedMap[deacon.id];
    
    setDeaconLoading(prev => ({ ...prev, [deacon.id]: true }));

    try {
      if (!isAlreadyRecorded) {
        // Record attendance & add points
        const recordDate = `${selectedDate}T${new Date().toTimeString().slice(0, 8)}Z`;
        const monthKey = selectedDate.slice(0, 7);
        const uniqueRecordId = `${deacon.id}_${activeActivity.id}_${selectedDate}`;

        await setDoc(doc(db, 'attendance_records', uniqueRecordId), {
          deaconId: deacon.id,
          activityTypeId: activeActivity.id,
          activityName: activeActivity.name,
          date: recordDate,
          status: 'confirmed',
          recordedBy: userData?.id,
          recordedByName: userData?.fullName || 'الخادم',
          timestamp: new Date().toISOString(),
          groupId: activeGroupId
        });

        const uniquePointsId = `att_pt_${deacon.id}_${activeActivity.id}_${selectedDate}`;
        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: deacon.id,
          activityTypeId: activeActivity.id,
          reason: `حضور: ${activeActivity.name}`,
          points: activeActivity.defaultPoints || 0,
          date: recordDate,
          addedBy: userData?.id,
          monthKey,
          groupId: activeGroupId
        });

        // Check and award Afteqad points to deacons who contacted this attendee
        const rewarded = await awardAfteqadPointsOnAttendance(deacon.id, deacon.fullName, selectedDate, userData?.id);

        setRecordedMap(prev => ({ ...prev, [deacon.id]: true }));
        if (rewarded.length > 0) {
          setSuccessMsg(`تم تسجيل حضور ${deacon.fullName} (+${activeActivity.defaultPoints} نقطة) ومكافأة ${rewarded.length} خادم شماس قاموا بافتقاده ✨`);
        } else {
          setSuccessMsg(`تم تسجيل حضور ${deacon.fullName} (+${activeActivity.defaultPoints} نقطة)`);
        }
      } else {
        // Unmark: Delete attendance record in Firestore and remove/deduct points.
        // Use explicit error logging instead of swallowing silently.
        const uniqueRecordId = `${deacon.id}_${activeActivity.id}_${selectedDate}`;
        const uniquePointsId = `att_pt_${deacon.id}_${activeActivity.id}_${selectedDate}`;
        
        await deleteDoc(doc(db, 'attendance_records', uniqueRecordId)).catch((err) => {
          console.error('FastAttendance: failed to delete attendance record', err);
        });
        await deleteDoc(doc(db, 'points_log', uniquePointsId)).catch((err) => {
          console.error('FastAttendance: failed to delete points log', err);
        });
        
        // Revert any Afteqad points awarded to callers
        await revertAfteqadPointsOnAttendanceCancel(deacon.id, selectedDate);
        
        // Also cleanup any old legacy records that might exist with random IDs to be safe
        const qAtt = query(
          collection(db, 'attendance_records'),
          where('deaconId', '==', deacon.id),
          where('activityTypeId', '==', activeActivity.id)
        );
        const attSnap = await getDocs(qAtt);
        for (const d of attSnap.docs) {
          const data = d.data();
          if (data.date && data.date.startsWith(selectedDate) && d.id !== uniqueRecordId) {
            await deleteDoc(doc(db, 'attendance_records', d.id));
          }
        }

        const qPts = query(
          collection(db, 'points_log'),
          where('deaconId', '==', deacon.id)
        );
        const ptsSnap = await getDocs(qPts);
        for (const d of ptsSnap.docs) {
          const data = d.data();
          const matchesActivity = (data.activityTypeId === activeActivity.id) || 
            (data.reason && data.reason.includes(activeActivity.name));
          const matchesDate = (data.date && data.date.startsWith(selectedDate));
          if (matchesActivity && matchesDate && d.id !== uniquePointsId) {
            await deleteDoc(doc(db, 'points_log', d.id));
          }
        }

        setRecordedMap(prev => {
          const next = { ...prev };
          delete next[deacon.id];
          return next;
        });
        setSuccessMsg(`تم إلغاء حضور ${deacon.fullName} وخصم النقاط بنجاح (-${activeActivity.defaultPoints} نقطة)`);
      }
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error(err);
      alert('حدث خطأ أثناء تعديل الحضور: ' + err.message);
    } finally {
      setDeaconLoading(prev => ({ ...prev, [deacon.id]: false }));
    }
  };

  const handleMarkAllVisible = async () => {
    if (!activeActivity) return;
    const unrecorded = filteredDeacons.filter(d => !recordedMap[d.id]);
    if (unrecorded.length === 0) {
      alert('جميع الشمامسة الظاهرين مسجل حضورهم بالفعل.');
      return;
    }

    if (!window.confirm(`هل تريد تسجيل حضور جماعي لـ ${unrecorded.length} شماس بنشاط (${activeActivity.name})؟`)) return;

    setBatchLoading(true);
    try {
      const recordDate = `${selectedDate}T${new Date().toTimeString().slice(0, 8)}Z`;
      const monthKey = selectedDate.slice(0, 7);

      for (const d of unrecorded) {
        const uniqueRecordId = `${d.id}_${activeActivity.id}_${selectedDate}`;
        await setDoc(doc(db, 'attendance_records', uniqueRecordId), {
          deaconId: d.id,
          activityTypeId: activeActivity.id,
          activityName: activeActivity.name,
          date: recordDate,
          status: 'confirmed',
          recordedBy: userData?.id,
          recordedByName: userData?.fullName || 'الخادم',
          timestamp: new Date().toISOString(),
          groupId: activeGroupId
        });

        const uniquePointsId = `att_pt_${d.id}_${activeActivity.id}_${selectedDate}`;
        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: d.id,
          activityTypeId: activeActivity.id,
          reason: `حضور جماعي: ${activeActivity.name}`,
          points: activeActivity.defaultPoints || 0,
          date: recordDate,
          addedBy: userData?.id,
          monthKey,
          groupId: activeGroupId
        });

        // Trigger Afteqad reward check
        await awardAfteqadPointsOnAttendance(d.id, d.fullName, selectedDate, userData?.id);
      }

      const updated = { ...recordedMap };
      unrecorded.forEach(d => { updated[d.id] = true; });
      setRecordedMap(updated);

      setSuccessMsg(`تم تسجيل الحضور الجماعي لـ ${unrecorded.length} شماس بنجاح! 🎉`);
      setTimeout(() => setSuccessMsg(''), 4000);
    } catch (err: any) {
      console.error(err);
      alert('حدث خطأ أثناء التسجيل الجماعي: ' + err.message);
    } finally {
      setBatchLoading(false);
    }
  };

  // Bulk unmark: remove attendance + points for all currently-recorded visible deacons.
  // Uses explicit error logging (no silent catches) so failures surface in console.
  const handleUnmarkAllVisible = async () => {
    if (!activeActivity) return;
    const recorded = filteredDeacons.filter(d => recordedMap[d.id]);
    if (recorded.length === 0) {
      alert('لا يوجد شمامسة مسجلين لإلغائهم.');
      return;
    }

    if (!window.confirm(`هل تريد إلغاء حضور جماعي لـ ${recorded.length} شماس بنشاط (${activeActivity.name})؟ سيتم خصم النقاط أيضاً.`)) return;

    setBatchLoading(true);
    try {
      for (const d of recorded) {
        const uniqueRecordId = `${d.id}_${activeActivity.id}_${selectedDate}`;
        const uniquePointsId = `att_pt_${d.id}_${activeActivity.id}_${selectedDate}`;

        await deleteDoc(doc(db, 'attendance_records', uniqueRecordId)).catch((err) => {
          console.error('FastAttendance: bulk delete attendance record failed', err);
        });
        await deleteDoc(doc(db, 'points_log', uniquePointsId)).catch((err) => {
          console.error('FastAttendance: bulk delete points log failed', err);
        });

        // Revert any Afteqad rewards that were triggered by the now-cancelled attendance
        await revertAfteqadPointsOnAttendanceCancel(d.id, selectedDate);
      }

      setRecordedMap(prev => {
        const next = { ...prev };
        recorded.forEach(d => { delete next[d.id]; });
        return next;
      });

      setSuccessMsg(`تم إلغاء حضور ${recorded.length} شماس بنجاح (-${activeActivity.defaultPoints} نقطة لكل منهم)`);
      setTimeout(() => setSuccessMsg(''), 4000);
    } catch (err: any) {
      console.error(err);
      alert('حدث خطأ أثناء الإلغاء الجماعي: ' + err.message);
    } finally {
      setBatchLoading(false);
    }
  };

  const recordedCount = filteredDeacons.filter(d => recordedMap[d.id]).length;

  return (
    <div className="space-y-6">
      {/* Header Banner */}
      <div className="bg-gradient-to-r from-teal-700 via-emerald-800 to-slate-900 text-white p-6 rounded-3xl shadow-sm border border-teal-600/30">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/10 rounded-2xl backdrop-blur-md">
              <UserCheck className="w-8 h-8 text-emerald-300" />
            </div>
            <div>
              <span className="inline-block px-3 py-0.5 bg-emerald-500/30 text-emerald-200 text-xs font-bold rounded-full mb-1">
                نظام التحضير الفوري والسريع
              </span>
              <h2 className="text-xl md:text-2xl font-black">تسجيل الحضور السريع والجماعي</h2>
              <p className="text-xs text-emerald-100/80 mt-0.5">
                تحضير الشمامسة بنقرة واحدة وتوزيع نقاط القداسات والأنشطة فورياً
              </p>
            </div>
          </div>

          <div className="bg-white/10 backdrop-blur-md px-4 py-3 rounded-2xl border border-white/15 text-center">
            <span className="text-[10px] text-emerald-200 block font-bold">الحاضرون اليوم</span>
            <span className="text-xl font-black text-white">{recordedCount} / {filteredDeacons.length}</span>
          </div>
        </div>
      </div>

      {/* Summary Bar — present/total for the selected activity & date */}
      <div className="bg-white p-4 rounded-2xl shadow-sm border border-emerald-100 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className={`p-2.5 rounded-xl ${recordedCount === filteredDeacons.length && filteredDeacons.length > 0 ? 'bg-emerald-100' : 'bg-amber-100'}`}>
            <Users className={`w-5 h-5 ${recordedCount === filteredDeacons.length && filteredDeacons.length > 0 ? 'text-emerald-600' : 'text-amber-600'}`} />
          </div>
          <div>
            <span className="block text-[10px] text-slate-500 font-bold">ملخص التحضير</span>
            <span className="block text-sm font-black text-slate-800">
              {activeActivity?.name || '—'} · {selectedDate}
            </span>
          </div>
        </div>
        <div className="flex items-center gap-4">
          <div className="text-center px-4 py-1.5 bg-emerald-50 rounded-xl border border-emerald-100">
            <div className="text-[10px] text-emerald-700 font-bold">الحاضرون</div>
            <div className="text-lg font-black text-emerald-700 tabular-nums">{recordedCount}</div>
          </div>
          <div className="text-center px-4 py-1.5 bg-slate-50 rounded-xl border border-slate-200">
            <div className="text-[10px] text-slate-500 font-bold">الإجمالي</div>
            <div className="text-lg font-black text-slate-700 tabular-nums">{filteredDeacons.length}</div>
          </div>
          <div className="text-center px-4 py-1.5 bg-amber-50 rounded-xl border border-amber-100">
            <div className="text-[10px] text-amber-700 font-bold">الغائبون</div>
            <div className="text-lg font-black text-amber-700 tabular-nums">{filteredDeacons.length - recordedCount}</div>
          </div>
        </div>
      </div>

      {/* Control Bar: Activity selector, Date, Filter */}
      <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 space-y-4">
        {/* Quick Mode toggle */}
        <div className="flex items-center justify-between bg-gradient-to-l from-emerald-50 to-slate-50 p-3 rounded-2xl border border-emerald-100">
          <div className="flex items-center gap-2">
            <Zap className={`w-4 h-4 ${quickMode ? 'text-emerald-600' : 'text-slate-400'}`} />
            <div>
              <p className="text-xs font-bold text-slate-800">وضع سريع</p>
              <p className="text-[10px] text-slate-500">يخفي اختيار النشاط ويستخدم «قداس الأحد» افتراضياً</p>
            </div>
          </div>
          <label className="relative inline-flex items-center cursor-pointer">
            <input
              type="checkbox"
              checked={quickMode}
              onChange={() => setQuickMode(v => !v)}
              className="sr-only peer"
            />
            <div className="w-11 h-6 bg-slate-200 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
          </label>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          {/* Activity selector — hidden when quick mode is on */}
          {!quickMode && (
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1.5 flex items-center gap-1.5">
                <Award className="w-4 h-4 text-emerald-600" />
                النشاط أو القداس
              </label>
              <select
                value={selectedActivityId}
                onChange={(e) => setSelectedActivityId(e.target.value)}
                className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-800 focus:outline-none focus:border-emerald-500"
              >
                {activities.map(act => (
                  <option key={act.id} value={act.id}>
                    {act.name} (+{act.defaultPoints} نقطة)
                  </option>
                ))}
              </select>
            </div>
          )}

          {/* When quick mode is on, show a read-only chip explaining the active activity */}
          {quickMode && (
            <div className="sm:col-span-1">
              <label className="block text-xs font-bold text-slate-700 mb-1.5 flex items-center gap-1.5">
                <Award className="w-4 h-4 text-emerald-600" />
                النشاط النشط (وضع سريع)
              </label>
              <div className="w-full px-3.5 py-2.5 bg-emerald-50 border border-emerald-200 rounded-xl text-xs font-bold text-emerald-800 flex items-center gap-2">
                <Zap className="w-3.5 h-3.5" />
                {activeActivity?.name || 'قداس الأحد'}
                <span className="mr-auto text-[10px] text-emerald-600">+{activeActivity?.defaultPoints || 0} نقطة</span>
              </div>
            </div>
          )}

          <div>
            <label className="block text-xs font-bold text-slate-700 mb-1.5 flex items-center gap-1.5">
              <Calendar className="w-4 h-4 text-blue-600" />
              تاريخ القداس / النشاط
            </label>
            <input
              type="date"
              value={selectedDate}
              onChange={(e) => setSelectedDate(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-800 focus:outline-none focus:border-emerald-500 font-mono"
            />
          </div>

          {userData?.role === 'admin' && (
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1.5 flex items-center gap-1.5">
                <Filter className="w-4 h-4 text-indigo-600" />
                تصفية حسب الخادم المسؤول
              </label>
              <select
                value={filterAssistant}
                onChange={(e) => setFilterAssistant(e.target.value)}
                className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-800 focus:outline-none focus:border-emerald-500"
              >
                <option value="all">جميع الشمامسة والخُدام</option>
                {assistants.map(a => (
                  <option key={a.id} value={a.id}>{a.fullName} ({a.username})</option>
                ))}
              </select>
            </div>
          )}

          <div className={userData?.role === 'admin' ? '' : 'sm:col-span-2'}>
            <label className="block text-xs font-bold text-slate-700 mb-1.5 flex items-center gap-1.5">
              <Search className="w-4 h-4 text-slate-400" />
              بحث بالاسم أو الهاتف
            </label>
            <input
              type="text"
              placeholder="اكتب اسم الشماس للبحث السريع..."
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-emerald-500"
            />
          </div>
        </div>

        {/* Bulk Actions: select all / unselect all */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pt-3 border-t border-slate-100">
          <div className="text-xs text-slate-500">
            اضغط على بطاقة أي شماس لتحضيره فوراً أو استخدم التحضير/الإلغاء الجماعي
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleUnmarkAllVisible}
              disabled={batchLoading || recordedCount === 0}
              className="px-4 py-2.5 bg-rose-50 hover:bg-rose-100 text-rose-700 border border-rose-200 rounded-2xl text-xs font-bold flex items-center justify-center gap-2 transition-all disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {batchLoading ? <Loader2 className="w-4 h-4 animate-spin" /> : <XCircle className="w-4 h-4" />}
              إلغاء الكل ({recordedCount})
            </button>

            <button
              type="button"
              onClick={handleMarkAllVisible}
              disabled={batchLoading || filteredDeacons.length === 0}
              className="px-4 py-2.5 bg-emerald-600 hover:bg-emerald-700 text-white rounded-2xl text-xs font-bold flex items-center justify-center gap-2 transition-all shadow-sm shadow-emerald-600/20 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              {batchLoading ? <Loader2 className="w-4 h-4 animate-spin" /> : <CheckCheck className="w-4 h-4" />}
              تحديد الكل ({filteredDeacons.length - recordedCount} متبقي)
            </button>
          </div>
        </div>
      </div>

      {successMsg && (
        <div className="p-4 bg-emerald-50 text-emerald-800 rounded-2xl border border-emerald-200 text-xs font-bold text-center animate-in fade-in">
          {successMsg}
        </div>
      )}

      {/* Deacon Cards Grid */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
        {filteredDeacons.map(deacon => {
          const isPresent = !!recordedMap[deacon.id];

          return (
            <div
              key={deacon.id}
              onClick={() => handleToggleAttendance(deacon)}
              className={`p-4 rounded-3xl border-2 transition-all cursor-pointer flex items-center justify-between gap-3 select-none ${
                isPresent 
                  ? 'bg-emerald-50/80 border-emerald-500 shadow-xs ring-2 ring-emerald-500/10' 
                  : 'bg-white hover:bg-slate-50 border-slate-100 hover:border-slate-200 shadow-xs'
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                {deacon.photoUrl ? (
                  <img src={deacon.photoUrl} alt="" className="w-11 h-11 rounded-full object-cover border border-slate-200 shrink-0" />
                ) : (
                  <div className={`w-11 h-11 rounded-full flex items-center justify-center font-bold text-sm shrink-0 ${
                    isPresent ? 'bg-emerald-200 text-emerald-800' : 'bg-slate-100 text-slate-500'
                  }`}>
                    {deacon.fullName?.charAt(0) || 'ش'}
                  </div>
                )}

                <div className="min-w-0">
                  <h4 className={`font-bold text-xs truncate ${isPresent ? 'text-emerald-950' : 'text-slate-800'}`}>
                    {deacon.fullName}
                  </h4>
                  <div className="flex items-center gap-2 mt-0.5">
                    <span className="text-[10px] text-slate-400 font-mono" dir="ltr">@{deacon.username}</span>
                    {deacon.ownPhone && (
                      <span className="text-[10px] text-slate-500 font-mono" dir="ltr">{deacon.ownPhone}</span>
                    )}
                  </div>
                </div>
              </div>

              <div className="shrink-0">
                {deaconLoading[deacon.id] ? (
                  <div className="w-8 h-8 rounded-full border-2 border-slate-200 flex items-center justify-center text-slate-300">
                    <Loader2 className="w-4 h-4 animate-spin" />
                  </div>
                ) : isPresent ? (
                  <div className="w-8 h-8 rounded-full bg-emerald-500 text-white flex items-center justify-center shadow-xs">
                    <CheckCircle2 className="w-5 h-5" />
                  </div>
                ) : (
                  <div className="w-8 h-8 rounded-full border-2 border-slate-200 flex items-center justify-center text-slate-300 hover:border-emerald-400">
                    <UserCheck className="w-4 h-4" />
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {filteredDeacons.length === 0 && (
        <div className="text-center py-12 bg-white rounded-3xl border border-slate-100 p-6 text-slate-400 text-xs">
          لا يوجد شمامسة مطابقين لشروط البحث والتصفية.
        </div>
      )}
    </div>
  );
};
