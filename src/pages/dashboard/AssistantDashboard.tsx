// ============================================================================
// AssistantDashboard — premium, gamified control panel for the servant
// (الخادم). Manages deacons in the active group: attendance, subscriptions,
// quick points keypad, and group stats. Uses the premium cosmic design
// system + gamification helpers.
// ============================================================================

import React, { useState, useEffect, useMemo, useRef } from 'react';
import {
  collection, query, where, onSnapshot, doc, getDoc, getDocs,
  addDoc, setDoc, deleteDoc, updateDoc
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import {
  computeLevel, computeTotalXP, computeStreak,
  fireConfetti, animateNumber
} from '../../lib/gamification';
import { resolveEffectiveGroupId } from '../../lib/groups';
import type {
  SubscriptionRecord, PointLog, AttendanceRecord, UserData, ActivityType, Quiz
} from '../../types';
import { subscribeSystemSettings } from '../../utils/systemSettings';
import { sendSubscriptionNotification } from '../../utils/notificationHelper';
import { sendOneSignalPush } from '../../utils/onesignal';
import {
  awardAfteqadPointsOnAttendance, revertAfteqadPointsOnAttendanceCancel
} from '../../utils/afetqadHelper';
import {
  Users, CheckCircle, Clock, Loader2, CreditCard, CheckCircle2, XCircle, UserCheck,
  Trash2, Search, Filter, Sparkles, Send, Star, Plus, Minus, Undo2, Zap, BarChart3,
  TrendingUp, Award, Crown, Layers, MessageCircle
} from 'lucide-react';
import clsx from 'clsx';
import { useNavigate } from 'react-router-dom';

type TabKey = 'attendance' | 'subscriptions' | 'points' | 'stats';

const TABS: { key: TabKey; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { key: 'attendance',   label: 'تسجيل الحضور',  icon: UserCheck },
  { key: 'subscriptions',label: 'الاشتراكات',   icon: CreditCard },
  { key: 'points',       label: 'النقاط',       icon: Star },
  { key: 'stats',        label: 'إحصائيات',     icon: BarChart3 },
];

// ---------------------------------------------------------------------------
// AnimatedNumber — uses the gamification `animateNumber` helper to count up.
// ---------------------------------------------------------------------------
const AnimatedNumber: React.FC<{ value: number; duration?: number; suffix?: string }> = ({
  value, duration = 900, suffix = ''
}) => {
  const [display, setDisplay] = useState(0);
  const fromRef = useRef(0);
  useEffect(() => {
    let cancelled = false;
    animateNumber(fromRef.current, value, duration, (v) => {
      if (!cancelled) setDisplay(v);
    });
    fromRef.current = value;
    return () => { cancelled = true; };
  }, [value, duration]);
  return <>{display.toLocaleString('ar-EG')}{suffix}</>;
};

// ---------------------------------------------------------------------------
// Helper: last N weeks (each entry {start, end}).
// ---------------------------------------------------------------------------
const lastNWeeks = (n: number): { start: Date; end: Date }[] => {
  const out: { start: Date; end: Date }[] = [];
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const dayOfWeek = today.getDay(); // 0 = Sun
  const sunday = new Date(today);
  sunday.setDate(today.getDate() - dayOfWeek);
  for (let i = n - 1; i >= 0; i--) {
    const start = new Date(sunday);
    start.setDate(sunday.getDate() - i * 7);
    const end = new Date(start);
    end.setDate(start.getDate() + 6);
    out.push({ start, end });
  }
  return out;
};

const MONTH_NAMES_AR = [
  'يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو',
  'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'
];

export const AssistantDashboard = () => {
  const { userData } = useAuth();
  const { activeGroupId, activeGroup } = useGroup();
  const navigate = useNavigate();

  // ----------------------- State -----------------------
  const [deacons, setDeacons] = useState<UserData[]>([]);
  const [activities, setActivities] = useState<ActivityType[]>([]);
  const [teams, setTeams] = useState<any[]>([]);
  const [subscriptions, setSubscriptions] = useState<Record<string, SubscriptionRecord>>({});
  const [attendanceMap, setAttendanceMap] = useState<Record<string, boolean>>({});
  const [allAttendanceRecords, setAllAttendanceRecords] = useState<AttendanceRecord[]>([]);
  const [recentPointsLog, setRecentPointsLog] = useState<PointLog[]>([]);
  const [activeQuizzes, setActiveQuizzes] = useState<Quiz[]>([]);
  // Legacy global system settings — used as a FALLBACK when the active group
  // hasn't configured its own subscription values.
  const [systemSubscriptionPoints, setSystemSubscriptionPoints] = useState<number>(300);
  const [systemSubscriptionAmount, setSystemSubscriptionAmount] = useState<number>(30);

  const [selectedActivity, setSelectedActivity] = useState('');
  const [selectedDate, setSelectedDate] = useState<string>(new Date().toISOString().slice(0, 10));
  const [selectedTeamFilter, setSelectedTeamFilter] = useState('');
  const [searchTerm, setSearchTerm] = useState('');
  const [filterScope, setFilterScope] = useState<'all' | 'my'>('all');

  const [activeTab, setActiveTab] = useState<TabKey>('attendance');
  const [selectedDeaconForPoints, setSelectedDeaconForPoints] = useState<string | null>(null);

  const [attendanceLoadingId, setAttendanceLoadingId] = useState<string | null>(null);
  const [bulkLoading, setBulkLoading] = useState(false);
  const [subLoadingId, setSubLoadingId] = useState<string | null>(null);
  const [pushLoadingId, setPushLoadingId] = useState<string | null>(null);
  const [pointsLoading, setPointsLoading] = useState(false);
  const [undoLoadingId, setUndoLoadingId] = useState<string | null>(null);

  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  const now = new Date();
  const todayDateStr = now.toISOString().slice(0, 10);
  const currentMonthKey = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
  const currentMonthName = MONTH_NAMES_AR[now.getMonth()];

  // ----------------------- System settings (fallback only) -----------------------
  useEffect(() => {
    const unsub = subscribeSystemSettings((cfg) => {
      setSystemSubscriptionPoints(cfg.subscriptionPoints ?? 300);
      setSystemSubscriptionAmount(cfg.subscriptionAmount ?? 30);
    });
    return () => unsub();
  }, []);

  // Effective subscription config — PREFER the ACTIVE GROUP's settings, with
  // the legacy global system_settings as fallback (mirrors ManageSubscriptions).
  const subscriptionPoints: number = (activeGroup?.settings as any)?.subscriptionPoints ?? systemSubscriptionPoints;
  const subscriptionAmount: number = (activeGroup?.settings as any)?.monthlySubscriptionAmount ?? systemSubscriptionAmount;

  // ----------------------- Group-scoped subscriptions -----------------------
  useEffect(() => {
    if (!userData?.id || !activeGroupId) return;

    // Deacons in the active group
    const qDeacons = query(
      collection(db, 'users'),
      where('role', '==', 'deacon'),
      where('groupId', '==', activeGroupId)
    );
    const unsubDeacons = onSnapshot(qDeacons, (snap) => {
      setDeacons(snap.docs.map(d => ({ id: d.id, ...d.data() }) as UserData));
    }, (err) => {
      console.error('AssistantDashboard: deacons listener failed:', err);
      setErrorMsg('تعذر تحميل قائمة الشمامسة.');
    });

    // Activities (active) in the active group
    const qActivities = query(
      collection(db, 'activity_types'),
      where('active', '==', true),
      where('groupId', '==', activeGroupId)
    );
    const unsubActivities = onSnapshot(qActivities, (snap) => {
      const acts = snap.docs.map(d => ({ id: d.id, ...d.data() }) as ActivityType);
      setActivities(acts);
      setSelectedActivity(prev => (acts.length > 0 && acts.find(a => a.id === prev)) ? prev : (acts[0]?.id || ''));
    }, (err) => {
      console.error('AssistantDashboard: activities listener failed:', err);
    });

    // Teams in the active group (for filter)
    const qTeams = query(
      collection(db, 'teams'),
      where('groupId', '==', activeGroupId)
    );
    const unsubTeams = onSnapshot(qTeams, (snap) => {
      setTeams(snap.docs.map(d => ({ id: d.id, ...d.data() })));
    }, (err) => {
      console.error('AssistantDashboard: teams listener failed:', err);
    });

    // Subscriptions for current month + group
    const qSubs = query(
      collection(db, 'subscriptions'),
      where('monthKey', '==', currentMonthKey),
      where('groupId', '==', activeGroupId)
    );
    const unsubSubs = onSnapshot(qSubs, (snap) => {
      const subMap: Record<string, SubscriptionRecord> = {};
      snap.docs.forEach(docSnap => {
        const data = docSnap.data() as SubscriptionRecord;
        subMap[data.deaconId] = { ...data, id: docSnap.id };
      });
      setSubscriptions(subMap);
    }, (err) => {
      console.error('AssistantDashboard: subscriptions listener failed:', err);
    });

    // All attendance records for the group (for sparklines + stats)
    const qAllAtt = query(
      collection(db, 'attendance_records'),
      where('groupId', '==', activeGroupId)
    );
    const unsubAllAtt = onSnapshot(qAllAtt, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as AttendanceRecord);
      setAllAttendanceRecords(list);
    }, (err) => {
      console.error('AssistantDashboard: attendance listener failed:', err);
      setAllAttendanceRecords([]);
    });

    // Recent points log for the group (last 20)
    const qPointsLog = query(
      collection(db, 'points_log'),
      where('groupId', '==', activeGroupId)
    );
    const unsubPoints = onSnapshot(qPointsLog, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as PointLog);
      list.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime());
      setRecentPointsLog(list.slice(0, 20));
    }, (err) => {
      console.error('AssistantDashboard: points_log listener failed:', err);
      setRecentPointsLog([]);
    });

    // Active quizzes for the group (or 'all')
    const qQuizzes = query(
      collection(db, 'quizzes'),
      where('active', '==', true)
    );
    const unsubQuizzes = onSnapshot(qQuizzes, (snap) => {
      const all = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as Quiz);
      // Client-side filter: include group-scoped + 'all'
      const filtered = all.filter(q => q.groupId === activeGroupId || q.groupId === 'all');
      setActiveQuizzes(filtered);
    }, (err) => {
      console.error('AssistantDashboard: quizzes listener failed:', err);
      setActiveQuizzes([]);
    });

    setSelectedTeamFilter('');

    return () => {
      unsubDeacons();
      unsubActivities();
      unsubTeams();
      unsubSubs();
      unsubAllAtt();
      unsubPoints();
      unsubQuizzes();
    };
  }, [userData?.id, activeGroupId, currentMonthKey]);

  // ----------------------- Today's attendance for selected activity+date -----------------------
  useEffect(() => {
    if (!selectedActivity || !activeGroupId || !selectedDate) {
      setAttendanceMap({});
      return;
    }
    // Filter the live all-attendance records for the selected activity + date.
    const map: Record<string, boolean> = {};
    allAttendanceRecords.forEach(r => {
      const aId = (r as any).activityTypeId || (r as any).activityId;
      if (aId !== selectedActivity) return;
      if (r.date && r.date.startsWith(selectedDate)) {
        map[r.deaconId] = true;
      }
    });
    setAttendanceMap(map);
  }, [selectedActivity, selectedDate, activeGroupId, allAttendanceRecords]);

  // ----------------------- Handlers -----------------------

  const flashSuccess = (msg: string) => {
    setSuccessMsg(msg);
    setTimeout(() => setSuccessMsg(''), 3500);
  };

  const handleToggleAttendance = async (deacon: UserData) => {
    if (!selectedActivity) {
      setErrorMsg('يرجى اختيار النشاط أولاً.');
      setTimeout(() => setErrorMsg(''), 3000);
      return;
    }
    setAttendanceLoadingId(deacon.id);
    const isAttended = !!attendanceMap[deacon.id];
    const activity = activities.find(a => a.id === selectedActivity);
    const points = activity?.defaultPoints || 0;

    try {
      if (!isAttended) {
        const recordDate = `${selectedDate}T${new Date().toTimeString().slice(0, 8)}Z`;
        // Deterministic ids (FastAttendance convention) so every page awards
        // and reverts the exact SAME docs:
        //   attendance_records → ${deaconId}_${activityId}_${date}
        //   points_log        → att_pt_${deaconId}_${activityId}_${date}
        const uniqueRecordId = `${deacon.id}_${selectedActivity}_${selectedDate}`;
        const uniquePointsId = `att_pt_${deacon.id}_${selectedActivity}_${selectedDate}`;

        await setDoc(doc(db, 'attendance_records', uniqueRecordId), {
          deaconId: deacon.id,
          deaconName: deacon.fullName,
          activityTypeId: selectedActivity,
          activityId: selectedActivity,
          activityName: activity?.name || 'نشاط',
          date: recordDate,
          status: 'confirmed',
          recordedBy: userData?.id,
          recordedByName: userData?.fullName || 'الخادم',
          groupId: activeGroupId,
          timestamp: new Date().toISOString(),
          monthKey: currentMonthKey
        });

        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: deacon.id,
          activityTypeId: selectedActivity,
          reason: `حضور: ${activity?.name || 'نشاط'}`,
          points,
          date: recordDate,
          addedBy: userData?.id,
          monthKey: currentMonthKey,
          groupId: activeGroupId
        });

        // Award afteqad points to callers who contacted this attendee.
        const rewarded = await awardAfteqadPointsOnAttendance(
          deacon.id, deacon.fullName || 'شماس', selectedDate, userData?.id
        );

        // Animate confetti when first attendance is recorded
        if (Object.keys(attendanceMap).length === 0) {
          fireConfetti(30, 2500);
        }

        setAttendanceMap(prev => ({ ...prev, [deacon.id]: true }));
        if (rewarded.length > 0) {
          flashSuccess(`تم تسجيل حضور ${deacon.fullName} (+${points} نقطة) ومكافأة ${rewarded.length} شماس قاموا بافتقاده ✨`);
        } else {
          flashSuccess(`تم تسجيل حضور ${deacon.fullName} (+${points} نقطة) ✅`);
        }
      } else {
        // Cancel attendance — delete the deterministic doc ids first (the same
        // ids every page now uses), then sweep any legacy random-id duplicates.
        const uniqueRecordId = `${deacon.id}_${selectedActivity}_${selectedDate}`;
        const uniquePointsId = `att_pt_${deacon.id}_${selectedActivity}_${selectedDate}`;
        await deleteDoc(doc(db, 'attendance_records', uniqueRecordId));
        await deleteDoc(doc(db, 'points_log', uniquePointsId));
        await revertAfteqadPointsOnAttendanceCancel(deacon.id, selectedDate);

        // Legacy cleanup: delete older random-id attendance duplicates for
        // this deacon + activity + date (written before ids were unified).
        const toDelete = allAttendanceRecords.filter(r => {
          const aId = (r as any).activityTypeId || (r as any).activityId;
          return r.deaconId === deacon.id && aId === selectedActivity && r.date?.startsWith(selectedDate);
        });
        for (const r of toDelete) {
          if (r.id && r.id !== uniqueRecordId) await deleteDoc(doc(db, 'attendance_records', r.id));
        }

        // Legacy cleanup: delete older random-id points duplicates for this
        // deacon + activity + date (the deterministic ids make revert exact,
        // so no compensating negative entry is needed anymore).
        const qPts = query(
          collection(db, 'points_log'),
          where('deaconId', '==', deacon.id),
          where('groupId', '==', activeGroupId)
        );
        const ptsSnap = await getDocs(qPts);
        for (const d of ptsSnap.docs) {
          if (d.id === uniquePointsId) continue;
          const data = d.data() as PointLog;
          const matchesAct = (data as any).activityTypeId === selectedActivity
                          || (data.reason || '').includes(activity?.name || '@@@');
          const matchesDate = data.date && data.date.startsWith(selectedDate);
          if (matchesAct && matchesDate) {
            await deleteDoc(doc(db, 'points_log', d.id));
          }
        }

        setAttendanceMap(prev => {
          const next = { ...prev };
          delete next[deacon.id];
          return next;
        });
        flashSuccess(`تم إلغاء حضور ${deacon.fullName} وخصم النقاط (-${points})`);
      }
    } catch (error: any) {
      console.error('handleToggleAttendance failed:', error);
      setErrorMsg('حدث خطأ أثناء تعديل الحضور: ' + (error?.message || 'خطأ غير معروف'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setAttendanceLoadingId(null);
    }
  };

  const handleBulkAttendance = async (markPresent: boolean) => {
    if (!selectedActivity) {
      setErrorMsg('يرجى اختيار النشاط أولاً.');
      setTimeout(() => setErrorMsg(''), 3000);
      return;
    }
    setBulkLoading(true);
    const activity = activities.find(a => a.id === selectedActivity);
    const points = activity?.defaultPoints || 0;
    const targets = filteredDeacons.filter(d => markPresent ? !attendanceMap[d.id] : attendanceMap[d.id]);
    if (targets.length === 0) {
      flashSuccess(markPresent ? 'جميع الشمامسة حاضرون بالفعل.' : 'لا يوجد حضور لإلغاؤه.');
      setBulkLoading(false);
      return;
    }
    try {
      for (const deacon of targets) {
        await handleToggleAttendance(deacon);
      }
      if (markPresent) fireConfetti(50, 3000);
      flashSuccess(markPresent
        ? `تم تحديد ${targets.length} شماس كحاضر ✅`
        : `تم إلغاء حضور ${targets.length} شماس`);
    } catch (err: any) {
      console.error('handleBulkAttendance failed:', err);
      setErrorMsg('فشل التحديد الجماعي: ' + (err?.message || 'خطأ'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setBulkLoading(false);
    }
  };

  const handleToggleSubPayment = async (deacon: UserData) => {
    setSubLoadingId(deacon.id);
    const subDocId = `${deacon.id}_${currentMonthKey}`;
    const isPaid = !!subscriptions[deacon.id]?.paid;

    try {
      const nowIso = new Date().toISOString();
      await setDoc(doc(db, 'subscriptions', subDocId), {
        deaconId: deacon.id,
        deaconName: deacon.fullName,
        groupId: activeGroupId,
        monthKey: currentMonthKey,
        year: now.getFullYear(),
        month: now.getMonth() + 1,
        amount: subscriptionAmount,
        paid: !isPaid,
        paidAt: !isPaid ? nowIso : null,
        recordedBy: userData?.id,
        recordedByName: userData?.fullName || 'الخادم'
      }, { merge: true });

      if (!isPaid) {
        // Award subscription points — unified deterministic doc id so every
        // page awards/reverts the SAME doc: sub_points_${deaconId}_${monthKey}
        if (subscriptionPoints > 0) {
          await setDoc(doc(db, 'points_log', `sub_points_${deacon.id}_${currentMonthKey}`), {
            deaconId: deacon.id,
            reason: `سداد الاشتراك الشهري (${currentMonthKey})`,
            points: subscriptionPoints,
            date: nowIso,
            addedBy: userData?.id,
            monthKey: currentMonthKey,
            groupId: activeGroupId,
            type: 'subscription_reward'
          } as any);
        }
        await sendSubscriptionNotification(
          deacon.id, currentMonthName, userData?.fullName || 'الخادم',
          subscriptionPoints, subscriptionAmount
        );
        fireConfetti(40, 2500);
        flashSuccess(`تم تسجيل دفع ${subscriptionAmount} ج لـ ${deacon.fullName} (+${subscriptionPoints} نقطة) ✨`);
      } else {
        // Revert subscription points — delete the unified deterministic doc id
        // (sub_points_${deaconId}_${monthKey}); if it doesn't exist, run the
        // query fallback so legacy random-id / `sub_pt_` docs are cleaned too.
        const subPointsDocId = `sub_points_${deacon.id}_${currentMonthKey}`;
        const detSnap = await getDoc(doc(db, 'points_log', subPointsDocId));
        if (detSnap.exists()) {
          await deleteDoc(doc(db, 'points_log', subPointsDocId));
        } else {
          try {
            const qPts = query(
              collection(db, 'points_log'),
              where('deaconId', '==', deacon.id),
              where('monthKey', '==', currentMonthKey),
              where('groupId', '==', activeGroupId)
            );
            const ptsSnap = await getDocs(qPts);
            for (const d of ptsSnap.docs) {
              const data = d.data() as any;
              if (data.type === 'subscription_reward' || (data.reason || '').includes('سداد الاشتراك')) {
                await deleteDoc(doc(db, 'points_log', d.id));
              }
            }
          } catch (e) {
            console.warn('AssistantDashboard: legacy subscription-points cleanup failed:', e);
          }
        }
        flashSuccess(`تم إلغاء سداد اشتراك ${deacon.fullName} وخصم نقاط المكافأة`);
      }
    } catch (err: any) {
      console.error('handleToggleSubPayment failed:', err);
      setErrorMsg('حدث خطأ: ' + (err?.message || 'خطأ غير معروف'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setSubLoadingId(null);
    }
  };

  const handleSendReminderPush = async (deacon: UserData) => {
    if (!deacon.id) return;
    setPushLoadingId(deacon.id);
    try {
      const result = await sendOneSignalPush({
        externalUserIds: [deacon.id],
        title: 'تذكير ودي بدفع الاشتراك الشهري',
        body: `لم يُسجل دفع اشتراك الخورس الشهري (${currentMonthKey}) البالغ ${subscriptionAmount} جنيهاً. برجاء التواصل مع الخادم. شكراً لالتزامكم 🌹`,
        data: { type: 'subscription_reminder', monthKey: currentMonthKey, deaconId: deacon.id, groupId: activeGroupId }
      });
      if (result) {
        flashSuccess(`تم إرسال إشعار تذكير إلى ${deacon.fullName} 📨`);
      } else {
        flashSuccess(`تم تجهيز الإشعار إلى ${deacon.fullName} (قد يصل لاحقاً)`);
      }
    } catch (e: any) {
      console.error('handleSendReminderPush failed:', e);
      setErrorMsg('تعذر إرسال الإشعار: ' + (e?.message || 'خطأ'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setPushLoadingId(null);
    }
  };

  const handleAwardPoints = async (deaconId: string, delta: number) => {
    const deacon = deacons.find(d => d.id === deaconId);
    if (!deacon) return;
    setPointsLoading(true);
    try {
      await addDoc(collection(db, 'points_log'), {
        deaconId,
        reason: delta > 0 ? `مكافأة نقاط من الخادم (+${delta})` : `خصم نقاط من الخادم (${delta})`,
        points: delta,
        date: new Date().toISOString(),
        addedBy: userData?.id,
        monthKey: currentMonthKey,
        groupId: activeGroupId,
        type: 'manual_adjustment'
      } as any);
      if (delta > 0) fireConfetti(20, 1800);
      flashSuccess(`تم ${delta > 0 ? 'إضافة' : 'خصم'} ${Math.abs(delta)} نقطة لـ ${deacon.fullName} ${delta > 0 ? '✨' : ''}`);
      setSelectedDeaconForPoints(null);
    } catch (err: any) {
      console.error('handleAwardPoints failed:', err);
      setErrorMsg('فشل تسجيل النقاط: ' + (err?.message || 'خطأ'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setPointsLoading(false);
    }
  };

  const handleUndoPoint = async (logId: string) => {
    setUndoLoadingId(logId);
    try {
      await deleteDoc(doc(db, 'points_log', logId));
      flashSuccess('تم تراجع عن إدخال النقاط بنجاح');
    } catch (err: any) {
      console.error('handleUndoPoint failed:', err);
      setErrorMsg('تعذر التراجع: ' + (err?.message || 'خطأ'));
      setTimeout(() => setErrorMsg(''), 4000);
    } finally {
      setUndoLoadingId(null);
    }
  };

  // ----------------------- Derived values -----------------------
  const myAssignedDeacons = useMemo(
    () => deacons.filter(d => d.assignedAssistantId === userData?.id),
    [deacons, userData?.id]
  );

  const filteredDeacons = useMemo(() => {
    return deacons.filter(d => {
      if (filterScope === 'my' && d.assignedAssistantId !== userData?.id) return false;
      if (selectedTeamFilter && d.teamId !== selectedTeamFilter) return false;
      if (searchTerm.trim()) {
        const term = searchTerm.toLowerCase();
        const matchName = d.fullName?.toLowerCase().includes(term);
        const matchUser = d.username?.toLowerCase().includes(term);
        const matchPhone = d.ownPhone?.includes(term) || d.parentPhone?.includes(term);
        return matchName || matchUser || matchPhone;
      }
      return true;
    });
  }, [deacons, filterScope, selectedTeamFilter, searchTerm, userData?.id]);

  const presentTodayCount = Object.keys(attendanceMap).length;
  const paidThisMonthCount = Object.values(subscriptions).filter(s => (s as SubscriptionRecord)?.paid).length;
  const totalCollected = paidThisMonthCount * subscriptionAmount;
  const expectedTotal = deacons.length * subscriptionAmount;

  // Per-deacon sparkline (last 4 weeks attendance count).
  const sparklineByDeacon = useMemo(() => {
    const weeks = lastNWeeks(4);
    const map: Record<string, number[]> = {};
    deacons.forEach(d => {
      map[d.id] = weeks.map(w => {
        return allAttendanceRecords.filter(r => {
          if (r.deaconId !== d.id) return false;
          const rd = r.date ? new Date(r.date) : null;
          if (!rd) return false;
          return rd >= w.start && rd <= new Date(w.end.getTime() + 86399999);
        }).length;
      });
    });
    return map;
  }, [deacons, allAttendanceRecords]);

  // Group statistics for stats tab
  const groupStats = useMemo(() => {
    const totalDeacons = deacons.length;
    if (totalDeacons === 0) {
      return {
        attendanceRate: 0,
        subscriptionRate: 0,
        averageXP: 0,
        topByXP: [],
        levelDistribution: [] as { bucket: string; count: number; color: string }[]
      };
    }
    // Attendance rate: present today / total
    const attendanceRate = totalDeacons > 0 ? Math.round((presentTodayCount / totalDeacons) * 100) : 0;
    // Subscription rate
    const subscriptionRate = totalDeacons > 0 ? Math.round((paidThisMonthCount / totalDeacons) * 100) : 0;
    // Average XP — uses cached totalXP from each deacon (or compute from points log if 0)
    const xpValues = deacons.map(d => d.totalXP || 0);
    const averageXP = xpValues.length > 0 ? Math.round(xpValues.reduce((s, v) => s + v, 0) / xpValues.length) : 0;
    // Top 5 by XP
    const topByXP = [...deacons]
      .sort((a, b) => (b.totalXP || 0) - (a.totalXP || 0))
      .slice(0, 5)
      .map(d => ({
        id: d.id, name: d.fullName || 'شماس', xp: d.totalXP || 0,
        levelInfo: computeLevel(d.totalXP || 0)
      }));
    // Level distribution by rank
    const buckets = [
      { bucket: 'برونزي', color: '#CD7F32', ranks: ['bronze'] },
      { bucket: 'فضي',    color: '#C0C0C0', ranks: ['silver'] },
      { bucket: 'ذهبي',  color: '#FFD700', ranks: ['gold'] },
      { bucket: 'بلاتيني', color: '#E5E4E2', ranks: ['platinum'] },
      { bucket: 'ماسي',  color: '#B9F2FF', ranks: ['diamond'] },
    ];
    const levelDistribution = buckets.map(b => {
      const count = deacons.filter(d => {
        const lvl = computeLevel(d.totalXP || 0);
        return b.ranks.includes(lvl.rank);
      }).length;
      return { bucket: b.bucket, count, color: b.color };
    });
    return { attendanceRate, subscriptionRate, averageXP, topByXP, levelDistribution };
  }, [deacons, presentTodayCount, paidThisMonthCount]);

  const teamLookup = (id?: string) => teams.find(t => t.id === id)?.name || '';

  const statsCards = [
    {
      label: 'إجمالي الشمامسة',
      value: deacons.length,
      icon: Users,
      color: 'gold' as const,
      cls: 'badge-gold'
    },
    {
      label: 'الحاضرون اليوم',
      value: presentTodayCount,
      icon: CheckCircle,
      color: 'emerald' as const,
      cls: 'badge-emerald'
    },
    {
      label: 'مدفوع هذا الشهر',
      value: paidThisMonthCount,
      icon: CreditCard,
      color: 'sky' as const,
      cls: 'badge-sky'
    },
    {
      label: 'اختبارات نشطة',
      value: activeQuizzes.length,
      icon: Zap,
      color: 'purple' as const,
      cls: 'badge-glow'
    },
  ];

  // ----------------------- Render -----------------------
  return (
    <div className="max-w-6xl mx-auto p-4 md:p-6 space-y-6 pb-24">
      {/* ------------------------- Header / Hero ------------------------- */}
      <div className="card-premium p-5 md:p-6 animate-fade-in-up">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2 mb-2 flex-wrap">
              <span className="badge-glow">
                <Sparkles className="w-3 h-3" />
                بوابة الخادم
              </span>
              {activeGroup && (
                <span
                  className="px-3 py-1 rounded-full text-xs font-black flex items-center gap-1.5 border"
                  style={{
                    background: `${activeGroup.color || '#8B5CF6'}22`,
                    color: activeGroup.color || '#8B5CF6',
                    borderColor: `${activeGroup.color || '#8B5CF6'}55`
                  }}
                >
                  <Layers className="w-3 h-3" />
                  {activeGroup.name}
                </span>
              )}
              <span className="badge-gold">
                +{subscriptionPoints.toLocaleString('ar-EG')} نقطة عند دفع الاشتراك
              </span>
            </div>
            <h1 className="text-2xl md:text-3xl font-black text-gradient-purple">
              لوحة تحكم الخادم
            </h1>
            <p className="text-xs text-[var(--color-text-muted)] mt-1">
              تسجيل الحضور السريع، تحصيل الاشتراك ({subscriptionAmount} ج)، وإدارة نقاط الخورس.
            </p>
          </div>
        </div>
      </div>

      {/* ------------------------- Top Stats Row ------------------------- */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        {statsCards.map((stat, idx) => {
          const Icon = stat.icon;
          const colorMap: Record<string, string> = {
            gold:    'var(--color-gold)',
            purple:  'var(--color-purple)',
            rose:    'var(--color-rose)',
            emerald: 'var(--color-emerald)',
            sky:     'var(--color-sky)',
          };
          const color = colorMap[stat.color];
          return (
            <div
              key={stat.label}
              className={clsx('card-premium p-4 animate-fade-in-up', `stagger-${Math.min(idx + 1, 6)}`)}
            >
              <div className="flex items-center justify-between mb-2">
                <div
                  className="w-9 h-9 rounded-xl flex items-center justify-center"
                  style={{ background: `${color}22`, color }}
                >
                  <Icon className="w-5 h-5" />
                </div>
                <span className={stat.cls}>live</span>
              </div>
              <div className="text-2xl font-black text-[var(--color-text)]">
                <AnimatedNumber value={stat.value} />
              </div>
              <div className="text-xs text-[var(--color-text-muted)] font-bold mt-0.5">
                {stat.label}
              </div>
            </div>
          );
        })}
      </div>

      {/* ------------------------- Toasts ------------------------- */}
      {successMsg && (
        <div className="fixed top-4 left-1/2 -translate-x-1/2 z-50 glass rounded-2xl px-5 py-3 border-l-4 border-l-[var(--color-emerald)] animate-slide-in-right max-w-[92vw]">
          <p className="text-sm font-bold text-[var(--color-text)]">{successMsg}</p>
        </div>
      )}
      {errorMsg && (
        <div className="fixed top-4 left-1/2 -translate-x-1/2 z-50 glass rounded-2xl px-5 py-3 border-l-4 border-l-[var(--color-rose)] animate-slide-in-right max-w-[92vw]">
          <p className="text-sm font-bold text-[var(--color-text)]">{errorMsg}</p>
        </div>
      )}

      {/* ------------------------- Tab Navigation ------------------------- */}
      <div className="glass rounded-2xl p-1.5 flex gap-1 overflow-x-auto no-scrollbar">
        {TABS.map(tab => {
          const Icon = tab.icon;
          const active = activeTab === tab.key;
          return (
            <button
              key={tab.key}
              onClick={() => setActiveTab(tab.key)}
              className={clsx(
                'flex-1 min-w-[120px] px-3 py-2.5 rounded-xl text-xs font-black flex items-center justify-center gap-1.5 transition-all',
                active ? 'btn-glow' : 'text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-white/5'
              )}
            >
              <Icon className="w-4 h-4" />
              {tab.label}
            </button>
          );
        })}
      </div>

      {/* ===================================================== */}
      {/* ATTENDANCE TAB                                        */}
      {/* ===================================================== */}
      {activeTab === 'attendance' && (
        <div className="space-y-4 animate-fade-in">
          {/* Controls */}
          <div className="card-premium p-4 space-y-3">
            <div className="flex flex-col md:flex-row md:items-center gap-3">
              <div className="flex-1">
                <label className="text-xs text-[var(--color-text-muted)] font-bold block mb-1">النشاط</label>
                <select
                  value={selectedActivity}
                  onChange={(e) => setSelectedActivity(e.target.value)}
                  className="input-premium"
                >
                  <option value="">— اختر النشاط —</option>
                  {activities.map(a => (
                    <option key={a.id} value={a.id}>{a.name} (+{a.defaultPoints} نقطة)</option>
                  ))}
                </select>
              </div>
              <div className="md:w-44">
                <label className="text-xs text-[var(--color-text-muted)] font-bold block mb-1">التاريخ</label>
                <input
                  type="date"
                  value={selectedDate}
                  onChange={(e) => setSelectedDate(e.target.value)}
                  className="input-premium"
                />
              </div>
            </div>

            <div className="flex flex-col sm:flex-row gap-3">
              <div className="flex items-center gap-2 glass-soft rounded-xl p-1">
                <button
                  onClick={() => setFilterScope('all')}
                  className={clsx(
                    'px-3 py-1.5 rounded-lg text-xs font-bold',
                    filterScope === 'all' ? 'btn-glow' : 'text-[var(--color-text-muted)]'
                  )}
                >
                  الكل ({deacons.length})
                </button>
                <button
                  onClick={() => setFilterScope('my')}
                  className={clsx(
                    'px-3 py-1.5 rounded-lg text-xs font-bold',
                    filterScope === 'my' ? 'btn-glow' : 'text-[var(--color-text-muted)]'
                  )}
                >
                  مجموعتي ({myAssignedDeacons.length})
                </button>
              </div>

              <div className="relative flex-1">
                <Search className="w-4 h-4 text-[var(--color-text-subtle)] absolute right-3 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  placeholder="بحث بالاسم أو الهاتف..."
                  value={searchTerm}
                  onChange={(e) => setSearchTerm(e.target.value)}
                  className="input-premium pr-9"
                />
              </div>

              {teams.length > 1 && (
                <div className="flex items-center gap-2">
                  <Filter className="w-4 h-4 text-[var(--color-text-subtle)]" />
                  <select
                    value={selectedTeamFilter}
                    onChange={(e) => setSelectedTeamFilter(e.target.value)}
                    className="input-premium !py-2"
                  >
                    <option value="">كل الفرق</option>
                    {teams.map(t => (
                      <option key={t.id} value={t.id}>{t.name}</option>
                    ))}
                  </select>
                </div>
              )}
            </div>

            {/* Bulk actions */}
            <div className="flex items-center gap-2 flex-wrap">
              <button
                onClick={() => handleBulkAttendance(true)}
                disabled={bulkLoading || !selectedActivity}
                className="btn-emerald px-4 py-2 rounded-lg text-xs flex items-center gap-1.5 disabled:opacity-50"
              >
                {bulkLoading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <CheckCircle className="w-3.5 h-3.5" />}
                تحديد الكل حاضر
              </button>
              <button
                onClick={() => handleBulkAttendance(false)}
                disabled={bulkLoading || !selectedActivity}
                className="px-4 py-2 rounded-lg text-xs font-bold flex items-center gap-1.5 disabled:opacity-50 bg-[rgba(244,63,94,0.15)] text-[var(--color-rose)] border border-[var(--color-rose)]"
              >
                <XCircle className="w-3.5 h-3.5" />
                إلغاء الكل
              </button>
            </div>
          </div>

          {/* Summary bar */}
          <div className="card-premium p-4">
            <div className="flex items-center justify-between mb-2">
              <div className="flex items-center gap-2">
                <TrendingUp className="w-5 h-5 text-[var(--color-emerald)]" />
                <h3 className="font-black text-[var(--color-text)]">ملخص الحضور</h3>
              </div>
              <span className="badge-emerald">
                {presentTodayCount.toLocaleString('ar-EG')} / {filteredDeacons.length.toLocaleString('ar-EG')}
              </span>
            </div>
            <div className="progress-track h-3">
              <div
                className="progress-fill"
                style={{ width: `${filteredDeacons.length > 0 ? (presentTodayCount / filteredDeacons.length) * 100 : 0}%` }}
              />
            </div>
          </div>

          {/* Deacon list */}
          <div className="card-premium p-4">
            <div className="space-y-2">
              {filteredDeacons.map(deacon => {
                const isAttended = !!attendanceMap[deacon.id];
                const isLoading = attendanceLoadingId === deacon.id;
                const spark = sparklineByDeacon[deacon.id] || [0, 0, 0, 0];
                return (
                  <div
                    key={deacon.id}
                    className={clsx(
                      'glass-soft rounded-xl p-3 flex items-center gap-3 transition-all',
                      isAttended && 'border-[var(--color-gold)] bg-[rgba(245,194,66,0.12)]'
                    )}
                  >
                    <button
                      onClick={() => handleToggleAttendance(deacon)}
                      disabled={isLoading || !selectedActivity}
                      className={clsx(
                        'w-10 h-10 rounded-full flex items-center justify-center shrink-0 transition-all disabled:opacity-50',
                        isAttended
                          ? 'bg-[var(--color-rose)] hover:scale-105'
                          : 'bg-[var(--color-gold)] hover:scale-105'
                      )}
                      title={isAttended ? 'اضغط لإلغاء الحضور وخصم النقاط' : 'اضغط لتسجيل الحضور'}
                    >
                      {isLoading ? (
                        <Loader2 className="w-5 h-5 animate-spin text-white" />
                      ) : isAttended ? (
                        <XCircle className="w-5 h-5 text-white" />
                      ) : (
                        <UserCheck className="w-5 h-5 text-[#1a1a1a]" />
                      )}
                    </button>

                    <div className="flex-1 min-w-0">
                      <p className="text-sm font-bold text-[var(--color-text)] truncate">{deacon.fullName}</p>
                      <div className="flex items-center gap-2 mt-0.5">
                        <span className="text-[10px] text-[var(--color-text-subtle)]" dir="ltr">@{deacon.username}</span>
                        {teamLookup(deacon.teamId) && (
                          <span className="text-[10px] px-2 py-0.5 rounded-full bg-[rgba(139,92,246,0.15)] text-[var(--color-purple-soft)] border border-[var(--color-purple)] font-bold">
                            {teamLookup(deacon.teamId)}
                          </span>
                        )}
                        {isAttended && (
                          <span className="badge-gold text-[10px]">حاضر ✓</span>
                        )}
                      </div>
                    </div>

                    {/* Sparkline (last 4 weeks) */}
                    <div className="hidden sm:flex items-end gap-0.5 h-8 shrink-0" title="آخر 4 أسابيع">
                      {spark.map((c, i) => (
                        <div
                          key={i}
                          className="w-1.5 rounded-t"
                          style={{
                            height: `${Math.max(4, Math.min(28, c * 8))}px`,
                            background: c > 0 ? 'var(--color-emerald)' : 'rgba(255,255,255,0.1)'
                          }}
                        />
                      ))}
                    </div>
                  </div>
                );
              })}
              {filteredDeacons.length === 0 && (
                <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                  لا يوجد شمامسة مطابقين لخيارات البحث.
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* ===================================================== */}
      {/* SUBSCRIPTIONS TAB                                     */}
      {/* ===================================================== */}
      {activeTab === 'subscriptions' && (
        <div className="space-y-4 animate-fade-in">
          {/* Summary */}
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <div className="card-premium p-4">
              <p className="text-xs text-[var(--color-text-muted)] font-bold mb-1">مدفوع</p>
              <p className="text-2xl font-black text-gradient-emerald">
                <AnimatedNumber value={paidThisMonthCount} />
              </p>
            </div>
            <div className="card-premium p-4">
              <p className="text-xs text-[var(--color-text-muted)] font-bold mb-1">غير مدفوع</p>
              <p className="text-2xl font-black text-[var(--color-rose)]">
                <AnimatedNumber value={deacons.length - paidThisMonthCount} />
              </p>
            </div>
            <div className="card-premium p-4">
              <p className="text-xs text-[var(--color-text-muted)] font-bold mb-1">المحصّل</p>
              <p className="text-2xl font-black text-gradient-gold">
                <AnimatedNumber value={totalCollected} suffix=" ج" />
              </p>
            </div>
            <div className="card-premium p-4">
              <p className="text-xs text-[var(--color-text-muted)] font-bold mb-1">المتوقع</p>
              <p className="text-2xl font-black text-[var(--color-sky)]">
                <AnimatedNumber value={expectedTotal} suffix=" ج" />
              </p>
            </div>
          </div>

          {/* Deacon subscription list */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <CreditCard className="w-5 h-5 text-[var(--color-gold)]" />
              <h3 className="font-black text-[var(--color-text)]">
                اشتراكات شهر {currentMonthName} ({subscriptionAmount} ج)
              </h3>
            </div>
            <div className="space-y-2">
              {filteredDeacons.map(deacon => {
                const isPaid = !!subscriptions[deacon.id]?.paid;
                const isBusy = subLoadingId === deacon.id;
                const isPushBusy = pushLoadingId === deacon.id;
                return (
                  <div key={deacon.id} className="glass-soft rounded-xl p-3 flex items-center gap-3">
                    <div className="w-10 h-10 rounded-full bg-white/10 flex items-center justify-center text-sm font-bold shrink-0">
                      {deacon.fullName?.charAt(0) || 'ش'}
                    </div>
                    <div className="flex-1 min-w-0">
                      <p className="text-sm font-bold text-[var(--color-text)] truncate">{deacon.fullName}</p>
                      <p className="text-[11px] text-[var(--color-text-subtle)]">
                        {isPaid ? `مدفوع • ${subscriptions[deacon.id]?.paidAt ? new Date(subscriptions[deacon.id].paidAt!).toLocaleDateString('ar-EG') : ''}` : `غير مدفوع • ${subscriptionAmount} ج`}
                      </p>
                    </div>
                    {!isPaid && (
                      <button
                        onClick={() => handleSendReminderPush(deacon)}
                        disabled={isPushBusy}
                        title="إرسال إشعار تذكير"
                        className="px-3 py-2 rounded-lg text-xs font-bold flex items-center gap-1.5 bg-[rgba(14,165,233,0.15)] text-[var(--color-sky)] border border-[var(--color-sky)] disabled:opacity-50"
                      >
                        {isPushBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Send className="w-3.5 h-3.5" />}
                        تذكير
                      </button>
                    )}
                    <button
                      onClick={() => handleToggleSubPayment(deacon)}
                      disabled={isBusy}
                      className={clsx(
                        'px-3 py-2 rounded-lg text-xs font-bold flex items-center gap-1.5 disabled:opacity-50',
                        isPaid
                          ? 'badge-emerald'
                          : 'badge-rose'
                      )}
                    >
                      {isBusy ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : isPaid ? (
                        <>
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          مدفوع
                        </>
                      ) : (
                        <>
                          <CreditCard className="w-3.5 h-3.5" />
                          تسجيل دفع
                        </>
                      )}
                    </button>
                  </div>
                );
              })}
              {filteredDeacons.length === 0 && (
                <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                  لا يوجد شمامسة.
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* ===================================================== */}
      {/* POINTS TAB                                           */}
      {/* ===================================================== */}
      {activeTab === 'points' && (
        <div className="space-y-4 animate-fade-in">
          {/* Keypad */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <Star className="w-5 h-5 text-[var(--color-gold)]" />
              <h3 className="font-black text-[var(--color-text)]">منح نقاط سريع</h3>
            </div>

            {/* Deacon picker */}
            <div className="mb-3">
              <label className="text-xs text-[var(--color-text-muted)] font-bold block mb-1">
                اختر الشماس
              </label>
              <div className="flex flex-wrap gap-2 max-h-32 overflow-y-auto p-2 glass-soft rounded-xl">
                {filteredDeacons.map(d => (
                  <button
                    key={d.id}
                    onClick={() => setSelectedDeaconForPoints(d.id)}
                    className={clsx(
                      'px-3 py-1.5 rounded-lg text-xs font-bold transition-all',
                      selectedDeaconForPoints === d.id
                        ? 'btn-glow scale-105'
                        : 'bg-white/5 text-[var(--color-text-muted)] hover:bg-white/10'
                    )}
                  >
                    {d.fullName}
                  </button>
                ))}
                {filteredDeacons.length === 0 && (
                  <span className="text-xs text-[var(--color-text-muted)] py-2">لا يوجد شمامسة.</span>
                )}
              </div>
            </div>

            {/* Amount buttons */}
            <div>
              <label className="text-xs text-[var(--color-text-muted)] font-bold block mb-2">
                {selectedDeaconForPoints ? 'اختر المقدار' : 'اختر شماساً أولاً'}
              </label>
              <div className="grid grid-cols-3 md:grid-cols-6 gap-2">
                {[5, 10, 25].map(amt => (
                  <button
                    key={`plus-${amt}`}
                    onClick={() => selectedDeaconForPoints && handleAwardPoints(selectedDeaconForPoints, amt)}
                    disabled={!selectedDeaconForPoints || pointsLoading}
                    className="btn-emerald py-2 rounded-lg text-sm font-black flex items-center justify-center gap-1 disabled:opacity-40"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    {amt}
                  </button>
                ))}
                {[5, 10, 25].map(amt => (
                  <button
                    key={`minus-${amt}`}
                    onClick={() => selectedDeaconForPoints && handleAwardPoints(selectedDeaconForPoints, -amt)}
                    disabled={!selectedDeaconForPoints || pointsLoading}
                    className="px-3 py-2 rounded-lg text-sm font-black flex items-center justify-center gap-1 bg-[rgba(244,63,94,0.15)] text-[var(--color-rose)] border border-[var(--color-rose)] disabled:opacity-40"
                  >
                    <Minus className="w-3.5 h-3.5" />
                    {amt}
                  </button>
                ))}
              </div>
              {pointsLoading && (
                <p className="text-xs text-[var(--color-text-muted)] mt-2 flex items-center gap-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  جاري تسجيل النقاط...
                </p>
              )}
            </div>
          </div>

          {/* Recent points log */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <Clock className="w-5 h-5 text-[var(--color-purple)]" />
              <h3 className="font-black text-[var(--color-text)]">آخر النقاط بالخورس (20)</h3>
            </div>
            {recentPointsLog.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                لا توجد سجلات نقاط بعد لهذا الخورس.
              </div>
            ) : (
              <div className="space-y-2">
                {recentPointsLog.map(log => {
                  const positive = log.points > 0;
                  const isUndoing = undoLoadingId === log.id;
                  const deaconName = deacons.find(d => d.id === log.deaconId)?.fullName || log.deaconId;
                  return (
                    <div key={log.id} className="glass-soft rounded-xl p-3 flex items-center gap-3">
                      <div className={clsx('w-8 h-8 rounded-full flex items-center justify-center shrink-0',
                        positive ? 'bg-[rgba(16,185,129,0.2)] text-[var(--color-emerald)]' : 'bg-[rgba(244,63,94,0.2)] text-[var(--color-rose)]')}>
                        {positive ? <Plus className="w-4 h-4" /> : <Minus className="w-4 h-4" />}
                      </div>
                      <div className="flex-1 min-w-0">
                        <p className="text-sm font-bold text-[var(--color-text)] truncate">
                          {deaconName} — {log.reason}
                        </p>
                        <p className="text-[11px] text-[var(--color-text-subtle)]">
                          {new Date(log.date).toLocaleDateString('ar-EG', { day: 'numeric', month: 'short', year: 'numeric' })}
                          {log.addedBy ? ` • بواسطة ${log.addedBy}` : ''}
                        </p>
                      </div>
                      <span className={clsx('px-2.5 py-1 rounded-full text-xs font-black', positive ? 'badge-emerald' : 'badge-rose')}>
                        {positive ? '+' : ''}{log.points.toLocaleString('ar-EG')}
                      </span>
                      <button
                        onClick={() => log.id && handleUndoPoint(log.id)}
                        disabled={isUndoing}
                        title="تراجع"
                        className="w-8 h-8 rounded-lg bg-white/5 hover:bg-[rgba(244,63,94,0.2)] text-[var(--color-text-muted)] hover:text-[var(--color-rose)] flex items-center justify-center disabled:opacity-50"
                      >
                        {isUndoing ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Undo2 className="w-3.5 h-3.5" />}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ===================================================== */}
      {/* STATS TAB                                            */}
      {/* ===================================================== */}
      {activeTab === 'stats' && (
        <div className="space-y-4 animate-fade-in">
          {/* Rates row */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="card-premium p-4">
              <div className="flex items-center justify-between mb-2">
                <span className="text-xs text-[var(--color-text-muted)] font-bold">معدل الحضور اليوم</span>
                <TrendingUp className="w-4 h-4 text-[var(--color-emerald)]" />
              </div>
              <p className="text-3xl font-black text-gradient-emerald">
                <AnimatedNumber value={groupStats.attendanceRate} suffix="%" />
              </p>
              <div className="progress-track mt-2 h-2">
                <div className="progress-fill" style={{ width: `${groupStats.attendanceRate}%` }} />
              </div>
            </div>
            <div className="card-premium p-4">
              <div className="flex items-center justify-between mb-2">
                <span className="text-xs text-[var(--color-text-muted)] font-bold">معدل تحصيل الاشتراك</span>
                <CreditCard className="w-4 h-4 text-[var(--color-sky)]" />
              </div>
              <p className="text-3xl font-black text-gradient-gold">
                <AnimatedNumber value={groupStats.subscriptionRate} suffix="%" />
              </p>
              <div className="progress-track mt-2 h-2">
                <div className="progress-fill-gold" style={{ width: `${groupStats.subscriptionRate}%` }} />
              </div>
            </div>
            <div className="card-premium p-4">
              <div className="flex items-center justify-between mb-2">
                <span className="text-xs text-[var(--color-text-muted)] font-bold">متوسط XP للخورس</span>
                <Sparkles className="w-4 h-4 text-[var(--color-purple)]" />
              </div>
              <p className="text-3xl font-black text-gradient-purple">
                <AnimatedNumber value={groupStats.averageXP} suffix=" XP" />
              </p>
            </div>
          </div>

          {/* Top 5 by XP */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <Crown className="w-5 h-5 text-[var(--color-gold)]" />
              <h3 className="font-black text-[var(--color-text)]">أعلى 5 شمامسة (XP)</h3>
            </div>
            {groupStats.topByXP.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">لا يوجد شمامسة.</div>
            ) : (
              <div className="space-y-2">
                {groupStats.topByXP.map((entry, idx) => {
                  const rank = idx + 1;
                  return (
                    <div key={entry.id} className="glass-soft rounded-xl p-3 flex items-center gap-3">
                      <div className="w-9 h-9 rounded-full flex items-center justify-center font-black text-sm shrink-0"
                        style={{
                          background: rank === 1 ? 'linear-gradient(135deg, #FFD700, #C99526)'
                                   : rank === 2 ? 'linear-gradient(135deg, #E5E4E2, #A8A8A8)'
                                   : rank === 3 ? 'linear-gradient(135deg, #CD7F32, #8B4513)'
                                   : 'rgba(255,255,255,0.08)',
                          color: rank <= 3 ? '#1a1a1a' : 'var(--color-text)'
                        }}
                      >
                        {rank === 1 ? <Crown className="w-4 h-4" /> : rank.toLocaleString('ar-EG')}
                      </div>
                      <div className="flex-1 min-w-0">
                        <p className="text-sm font-bold text-[var(--color-text)] truncate">{entry.name}</p>
                        <p className="text-[11px] text-[var(--color-text-subtle)]">
                          {entry.levelInfo.level.icon} {entry.levelInfo.level.title}
                        </p>
                      </div>
                      <span className="text-sm font-black text-gradient-gold shrink-0">
                        {entry.xp.toLocaleString('ar-EG')} XP
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Level distribution mini bar chart */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <BarChart3 className="w-5 h-5 text-[var(--color-sky)]" />
              <h3 className="font-black text-[var(--color-text)]">توزيع المستويات</h3>
            </div>
            <div className="space-y-2">
              {groupStats.levelDistribution.map(bucket => {
                const maxCount = Math.max(1, ...groupStats.levelDistribution.map(b => b.count));
                return (
                  <div key={bucket.bucket} className="flex items-center gap-3">
                    <span className="text-xs font-bold text-[var(--color-text-muted)] w-16 shrink-0">
                      {bucket.bucket}
                    </span>
                    <div className="flex-1 h-6 rounded-lg bg-white/5 overflow-hidden">
                      <div
                        className="h-full rounded-lg flex items-center justify-end px-2"
                        style={{
                          width: `${Math.max(8, (bucket.count / maxCount) * 100)}%`,
                          background: `linear-gradient(90deg, ${bucket.color}66, ${bucket.color})`,
                          boxShadow: `0 0 10px ${bucket.color}55`
                        }}
                      >
                        <span className="text-xs font-black text-[#1a1a1a]">{bucket.count.toLocaleString('ar-EG')}</span>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {/* ===================================================== */}
      {/* FLOATING QUICK ACTIONS PANEL                         */}
      {/* ===================================================== */}
      <div className="fixed bottom-6 right-6 z-40 flex flex-col gap-2">
        <button
          onClick={() => navigate('/admin/users')}
          className="btn-glow px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 shadow-lg animate-fade-in-up"
          title="إضافة شماس"
        >
          <Plus className="w-4 h-4" />
          <span className="hidden sm:inline">إضافة شماس</span>
        </button>
        <button
          onClick={() => navigate('/admin/notifications')}
          className="btn-gold px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 shadow-lg animate-fade-in-up stagger-2"
          title="إرسال إشعار"
        >
          <MessageCircle className="w-4 h-4" />
          <span className="hidden sm:inline">إرسال إشعار</span>
        </button>
        <button
          onClick={() => navigate('/admin/chorus')}
          className="btn-emerald px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 shadow-lg animate-fade-in-up stagger-3"
          title="إدارة الخورس"
        >
          <Layers className="w-4 h-4" />
          <span className="hidden sm:inline">إدارة الخورس</span>
        </button>
      </div>
    </div>
  );
};
