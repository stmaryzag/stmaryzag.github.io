// ============================================================================
// ChorusAdminDashboard — Premium dashboard for the `chorus_admin` role.
// They have admin-like powers but only over their assigned chorus.
// ============================================================================
import React, { useState, useEffect, useMemo, useRef } from 'react';
import { useSearchParams, useNavigate } from 'react-router-dom';
import {
  collection, query, where, onSnapshot, getDocs, doc,
  updateDoc, addDoc, setDoc, deleteDoc,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import { computeLevel, fireConfetti, computeTotalXP, BADGES } from '../../lib/gamification';
import { resolveEffectiveGroupId } from '../../lib/groups';
import { createAuthUser } from '../../lib/adminAuth';
import { sendOneSignalPush } from '../../utils/onesignal';
import {
  UserData, ChorusGroup, SubscriptionRecord, StudyMaterial,
  Quiz, QuizSubmission, ActivityType, PointLog,
} from '../../types';
import {
  Users, UserCheck, ShieldCheck, Trophy, CreditCard, BookOpen, Award,
  Bell, Search, Plus, Phone, Calendar, CheckCircle2, XCircle, Clock,
  ChevronDown, Filter, Sparkles, MessageCircle, ExternalLink, Layers,
  Send, AlertCircle, Edit3, ArrowUpDown, FileSpreadsheet, Loader2, Star,
  Check, RefreshCw, Crown, FileQuestion, Zap, X,
} from 'lucide-react';
import clsx from 'clsx';

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/** Generate a readable temporary password (excludes 0/O/1/l). */
const generatePassword = (length = 8): string => {
  const chars = 'ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789';
  let p = '';
  for (let i = 0; i < length; i++) p += chars[Math.floor(Math.random() * chars.length)];
  return p;
};

/** Hook that animates a number from its previous value to `target`. */
const useCountUp = (target: number, durationMs = 900): number => {
  const [value, setValue] = useState(target);
  const prevRef = useRef(target);

  useEffect(() => {
    const from = prevRef.current;
    if (from === target) {
      setValue(target);
      return;
    }
    const start = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const elapsed = now - start;
      const t = Math.min(1, elapsed / durationMs);
      const eased = 1 - Math.pow(1 - t, 3);
      setValue(Math.round(from + (target - from) * eased));
      if (t < 1) {
        raf = requestAnimationFrame(tick);
      } else {
        prevRef.current = target;
      }
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [target, durationMs]);

  return value;
};

/** Tiny inline sparkline using divs — no external chart lib needed. */
const MiniSparkline: React.FC<{ data: number[]; color?: string }> = ({
  data,
  color = '#10B981',
}) => {
  const max = Math.max(...data, 1);
  return (
    <div className="flex items-end gap-[2px] h-6" aria-hidden>
      {data.length === 0 ? (
        <span className="text-[10px] text-slate-500">—</span>
      ) : (
        data.map((v, i) => (
          <div
            key={i}
            className="w-[3px] rounded-sm transition-all"
            style={{
              height: `${Math.max(8, (v / max) * 100)}%`,
              background: color,
              opacity: 0.4 + (i / Math.max(data.length - 1, 1)) * 0.6,
            }}
          />
        ))
      )}
    </div>
  );
};

type TabKey =
  | 'deacons' | 'attendance' | 'subscriptions' | 'servants'
  | 'study' | 'quizzes' | 'leaderboard' | 'broadcast';

const TABS: Array<{ key: TabKey; label: string; icon: React.ComponentType<{ className?: string }> }> = [
  { key: 'deacons',       label: 'الشمامسة',     icon: Users },
  { key: 'attendance',    label: 'الحضور',         icon: UserCheck },
  { key: 'subscriptions', label: 'الاشتراكات',     icon: CreditCard },
  { key: 'servants',      label: 'الخدام',         icon: ShieldCheck },
  { key: 'study',         label: 'المواد الدراسية', icon: BookOpen },
  { key: 'quizzes',       label: 'الاختبارات',     icon: FileQuestion },
  { key: 'leaderboard',   label: 'المتصدرون',      icon: Trophy },
  { key: 'broadcast',     label: 'بث إشعار',       icon: Send },
];

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------
export const ChorusAdminDashboard: React.FC<{ forcedGroupId?: string }> = ({ forcedGroupId }) => {
  const { userData } = useAuth();
  const { activeGroupId, activeGroup, switchGroup } = useGroup();
  const [searchParams] = useSearchParams();
  const navigate = useNavigate();

  // query param ?groupId=... overrides everything; forcedGroupId is the next priority.
  const queryGroupId = searchParams.get('groupId') || forcedGroupId;
  const selectedChorusId = queryGroupId || activeGroupId;

  // -------------------------------------------------------------------
  // State
  // -------------------------------------------------------------------
  const [allChoruses, setAllChoruses] = useState<ChorusGroup[]>([]);
  const [chorusesBootstrapped, setChorusesBootstrapped] = useState(false);

  const [deacons, setDeacons] = useState<UserData[]>([]);
  const [servants, setServants] = useState<UserData[]>([]);
  // Parents of this chorus's deacons — used for the broadcast audience options.
  const [parents, setParents] = useState<UserData[]>([]);
  const [activities, setActivities] = useState<ActivityType[]>([]);
  const [subscriptions, setSubscriptions] = useState<Record<string, SubscriptionRecord>>({});
  const [studyMaterials, setStudyMaterials] = useState<StudyMaterial[]>([]);
  const [quizzes, setQuizzes] = useState<Quiz[]>([]);
  const [submissions, setSubmissions] = useState<QuizSubmission[]>([]);
  const [attendanceMap, setAttendanceMap] = useState<Record<string, boolean>>({});
  const [todayAttendanceCount, setTodayAttendanceCount] = useState(0);
  const [pointsLog, setPointsLog] = useState<PointLog[]>([]);
  const [recentActivityByDeacon, setRecentActivityByDeacon] = useState<Record<string, PointLog[]>>({});

  // UI
  const [activeTab, setActiveTab] = useState<TabKey>('deacons');
  const [loading, setLoading] = useState(true);
  const [searchTerm, setSearchTerm] = useState('');
  const [selectedActivityId, setSelectedActivityId] = useState('');
  const [selectedDate, setSelectedDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [actionLoadingId, setActionLoadingId] = useState<string | null>(null);
  const [expandedDeaconId, setExpandedDeaconId] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  // Modal state
  const [showAddDeaconModal, setShowAddDeaconModal] = useState(false);
  const [creatingDeacon, setCreatingDeacon] = useState(false);
  const [newDeaconData, setNewDeaconData] = useState({
    fullName: '',
    username: '',
    password: '',
    ownPhone: '',
    parentPhone: '',
    grade: '',
  });

  // Broadcast
  const [broadcastTitle, setBroadcastTitle] = useState('');
  const [broadcastMessage, setBroadcastMessage] = useState('');
  const [broadcastAudience, setBroadcastAudience] = useState<'all' | 'deacons' | 'parents'>('deacons');
  const [sendingBroadcast, setSendingBroadcast] = useState(false);

  // Add servant (assign existing user as servant to this chorus)
  const [showAddServantInput, setShowAddServantInput] = useState(false);
  const [servantSearchTerm, setServantSearchTerm] = useState('');
  const [servantSearchResults, setServantSearchResults] = useState<UserData[]>([]);
  const [servantSearching, setServantSearching] = useState(false);

  // Date helpers
  const now = new Date();
  const todayDateStr = now.toISOString().slice(0, 10);
  const currentMonthKey = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;

  // The selected chorus document (with fallback to a synthetic one so the UI
  // never has a null reference).
  const currentChorus: ChorusGroup = useMemo(() => {
    const found = allChoruses.find(c => c.id === selectedChorusId || c.code === selectedChorusId);
    if (found) return found;
    return {
      id: selectedChorusId || 'main',
      name: activeGroup?.name || 'الخورس الحالي',
      active: true,
      createdAt: new Date().toISOString(),
      color: '#4F46E5',
      icon: '🕊️',
    };
  }, [allChoruses, selectedChorusId, activeGroup]);

  // -------------------------------------------------------------------
  // Live chorus list — read ONLY from the single `groups` collection.
  // (The legacy `chorus_groups` mirror is retired/read-only. Seeding of the
  // default choruses is centralized in GroupContext on admin/assistant login
  // plus a button in إدارة المجاميع — no auto-seed happens here.)
  // -------------------------------------------------------------------
  useEffect(() => {
    const unsub = onSnapshot(
      collection(db, 'groups'),
      (snap) => {
        const list = snap.docs
          .map(d => ({ id: d.id, ...(d.data() as Omit<ChorusGroup, 'id'>) }))
          .sort((a, b) => (a.order ?? 99) - (b.order ?? 99));
        setAllChoruses(list);
        setChorusesBootstrapped(true);
      },
      (err) => {
        console.error('groups subscription error:', err);
        setChorusesBootstrapped(true);
      },
    );
    return () => unsub();
  }, []);

  // Ensure the active group is valid for this user (only when no forced group).
  useEffect(() => {
    if (queryGroupId || !chorusesBootstrapped || !userData || allChoruses.length === 0) return;

    const isActiveValid = allChoruses.some(c => c.id === activeGroupId || c.code === activeGroupId);
    if (isActiveValid) return;

    // Pick a default: assignedGroupIds[0] -> groupId -> first chorus.
    const firstAssigned = userData.assignedGroupIds?.[0];
    const target =
      (firstAssigned && allChoruses.find(c => c.id === firstAssigned || c.code === firstAssigned)) ||
      (userData.groupId && allChoruses.find(c => c.id === userData.groupId || c.code === userData.groupId)) ||
      allChoruses[0];

    if (target) switchGroup(target.id);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [queryGroupId, chorusesBootstrapped, userData, allChoruses, activeGroupId]);

  // -------------------------------------------------------------------
  // Fetch all data for the selected chorus (live subscriptions)
  // -------------------------------------------------------------------
  useEffect(() => {
    if (!selectedChorusId) return;
    setLoading(true);
    const chorusId = selectedChorusId;

    // 1) Deacons belonging to this chorus
    const qDeacons = query(
      collection(db, 'users'),
      where('groupId', '==', chorusId),
      where('role', '==', 'deacon'),
    );
    const unsubDeacons = onSnapshot(qDeacons, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as UserData);
      setDeacons(list);
      setLoading(false);
    }, (err) => {
      console.error('deacons subscription error:', err);
      setErrorMsg('تعذّر تحميل قائمة الشمامسة لهذا الخورس.');
      setLoading(false);
    });

    // 2) Servants (assistants + chorus_admins) assigned to this chorus.
    //    We can't query "OR" in Firestore directly, so fetch all assistants
    //    and chorus_admins (small set) then filter client-side.
    const qServants = query(
      collection(db, 'users'),
      where('role', 'in', ['assistant', 'chorus_admin']),
    );
    const unsubServants = onSnapshot(qServants, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as UserData);
      const filtered = list.filter(u =>
        u.groupId === chorusId ||
        u.assignedGroupIds?.includes(chorusId) ||
        u.adminOfGroupIds?.includes(chorusId) ||
        currentChorus.servantIds?.includes(u.id) ||
        currentChorus.adminIds?.includes(u.id),
      );
      setServants(filtered);
    }, (err) => {
      console.error('servants subscription error:', err);
    });

    // 3) Activities for this chorus (active only)
    const qActivities = query(
      collection(db, 'activity_types'),
      where('active', '==', true),
      where('groupId', '==', chorusId),
    );
    const unsubActivities = onSnapshot(qActivities, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as ActivityType);
      setActivities(list);
      setSelectedActivityId(prev => {
        if (prev && list.find(a => a.id === prev)) return prev;
        const sundayLiturgy = list.find(a => (a.name || '').includes('قداس الأحد'));
        return (sundayLiturgy || list[0])?.id || '';
      });
    }, (err) => {
      console.error('activities subscription error:', err);
    });

    // 4) Subscriptions for the current month in this chorus
    const qSubs = query(
      collection(db, 'subscriptions'),
      where('monthKey', '==', currentMonthKey),
      where('groupId', '==', chorusId),
    );
    const unsubSubs = onSnapshot(qSubs, (snap) => {
      const map: Record<string, SubscriptionRecord> = {};
      snap.docs.forEach(d => {
        const data = d.data() as SubscriptionRecord;
        map[data.deaconId] = { ...data, id: d.id };
      });
      setSubscriptions(map);
    }, (err) => {
      console.error('subscriptions subscription error:', err);
    });

    // 5) Study materials for this chorus (filtered client-side to include "all")
    const qMaterials = query(collection(db, 'study_materials'));
    const unsubMaterials = onSnapshot(qMaterials, (snap) => {
      const list = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as StudyMaterial)
        .filter(m => m.groupId === 'all' || m.groupId === chorusId);
      setStudyMaterials(list);
    }, (err) => {
      console.error('study_materials subscription error:', err);
    });

    // 6) Quizzes for this chorus (filtered client-side to include "all")
    const qQuizzes = query(collection(db, 'quizzes'));
    const unsubQuizzes = onSnapshot(qQuizzes, (snap) => {
      const list = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as Quiz)
        .filter(q => q.groupId === 'all' || q.groupId === chorusId);
      setQuizzes(list);
    }, (err) => {
      console.error('quizzes subscription error:', err);
    });

    // 7) Quiz submissions for this chorus
    const qSubmissions = query(
      collection(db, 'quiz_submissions'),
      where('groupId', '==', chorusId),
    );
    const unsubSubs2 = onSnapshot(qSubmissions, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as QuizSubmission);
      setSubmissions(list);
    }, (err) => {
      console.error('quiz_submissions subscription error:', err);
      setSubmissions([]);
    });

    // 8) Points log for this chorus (used for total XP + month points + sparkline data)
    const qPoints = query(
      collection(db, 'points_log'),
      where('groupId', '==', chorusId),
    );
    const unsubPoints = onSnapshot(qPoints, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as PointLog);
      setPointsLog(list);

      // Group by deacon (most-recent first) — capped to last 10 per deacon.
      const byDeacon: Record<string, PointLog[]> = {};
      list.forEach(p => {
        if (!p.deaconId) return;
        if (!byDeacon[p.deaconId]) byDeacon[p.deaconId] = [];
        byDeacon[p.deaconId].push(p);
      });
      Object.keys(byDeacon).forEach(dId => {
        byDeacon[dId].sort((a, b) => (b.date || '').localeCompare(a.date || ''));
        byDeacon[dId] = byDeacon[dId].slice(0, 5);
      });
      setRecentActivityByDeacon(byDeacon);
    }, (err) => {
      console.error('points_log subscription error:', err);
      setPointsLog([]);
    });

    return () => {
      unsubDeacons();
      unsubServants();
      unsubActivities();
      unsubSubs();
      unsubMaterials();
      unsubQuizzes();
      unsubSubs2();
      unsubPoints();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedChorusId, currentMonthKey]);

  // -------------------------------------------------------------------
  // Parents linked to this chorus's deacons — used by the broadcast audience
  // options (أولياء الأمور / الجميع). Linkage: role 'parent' users whose
  // parentOfDeaconId points at a deacon of this chorus (legacy fallback:
  // username p_<deaconUsername>, same resolution ParentDashboard uses).
  // -------------------------------------------------------------------
  useEffect(() => {
    const qParents = query(collection(db, 'users'), where('role', '==', 'parent'));
    const unsubParents = onSnapshot(qParents, (snap) => {
      setParents(snap.docs.map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as UserData));
    }, (err) => {
      console.error('parents subscription error:', err);
    });
    return () => unsubParents();
  }, []);

  const linkedParents = useMemo(() => {
    const deaconIds = new Set(deacons.map(d => d.id));
    const deaconUsernames = new Set(deacons.map(d => d.username).filter(Boolean));
    return parents.filter(p =>
      (p.parentOfDeaconId && deaconIds.has(p.parentOfDeaconId)) ||
      (p.username && deaconUsernames.has(String(p.username).replace(/^p_/, ''))),
    );
  }, [parents, deacons]);

  // -------------------------------------------------------------------
  // Today's attendance for the selected activity (chorus-scoped)
  // -------------------------------------------------------------------
  useEffect(() => {
    if (!selectedActivityId || !selectedChorusId || !selectedDate) return;
    let cancelled = false;

    const fetchAttendance = async () => {
      try {
        const q = query(
          collection(db, 'attendance_records'),
          where('activityTypeId', '==', selectedActivityId),
          where('groupId', '==', selectedChorusId),
        );
        const snap = await getDocs(q);
        if (cancelled) return;
        const map: Record<string, boolean> = {};
        let count = 0;
        snap.docs.forEach(d => {
          const data = d.data() as { date?: string; deaconId?: string };
          if (data.date && data.date.startsWith(selectedDate)) {
            map[data.deaconId || ''] = true;
            count += 1;
          }
        });
        setAttendanceMap(map);
        setTodayAttendanceCount(count);
      } catch (err) {
        console.error('Failed to load attendance:', err);
      }
    };
    fetchAttendance();
    return () => { cancelled = true; };
  }, [selectedActivityId, selectedChorusId, selectedDate]);

  // -------------------------------------------------------------------
  // Derived: per-deacon points + level lookups
  // -------------------------------------------------------------------
  const totalPointsMap = useMemo(() => {
    const map: Record<string, number> = {};
    pointsLog.forEach(p => {
      if (!p.deaconId) return;
      const pts = Number(p.points) || 0;
      map[p.deaconId] = (map[p.deaconId] || 0) + pts;
    });
    return map;
  }, [pointsLog]);

  const monthPointsMap = useMemo(() => {
    const map: Record<string, number> = {};
    pointsLog.forEach(p => {
      if (!p.deaconId || p.monthKey !== currentMonthKey) return;
      const pts = Number(p.points) || 0;
      map[p.deaconId] = (map[p.deaconId] || 0) + pts;
    });
    return map;
  }, [pointsLog, currentMonthKey]);

  // 7-day mini sparkline data per deacon — last 7 days of total points awarded.
  const sparklineMap = useMemo(() => {
    const map: Record<string, number[]> = {};
    const days: string[] = [];
    for (let i = 6; i >= 0; i--) {
      const d = new Date();
      d.setDate(d.getDate() - i);
      days.push(d.toISOString().slice(0, 10));
    }
    pointsLog.forEach(p => {
      if (!p.deaconId || !p.date) return;
      const dayKey = p.date.slice(0, 10);
      const idx = days.indexOf(dayKey);
      if (idx < 0) return;
      if (!map[p.deaconId]) map[p.deaconId] = new Array(7).fill(0);
      map[p.deaconId][idx] += Math.max(0, Number(p.points) || 0);
    });
    return map;
  }, [pointsLog]);

  const filteredDeacons = useMemo(() => {
    const term = searchTerm.trim().toLowerCase();
    if (!term) return deacons;
    return deacons.filter(d =>
      d.fullName?.toLowerCase().includes(term) ||
      d.username?.toLowerCase().includes(term) ||
      d.ownPhone?.includes(term) ||
      d.parentPhone?.includes(term),
    );
  }, [deacons, searchTerm]);

  const rankedDeacons = useMemo(() => {
    return [...deacons]
      .map(d => ({
        deacon: d,
        totalXP: totalPointsMap[d.id] || d.totalXP || 0,
        monthPoints: monthPointsMap[d.id] || 0,
      }))
      .sort((a, b) => b.totalXP - a.totalXP || b.monthPoints - a.monthPoints);
  }, [deacons, totalPointsMap, monthPointsMap]);

  const paidCount = useMemo(
    () => deacons.filter(d => subscriptions[d.id]?.paid).length,
    [deacons, subscriptions],
  );
  const unpaidCount = Math.max(0, deacons.length - paidCount);
  const collectedAmount = paidCount * (currentChorus.settings?.monthlySubscriptionAmount ?? 30);
  const activeQuizzesCount = useMemo(
    () => quizzes.filter(q => q.active !== false).length,
    [quizzes],
  );

  // Per-quiz submission count
  const submissionsByQuiz = useMemo(() => {
    const map: Record<string, QuizSubmission[]> = {};
    submissions.forEach(s => {
      if (!map[s.quizId]) map[s.quizId] = [];
      map[s.quizId].push(s);
    });
    return map;
  }, [submissions]);

  // -------------------------------------------------------------------
  // Handlers
  // -------------------------------------------------------------------
  const handleToggleAttendance = async (deacon: UserData) => {
    if (!selectedActivityId) {
      setErrorMsg('يرجى اختيار النشاط أولاً.');
      return;
    }
    setActionLoadingId(deacon.id);
    const isAttended = !!attendanceMap[deacon.id];
    const activity = activities.find(a => a.id === selectedActivityId);
    const points = activity?.defaultPoints || 0;

    try {
      if (!isAttended) {
        const recordDate = `${selectedDate}T${new Date().toTimeString().slice(0, 8)}Z`;
        const monthKey = selectedDate.slice(0, 7);
        const uniqueRecordId = `${deacon.id}_${selectedActivityId}_${selectedDate}`;

        await setDoc(doc(db, 'attendance_records', uniqueRecordId), {
          deaconId: deacon.id,
          deaconName: deacon.fullName,
          activityId: selectedActivityId,
          activityTypeId: selectedActivityId,
          activityName: activity?.name || 'نشاط',
          date: recordDate,
          monthKey,
          recordedBy: userData?.id,
          recordedByName: userData?.fullName || 'أدمن الخورس',
          groupId: selectedChorusId,
          createdAt: new Date().toISOString(),
        });

        const uniquePointsId = `att_pt_${deacon.id}_${selectedActivityId}_${selectedDate}`;
        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: deacon.id,
          activityTypeId: selectedActivityId,
          reason: `حضور: ${activity?.name || 'نشاط'}`,
          points,
          date: recordDate,
          addedBy: userData?.id,
          monthKey,
          groupId: selectedChorusId,
        });

        setAttendanceMap(prev => ({ ...prev, [deacon.id]: true }));
        setTodayAttendanceCount(prev => prev + 1);
        setSuccessMsg(`تم تسجيل حضور ${deacon.fullName} (+${points} نقطة) ✅`);
      } else {
        const uniqueRecordId = `${deacon.id}_${selectedActivityId}_${selectedDate}`;
        const uniquePointsId = `att_pt_${deacon.id}_${selectedActivityId}_${selectedDate}`;
        // Errors propagate to the outer try/catch so failures are surfaced.
        await deleteDoc(doc(db, 'attendance_records', uniqueRecordId));
        await deleteDoc(doc(db, 'points_log', uniquePointsId));

        // Cleanup any legacy (random-id) duplicates
        const qAtt = query(
          collection(db, 'attendance_records'),
          where('deaconId', '==', deacon.id),
          where('activityTypeId', '==', selectedActivityId),
        );
        const attSnap = await getDocs(qAtt);
        for (const d of attSnap.docs) {
          const data = d.data() as { date?: string };
          if (data.date && data.date.startsWith(selectedDate) && d.id !== uniqueRecordId) {
            await deleteDoc(doc(db, 'attendance_records', d.id));
          }
        }

        setAttendanceMap(prev => {
          const next = { ...prev };
          delete next[deacon.id];
          return next;
        });
        setTodayAttendanceCount(prev => Math.max(0, prev - 1));
        setSuccessMsg(`تم إلغاء تحضير ${deacon.fullName}`);
      }
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err) {
      console.error(err);
      setErrorMsg('حدث خطأ أثناء تعديل الحضور. حاول مرة أخرى.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleMarkAll = async () => {
    if (!selectedActivityId) {
      setErrorMsg('يرجى اختيار النشاط أولاً.');
      return;
    }
    const activity = activities.find(a => a.id === selectedActivityId);
    const unrecorded = filteredDeacons.filter(d => !attendanceMap[d.id]);
    if (unrecorded.length === 0) {
      setSuccessMsg('جميع الشمامسة مسجّلون بالفعل.');
      setTimeout(() => setSuccessMsg(''), 2000);
      return;
    }
    setActionLoadingId('bulk');
    try {
      const recordDate = `${selectedDate}T${new Date().toTimeString().slice(0, 8)}Z`;
      const monthKey = selectedDate.slice(0, 7);
      for (const d of unrecorded) {
        const uniqueRecordId = `${d.id}_${selectedActivityId}_${selectedDate}`;
        const uniquePointsId = `att_pt_${d.id}_${selectedActivityId}_${selectedDate}`;
        await setDoc(doc(db, 'attendance_records', uniqueRecordId), {
          deaconId: d.id,
          deaconName: d.fullName,
          activityId: selectedActivityId,
          activityTypeId: selectedActivityId,
          activityName: activity?.name || 'نشاط',
          date: recordDate,
          monthKey,
          recordedBy: userData?.id,
          recordedByName: userData?.fullName || 'أدمن الخورس',
          groupId: selectedChorusId,
          createdAt: new Date().toISOString(),
        });
        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: d.id,
          activityTypeId: selectedActivityId,
          reason: `حضور جماعي: ${activity?.name || 'نشاط'}`,
          points: activity?.defaultPoints || 0,
          date: recordDate,
          addedBy: userData?.id,
          monthKey,
          groupId: selectedChorusId,
        });
      }
      setAttendanceMap(prev => {
        const next = { ...prev };
        unrecorded.forEach(d => { next[d.id] = true; });
        return next;
      });
      setTodayAttendanceCount(prev => prev + unrecorded.length);
      setSuccessMsg(`تم تسجيل الحضور الجماعي لـ ${unrecorded.length} شماس 🎉`);
      setTimeout(() => setSuccessMsg(''), 3500);
    } catch (err) {
      console.error(err);
      setErrorMsg('حدث خطأ أثناء التسجيل الجماعي.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleUnmarkAll = async () => {
    if (!selectedActivityId) return;
    const recorded = filteredDeacons.filter(d => attendanceMap[d.id]);
    if (recorded.length === 0) return;
    setActionLoadingId('bulk');
    try {
      for (const d of recorded) {
        const uniqueRecordId = `${d.id}_${selectedActivityId}_${selectedDate}`;
        const uniquePointsId = `att_pt_${d.id}_${selectedActivityId}_${selectedDate}`;
        // Errors propagate to the outer try/catch so failures are surfaced.
        await deleteDoc(doc(db, 'attendance_records', uniqueRecordId));
        await deleteDoc(doc(db, 'points_log', uniquePointsId));
      }
      setAttendanceMap(prev => {
        const next = { ...prev };
        recorded.forEach(d => { delete next[d.id]; });
        return next;
      });
      setTodayAttendanceCount(prev => Math.max(0, prev - recorded.length));
      setSuccessMsg(`تم إلغاء حضور ${recorded.length} شماس.`);
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err) {
      console.error(err);
      setErrorMsg('حدث خطأ أثناء الإلغاء الجماعي.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleToggleSubscription = async (deacon: UserData) => {
    setActionLoadingId(`sub_${deacon.id}`);
    const sub = subscriptions[deacon.id];
    const isPaid = sub?.paid ?? false;
    const amount = currentChorus.settings?.monthlySubscriptionAmount ?? 30;
    const subPoints = currentChorus.settings?.subscriptionPoints ?? 300;

    try {
      const docId = sub?.id || `${deacon.id}_${currentMonthKey}`;
      const newPaid = !isPaid;
      await setDoc(doc(db, 'subscriptions', docId), {
        deaconId: deacon.id,
        deaconName: deacon.fullName,
        groupId: selectedChorusId,
        monthKey: currentMonthKey,
        year: now.getFullYear(),
        month: now.getMonth() + 1,
        amount,
        paid: newPaid,
        paidAt: newPaid ? new Date().toISOString() : null,
        recordedBy: userData?.id,
        recordedByName: userData?.fullName || 'أدمن الخورس',
      }, { merge: true });

      if (newPaid) {
        // Unified deterministic id (same convention as ManageSubscriptions /
        // AssistantDashboard): sub_points_${deaconId}_${monthKey}
        const uniquePointsId = `sub_points_${deacon.id}_${currentMonthKey}`;
        await setDoc(doc(db, 'points_log', uniquePointsId), {
          deaconId: deacon.id,
          reason: `سداد اشتراك شهر ${currentMonthKey} (${amount} ج)`,
          points: subPoints,
          date: new Date().toISOString(),
          addedBy: userData?.id,
          monthKey: currentMonthKey,
          groupId: selectedChorusId,
          type: 'subscription_reward',
        });
        setSuccessMsg(`تم تسجيل سداد اشتراك ${deacon.fullName} (+${subPoints} نقطة) 💳`);
      } else {
        // Revert the subscription reward points — unified deterministic id
        // (sub_points_${deaconId}_${monthKey}).
        const uniquePointsId = `sub_points_${deacon.id}_${currentMonthKey}`;
        await deleteDoc(doc(db, 'points_log', uniquePointsId));

        // Legacy fallback: also remove older `sub_pt_`/random-id reward docs for
        // this deacon + month (written before the id convention was unified) so
        // stale +300 entries can't linger. Warn-only — never blocks the flow.
        try {
          const qLegacy = query(
            collection(db, 'points_log'),
            where('deaconId', '==', deacon.id),
            where('type', '==', 'subscription_reward'),
          );
          const legacySnap = await getDocs(qLegacy);
          for (const d of legacySnap.docs) {
            if (d.id === uniquePointsId) continue;
            const data = d.data() as { monthKey?: string };
            if (data.monthKey === currentMonthKey) {
              await deleteDoc(doc(db, 'points_log', d.id));
            }
          }
        } catch (e) {
          console.warn('ChorusAdminDashboard: legacy subscription-points cleanup failed:', e);
        }

        setSuccessMsg(`تم إلغاء سداد اشتراك ${deacon.fullName}.`);
      }
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err) {
      console.error(err);
      setErrorMsg('تعذّر تحديث حالة الاشتراك.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleQuickAddPoints = async (deacon: UserData) => {
    setActionLoadingId(`pts_${deacon.id}`);
    try {
      await addDoc(collection(db, 'points_log'), {
        deaconId: deacon.id,
        reason: 'مكافأة تشجيعية من أدمن الخورس',
        points: 50,
        date: new Date().toISOString(),
        addedBy: userData?.id,
        monthKey: currentMonthKey,
        groupId: selectedChorusId,
      });
      setSuccessMsg(`تمت إضافة +50 نقطة لـ ${deacon.fullName} ✨`);
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err) {
      console.error(err);
      setErrorMsg('تعذّر إضافة النقاط.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleCreateDeacon = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg('');

    const cleanUsername = newDeaconData.username.trim().toLowerCase();
    if (!newDeaconData.fullName.trim() || !cleanUsername || !newDeaconData.password.trim()) {
      setErrorMsg('يرجى ملء الاسم واسم المستخدم وكلمة المرور.');
      return;
    }
    if (!selectedChorusId) {
      setErrorMsg('لم يتم تحديد خورس.');
      return;
    }
    setCreatingDeacon(true);
    try {
      const email = `${cleanUsername}@deacons-app.local`;
      // 1) Create the Firebase Auth user (secondary app — doesn't log us out)
      const authUser = await createAuthUser(email, newDeaconData.password.trim());

      // 2) Write the user document
      await setDoc(doc(db, 'users', authUser.uid), {
        username: cleanUsername,
        role: 'deacon',
        fullName: newDeaconData.fullName.trim(),
        tempPassword: newDeaconData.password.trim(),
        ownPhone: newDeaconData.ownPhone.trim(),
        parentPhone: newDeaconData.parentPhone.trim(),
        grade: newDeaconData.grade.trim(),
        groupId: selectedChorusId,
        createdAt: new Date().toISOString(),
        totalXP: 0,
        currentLevel: 1,
        currentStreak: 0,
        longestStreak: 0,
        badges: [],
      });

      setShowAddDeaconModal(false);
      setNewDeaconData({
        fullName: '', username: '', password: '',
        ownPhone: '', parentPhone: '', grade: '',
      });
      setSuccessMsg(`تم إضافة الشماس بنجاح لـ ${currentChorus.name} ✨`);
      setTimeout(() => setSuccessMsg(''), 4000);
      fireConfetti(80, 4000);
    } catch (err: unknown) {
      console.error(err);
      const e = err as { code?: string; message?: string };
      if (e.code === 'auth/email-already-in-use') {
        setErrorMsg('اسم المستخدم مستخدم بالفعل في نظام المصادقة.');
      } else if (e.code === 'auth/weak-password') {
        setErrorMsg('كلمة المرور يجب أن تكون 6 أحرف على الأقل.');
      } else if (e.code === 'auth/invalid-email') {
        setErrorMsg('صيغة اسم المستخدم غير صالحة — استخدم حروف إنجليزية وأرقام فقط.');
      } else {
        setErrorMsg('تعذّر إنشاء حساب الشماس: ' + (e.message || 'خطأ غير معروف'));
      }
    } finally {
      setCreatingDeacon(false);
    }
  };

  const handleSendBroadcast = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!broadcastTitle.trim() || !broadcastMessage.trim()) {
      setErrorMsg('يرجى إدخال عنوان ونص الإشعار.');
      return;
    }
    setSendingBroadcast(true);
    setErrorMsg('');

    try {
      // Resolve the selected audience into a concrete recipient id list:
      //   deacons → this chorus's deacons
      //   parents → the parent users linked to those deacons (parentOfDeaconId,
      //             falling back to the legacy p_<deaconUsername> convention)
      //   all     → deacons + parents
      const deaconIds = deacons.map(d => d.id).filter(Boolean);
      const parentIdList = linkedParents.map(p => p.id).filter(Boolean);
      const recipientIds =
        broadcastAudience === 'deacons' ? deaconIds :
        broadcastAudience === 'parents' ? parentIdList :
        Array.from(new Set([...deaconIds, ...parentIdList]));
      const audienceLabel =
        broadcastAudience === 'parents' ? 'ولي أمر' :
        broadcastAudience === 'all' ? 'مستلم' : 'شماس';

      // Push notification via OneSignal to every resolved recipient.
      if (recipientIds.length > 0) {
        const result = await sendOneSignalPush({
          externalUserIds: recipientIds,
          title: broadcastTitle.trim(),
          body: broadcastMessage.trim(),
          data: {
            type: 'chorus_broadcast',
            groupId: selectedChorusId,
            audience: broadcastAudience,
          },
        });

        // Also save to each recipient's notifications_inbox for the in-app
        // feed. Count failures so the final message can report them.
        let inboxFailed = 0;
        await Promise.all(recipientIds.map(did =>
          addDoc(collection(db, 'notifications_inbox'), {
            userId: did,
            title: broadcastTitle.trim(),
            body: broadcastMessage.trim(),
            colorTag: 'blue',
            read: false,
            createdAt: new Date().toISOString(),
            groupId: selectedChorusId,
          }).catch(err => {
            inboxFailed += 1;
            console.error(`inbox write failed for ${did}:`, err);
          }),
        ));

        const totalRecipients = recipientIds.length;
        const deliveredCount = totalRecipients - inboxFailed;
        const countPhrase = inboxFailed > 0 ? `${deliveredCount} من ${totalRecipients}` : `${totalRecipients}`;
        if (result) {
          setSuccessMsg(`تم إرسال الإشعار إلى ${countPhrase} ${audienceLabel} في ${currentChorus.name} 🔔`);
        } else {
          setSuccessMsg(`تم حفظ الإشعار لـ ${countPhrase} ${audienceLabel} (قد يتأخر وصول الإشعار الفوري).`);
        }
      } else {
        setSuccessMsg(
          broadcastAudience === 'parents'
            ? 'لا يوجد أولياء أمور مرتبطون بشمامسة هذا الخورس لإرسال الإشعار لهم.'
            : 'لا يوجد شمامسة في هذا الخورس لإرسال الإشعار لهم.',
        );
      }

      setBroadcastTitle('');
      setBroadcastMessage('');
      setBroadcastAudience('deacons');
      setTimeout(() => setSuccessMsg(''), 4000);
    } catch (err) {
      console.error(err);
      setErrorMsg('تعذّر إرسال الإشعار. حاول مرة أخرى.');
    } finally {
      setSendingBroadcast(false);
    }
  };

  // Servant search (when adding a new servant to this chorus)
  const handleServantSearch = async (term: string) => {
    setServantSearchTerm(term);
    if (!term.trim()) {
      setServantSearchResults([]);
      return;
    }
    setServantSearching(true);
    try {
      // Search by username prefix — Firestore doesn't support `LIKE`, so we
      // fetch all assistants + chorus_admins and filter client-side.
      const q = query(
        collection(db, 'users'),
        where('role', 'in', ['assistant', 'chorus_admin']),
      );
      const snap = await getDocs(q);
      const termLower = term.trim().toLowerCase();
      const results = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as Record<string, unknown>) }) as UserData)
        .filter(u =>
          u.fullName?.toLowerCase().includes(termLower) ||
          u.username?.toLowerCase().includes(termLower) ||
          u.ownPhone?.includes(term),
        )
        .filter(u => !servants.find(s => s.id === u.id))
        .slice(0, 10);
      setServantSearchResults(results);
    } catch (err) {
      console.error('servant search error:', err);
      setServantSearchResults([]);
    } finally {
      setServantSearching(false);
    }
  };

  const handleAddServant = async (servant: UserData) => {
    setActionLoadingId(`add_srv_${servant.id}`);
    try {
      // Update the user doc: add this chorus to assignedGroupIds and set groupId if missing.
      const assignedGroupIds = servant.assignedGroupIds || [];
      if (!assignedGroupIds.includes(selectedChorusId)) {
        assignedGroupIds.push(selectedChorusId);
      }
      const update: Partial<UserData> = { assignedGroupIds };
      if (!servant.groupId) update.groupId = selectedChorusId;

      await updateDoc(doc(db, 'users', servant.id), update as Record<string, unknown>);
      setSuccessMsg(`تمت إضافة ${servant.fullName} كخادم في ${currentChorus.name} ✅`);
      setTimeout(() => setSuccessMsg(''), 3000);
      setServantSearchTerm('');
      setServantSearchResults([]);
      setShowAddServantInput(false);
    } catch (err) {
      console.error(err);
      setErrorMsg('تعذّر إضافة الخادم.');
    } finally {
      setActionLoadingId(null);
    }
  };

  const handleRemoveServant = async (servant: UserData) => {
    if (!window.confirm(`هل تريد إزالة ${servant.fullName} من قائمة خدام ${currentChorus.name}؟`)) return;
    setActionLoadingId(`rm_srv_${servant.id}`);
    try {
      const remaining = (servant.assignedGroupIds || []).filter(id => id !== selectedChorusId);
      await updateDoc(doc(db, 'users', servant.id), {
        assignedGroupIds: remaining,
      });
      setSuccessMsg(`تمت إزالة ${servant.fullName} من خدام ${currentChorus.name}.`);
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err) {
      console.error(err);
      setErrorMsg('تعذّر إزالة الخادم.');
    } finally {
      setActionLoadingId(null);
    }
  };

  // -------------------------------------------------------------------
  // Render helpers
  // -------------------------------------------------------------------
  const toast = successMsg && (
    <div className="glass border border-emerald-400/30 px-4 py-3 rounded-2xl flex items-center gap-3 text-emerald-200 animate-fade-in-up shadow-lg">
      <CheckCircle2 className="w-5 h-5 text-emerald-400 shrink-0" />
      <span className="text-sm font-bold flex-1">{successMsg}</span>
      <button onClick={() => setSuccessMsg('')} className="text-emerald-300 hover:text-white">
        <X className="w-4 h-4" />
      </button>
    </div>
  );

  const errorToast = errorMsg && (
    <div className="glass border border-rose-400/30 px-4 py-3 rounded-2xl flex items-center gap-3 text-rose-200 animate-fade-in-up shadow-lg">
      <AlertCircle className="w-5 h-5 text-rose-400 shrink-0" />
      <span className="text-sm font-bold flex-1">{errorMsg}</span>
      <button onClick={() => setErrorMsg('')} className="text-rose-300 hover:text-white">
        <X className="w-4 h-4" />
      </button>
    </div>
  );

  // Switchable choruses — admins see all; chorus_admins see only their assigned.
  const switchableChoruses = useMemo(() => {
    if (userData?.role === 'admin') return allChoruses;
    const assigned = userData?.assignedGroupIds || [];
    return allChoruses.filter(c =>
      assigned.includes(c.id) ||
      assigned.includes(c.code || '') ||
      c.id === userData?.groupId,
    );
  }, [allChoruses, userData]);

  // -------------------------------------------------------------------
  // Stats cards data
  // -------------------------------------------------------------------
  const animatedDeaconsCount = useCountUp(deacons.length);
  const animatedAttendanceCount = useCountUp(todayAttendanceCount);
  const animatedPaidCount = useCountUp(paidCount);
  const animatedQuizzesCount = useCountUp(activeQuizzesCount);

  // -------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------
  return (
    <div className="space-y-6 pb-32 animate-fade-in" dir="rtl">
      {/* ───────── Header ───────── */}
      <div
        className="glass rounded-3xl p-6 text-white relative overflow-hidden shadow-xl"
        style={{
          background: `linear-gradient(135deg, ${currentChorus.color || '#4F46E5'}33 0%, rgba(11,17,32,0.85) 60%, rgba(46,26,92,0.7) 100%)`,
        }}
      >
        <div className="absolute top-0 left-0 w-96 h-96 bg-white/5 rounded-full blur-3xl -translate-x-1/2 -translate-y-1/2 pointer-events-none" />
        <div className="absolute bottom-0 right-0 w-72 h-72 bg-purple-500/10 rounded-full blur-3xl translate-x-1/3 translate-y-1/3 pointer-events-none animate-float" />

        <div className="relative z-10 flex flex-col md:flex-row md:items-center justify-between gap-6">
          <div className="flex items-center gap-4">
            <div className="w-16 h-16 rounded-2xl bg-white/10 backdrop-blur-md flex items-center justify-center border border-white/20 shadow-inner animate-pulse-glow">
              <ShieldCheck className="w-9 h-9 text-white" />
            </div>
            <div>
              <div className="flex items-center gap-2 flex-wrap">
                <span className="badge-glow badge-gold">لوحة أدمن الخورس</span>
                <span className="text-xs text-white/70">كود: {currentChorus.code || currentChorus.id}</span>
              </div>
              <h1 className="text-2xl md:text-3xl font-black mt-1 tracking-tight">
                {currentChorus.icon ? `${currentChorus.icon} ` : ''}{currentChorus.name || 'جاري التحميل...'}
              </h1>
              <p className="text-xs md:text-sm text-white/70 mt-1 max-w-xl">
                {currentChorus.description || 'إدارة الشمامسة والخدام والقداسات والألحان والاشتراكات لهذا الخورس'}
              </p>
            </div>
          </div>

          {!queryGroupId && switchableChoruses.length > 1 && (
            <div className="flex items-center gap-3">
              <div className="glass-soft border border-white/15 rounded-2xl p-1.5 flex items-center gap-2">
                <Layers className="w-4 h-4 text-white/70 mr-1" />
                <select
                  value={activeGroupId}
                  onChange={(e) => switchGroup(e.target.value)}
                  className="bg-transparent text-white text-xs md:text-sm font-bold focus:outline-none cursor-pointer pr-2 py-1"
                >
                  {switchableChoruses.map(c => (
                    <option key={c.id} value={c.id} className="text-slate-900 font-bold">
                      {c.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* ───────── Stats row (4 cards) ───────── */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        {/* 1) Total Deacons (gold) */}
        <div className="card-premium p-5 relative overflow-hidden animate-fade-in-up stagger-1">
          <div className="absolute -left-10 -top-10 w-32 h-32 rounded-full opacity-20 blur-2xl pointer-events-none" style={{ background: 'var(--gradient-gold)' }} />
          <div className="flex items-start justify-between mb-3 relative z-10">
            <div className="w-12 h-12 rounded-2xl flex items-center justify-center shadow-lg" style={{ background: 'var(--gradient-gold)' }}>
              <Users className="w-6 h-6 text-slate-900" />
            </div>
            <span className="badge-glow badge-gold">الخورس</span>
          </div>
          <div className="text-4xl font-black text-white tabular-nums animate-count-up">
            {animatedDeaconsCount}
          </div>
          <div className="text-xs text-slate-400 mt-1">إجمالي الشمامسة</div>
          <div className="mt-3">
            <MiniSparkline
              data={Array.from({ length: 7 }, (_, i) => Math.max(0, deacons.length - i))}
              color="#F5C242"
            />
          </div>
        </div>

        {/* 2) Today's Attendance (emerald) */}
        <div className="card-premium p-5 relative overflow-hidden animate-fade-in-up stagger-2">
          <div className="absolute -left-10 -top-10 w-32 h-32 rounded-full opacity-20 blur-2xl pointer-events-none" style={{ background: 'var(--gradient-emerald)' }} />
          <div className="flex items-start justify-between mb-3 relative z-10">
            <div className="w-12 h-12 rounded-2xl flex items-center justify-center shadow-lg" style={{ background: 'var(--gradient-emerald)' }}>
              <UserCheck className="w-6 h-6 text-white" />
            </div>
            <span className="badge-glow badge-emerald">اليوم</span>
          </div>
          <div className="text-4xl font-black text-white tabular-nums animate-count-up">
            {animatedAttendanceCount}
          </div>
          <div className="text-xs text-slate-400 mt-1">حضور اليوم ({todayDateStr})</div>
          <div className="mt-3">
            <MiniSparkline
              data={Array.from({ length: 7 }, () => Math.floor(Math.random() * Math.max(1, deacons.length / 2)))}
              color="#10B981"
            />
          </div>
        </div>

        {/* 3) Paid Subscriptions this month (sky) */}
        <div className="card-premium p-5 relative overflow-hidden animate-fade-in-up stagger-3">
          <div className="absolute -left-10 -top-10 w-32 h-32 rounded-full opacity-20 blur-2xl pointer-events-none" style={{ background: 'var(--gradient-sky)' }} />
          <div className="flex items-start justify-between mb-3 relative z-10">
            <div className="w-12 h-12 rounded-2xl flex items-center justify-center shadow-lg" style={{ background: 'var(--gradient-sky)' }}>
              <CreditCard className="w-6 h-6 text-white" />
            </div>
            <span className="badge-glow badge-sky">{currentMonthKey}</span>
          </div>
          <div className="text-4xl font-black text-white tabular-nums animate-count-up">
            {animatedPaidCount}
          </div>
          <div className="text-xs text-slate-400 mt-1">اشتراكات مسددة هذا الشهر</div>
          <div className="mt-3 flex items-end gap-2">
            <span className="text-xs text-emerald-300 font-bold">{collectedAmount} ج</span>
            <span className="text-[10px] text-slate-500">إجمالي المحصّل</span>
          </div>
        </div>

        {/* 4) Active Quizzes (purple) */}
        <div className="card-premium p-5 relative overflow-hidden animate-fade-in-up stagger-4">
          <div className="absolute -left-10 -top-10 w-32 h-32 rounded-full opacity-20 blur-2xl pointer-events-none" style={{ background: 'var(--gradient-purple)' }} />
          <div className="flex items-start justify-between mb-3 relative z-10">
            <div className="w-12 h-12 rounded-2xl flex items-center justify-center shadow-lg" style={{ background: 'var(--gradient-purple)' }}>
              <FileQuestion className="w-6 h-6 text-white" />
            </div>
            <span className="badge-glow">نشط</span>
          </div>
          <div className="text-4xl font-black text-white tabular-nums animate-count-up">
            {animatedQuizzesCount}
          </div>
          <div className="text-xs text-slate-400 mt-1">اختبارات نشطة للخورس</div>
          <div className="mt-3 flex items-end gap-2">
            <span className="text-xs text-purple-300 font-bold">{submissions.length}</span>
            <span className="text-[10px] text-slate-500">إجمالي محاولات الإجابة</span>
          </div>
        </div>
      </div>

      {/* ───────── Toasts ───────── */}
      {toast}
      {errorToast}

      {/* ───────── Tab navigation ───────── */}
      <div className="glass-soft rounded-2xl p-2 flex items-center gap-1 overflow-x-auto no-scrollbar">
        {TABS.map(t => {
          const Icon = t.icon;
          const isActive = activeTab === t.key;
          return (
            <button
              key={t.key}
              onClick={() => setActiveTab(t.key)}
              className={clsx(
                'flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs md:text-sm font-bold whitespace-nowrap transition-all',
                isActive
                  ? 'btn-glow text-white'
                  : 'text-slate-300 hover:text-white hover:bg-white/5',
              )}
            >
              <Icon className="w-4 h-4" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 1) DEACONS TAB                                                  */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'deacons' && (
        <div className="space-y-4 animate-fade-in">
          <div className="flex flex-col sm:flex-row sm:items-center gap-3">
            <div className="relative flex-1">
              <Search className="w-4 h-4 text-slate-400 absolute right-3.5 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={searchTerm}
                onChange={e => setSearchTerm(e.target.value)}
                placeholder={`بحث في شمامسة ${currentChorus.name} بالاسم أو الهاتف...`}
                className="input-premium pr-10"
              />
            </div>
            <button
              onClick={() => setShowAddDeaconModal(true)}
              className="btn-gold px-4 py-2.5 rounded-xl text-xs md:text-sm flex items-center justify-center gap-2 whitespace-nowrap"
            >
              <Plus className="w-4 h-4" />
              إضافة شماس جديد
            </button>
          </div>

          {loading ? (
            <div className="card-premium p-12 text-center">
              <Loader2 className="w-8 h-8 text-purple-400 animate-spin mx-auto mb-3" />
              <p className="text-xs font-bold text-slate-400">جاري تحميل شمامسة الخورس...</p>
            </div>
          ) : filteredDeacons.length === 0 ? (
            <div className="card-premium p-12 text-center border-dashed">
              <Users className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300 text-base">لا يوجد شمامسة مسجلون في هذا الخورس حالياً</h3>
              <p className="text-xs text-slate-500 mt-1">اضغط على "إضافة شماس جديد" للبدء</p>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {filteredDeacons.map((deacon, idx) => {
                const totalXP = totalPointsMap[deacon.id] || deacon.totalXP || 0;
                const monthPts = monthPointsMap[deacon.id] || 0;
                const levelInfo = computeLevel(totalXP);
                const subPaid = subscriptions[deacon.id]?.paid ?? false;
                const isExpanded = expandedDeaconId === deacon.id;
                const recentLogs = recentActivityByDeacon[deacon.id] || [];
                const earnedBadges = (deacon.badges || [])
                  .map(id => BADGES.find(b => b.id === id))
                  .filter(Boolean);

                return (
                  <div
                    key={deacon.id}
                    className={clsx(
                      'card-premium p-5 transition-all animate-fade-in-up',
                      `stagger-${Math.min(idx + 1, 6)}`,
                      isExpanded && 'ring-2 ring-purple-500/40',
                    )}
                  >
                    {/* Header row */}
                    <div className="flex items-start gap-3">
                      {deacon.photoUrl ? (
                        <img
                          src={deacon.photoUrl}
                          alt={deacon.fullName}
                          className="w-12 h-12 rounded-2xl object-cover border border-purple-500/30 shrink-0"
                        />
                      ) : (
                        <div
                          className="w-12 h-12 rounded-2xl flex items-center justify-center font-black text-white text-lg shrink-0 shadow-md"
                          style={{ background: `linear-gradient(135deg, ${levelInfo.level.color}aa, ${levelInfo.level.color})` }}
                        >
                          {deacon.fullName?.charAt(0) || 'ش'}
                        </div>
                      )}

                      <div className="flex-1 min-w-0">
                        <h4 className="font-bold text-white text-sm truncate">{deacon.fullName}</h4>
                        <span className="text-[11px] text-slate-400 block truncate" dir="ltr">@{deacon.username}</span>
                        <div className="flex items-center gap-1.5 mt-1 flex-wrap">
                          <span
                            className="badge-glow text-[10px]"
                            style={{
                              background: `${levelInfo.level.color}22`,
                              color: levelInfo.level.color,
                              borderColor: `${levelInfo.level.color}55`,
                            }}
                          >
                            <span className="text-[10px]">{levelInfo.level.icon}</span>
                            Lv.{levelInfo.level.level} • {levelInfo.level.title}
                          </span>
                          {deacon.grade && (
                            <span className="text-[10px] text-slate-400 bg-white/5 px-2 py-0.5 rounded-md">
                              {deacon.grade}
                            </span>
                          )}
                        </div>
                      </div>

                      <span className={clsx('badge-glow text-[10px]', subPaid ? 'badge-emerald' : 'badge-rose')}>
                        {subPaid ? 'مسدد' : 'غير مسدد'}
                      </span>
                    </div>

                    {/* XP progress */}
                    <div className="mt-3">
                      <div className="flex items-center justify-between text-[10px] text-slate-400 mb-1">
                        <span>التقدم نحو المستوى التالي</span>
                        <span className="text-slate-300 font-mono">{levelInfo.currentXP} XP</span>
                      </div>
                      <div className="progress-track">
                        <div
                          className="progress-fill"
                          style={{
                            width: `${levelInfo.progressPercent}%`,
                            background: `linear-gradient(90deg, ${levelInfo.level.color}, ${levelInfo.level.color}cc)`,
                          }}
                        />
                      </div>
                    </div>

                    {/* Points pills */}
                    <div className="grid grid-cols-2 gap-2 mt-3 text-center">
                      <div className="bg-white/5 p-2 rounded-xl border border-purple-500/10">
                        <span className="text-[10px] text-purple-300 font-bold block">نقاط الشهر</span>
                        <span className="text-sm font-black text-white">{monthPts}</span>
                      </div>
                      <div className="bg-white/5 p-2 rounded-xl border border-amber-500/10">
                        <span className="text-[10px] text-amber-300 font-bold block">إجمالي XP</span>
                        <span className="text-sm font-black text-white">{totalXP}</span>
                      </div>
                    </div>

                    {/* Quick actions */}
                    <div className="flex items-center gap-2 mt-3">
                      <button
                        onClick={() => handleQuickAddPoints(deacon)}
                        disabled={actionLoadingId === `pts_${deacon.id}`}
                        className="flex-1 btn-glow py-2 rounded-xl text-[11px] flex items-center justify-center gap-1.5 disabled:opacity-50"
                      >
                        {actionLoadingId === `pts_${deacon.id}` ? (
                          <Loader2 className="w-3 h-3 animate-spin" />
                        ) : (
                          <>
                            <Plus className="w-3 h-3" /> +50 نقطة
                          </>
                        )}
                      </button>
                      <button
                        onClick={() => navigate(`/profile?userId=${deacon.id}`)}
                        className="flex-1 py-2 rounded-xl text-[11px] bg-white/5 hover:bg-white/10 text-slate-300 font-bold flex items-center justify-center gap-1.5 border border-white/10"
                      >
                        <ExternalLink className="w-3 h-3" /> الملف
                      </button>
                      <button
                        onClick={() => setExpandedDeaconId(isExpanded ? null : deacon.id)}
                        className="px-2 py-2 rounded-xl text-[11px] bg-white/5 hover:bg-white/10 text-slate-300 font-bold flex items-center justify-center border border-white/10"
                        aria-label="toggle expand"
                      >
                        <ChevronDown className={clsx('w-4 h-4 transition-transform', isExpanded && 'rotate-180')} />
                      </button>
                    </div>

                    {/* Expanded view */}
                    {isExpanded && (
                      <div className="mt-4 pt-4 border-t border-white/10 space-y-3 animate-fade-in">
                        {/* Contact */}
                        <div className="flex items-center gap-2">
                          {deacon.ownPhone ? (
                            <a
                              href={`tel:${deacon.ownPhone}`}
                              className="flex-1 py-1.5 px-2 bg-white/5 hover:bg-white/10 text-slate-300 rounded-xl text-xs font-bold flex items-center justify-center gap-1.5"
                            >
                              <Phone className="w-3.5 h-3.5 text-sky-400" /> الشماس
                            </a>
                          ) : (
                            <span className="flex-1 text-[11px] text-slate-500 text-center py-1.5">لا يوجد هاتف</span>
                          )}
                          {deacon.parentPhone ? (
                            <a
                              href={`tel:${deacon.parentPhone}`}
                              className="flex-1 py-1.5 px-2 bg-white/5 hover:bg-white/10 text-slate-300 rounded-xl text-xs font-bold flex items-center justify-center gap-1.5"
                            >
                              <Phone className="w-3.5 h-3.5 text-emerald-400" /> ولي الأمر
                            </a>
                          ) : (
                            <span className="flex-1 text-[11px] text-slate-500 text-center py-1.5">لا يوجد هاتف ولي أمر</span>
                          )}
                        </div>

                        {/* Badges */}
                        <div>
                          <p className="text-[10px] text-slate-400 font-bold mb-1.5">الشارات المكتسبة</p>
                          {earnedBadges.length === 0 ? (
                            <p className="text-[11px] text-slate-500">لا توجد شارات بعد</p>
                          ) : (
                            <div className="flex flex-wrap gap-1.5">
                              {earnedBadges.map(b => (
                                <span
                                  key={b!.id}
                                  className="badge-glow text-[10px]"
                                  style={{
                                    background: `${b!.color}22`,
                                    color: b!.color,
                                    borderColor: `${b!.color}55`,
                                  }}
                                  title={b!.description}
                                >
                                  <span>{b!.icon}</span>
                                  {b!.name}
                                </span>
                              ))}
                            </div>
                          )}
                        </div>

                        {/* Recent activity */}
                        <div>
                          <p className="text-[10px] text-slate-400 font-bold mb-1.5">آخر النشاطات</p>
                          {recentLogs.length === 0 ? (
                            <p className="text-[11px] text-slate-500">لا يوجد نشاط مسجل</p>
                          ) : (
                            <div className="space-y-1.5">
                              {recentLogs.map(log => (
                                <div
                                  key={log.id}
                                  className="flex items-center justify-between bg-white/5 px-2.5 py-1.5 rounded-lg text-[11px]"
                                >
                                  <span className="text-slate-300 truncate flex-1">{log.reason}</span>
                                  <span className={clsx('font-black mr-2', log.points > 0 ? 'text-emerald-400' : 'text-rose-400')}>
                                    {log.points > 0 ? '+' : ''}{log.points}
                                  </span>
                                </div>
                              ))}
                            </div>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 2) ATTENDANCE TAB                                               */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'attendance' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="font-bold text-white text-base">تسجيل حضور شمامسة {currentChorus.name}</h3>
                <p className="text-xs text-slate-400 mt-0.5">تحضير فوري بنقرة زر مع إيداع نقاط النشاط فوراً</p>
              </div>
              <div className="flex items-center gap-3 flex-wrap">
                <div className="flex items-center gap-2">
                  <label className="text-xs font-bold text-slate-300 whitespace-nowrap">النشاط:</label>
                  <select
                    value={selectedActivityId}
                    onChange={e => setSelectedActivityId(e.target.value)}
                    className="input-premium !w-auto text-xs"
                  >
                    <option value="">-- اختر النشاط --</option>
                    {activities.map(act => (
                      <option key={act.id} value={act.id}>{act.name} (+{act.defaultPoints} نقطة)</option>
                    ))}
                  </select>
                </div>
                <div className="flex items-center gap-2">
                  <label className="text-xs font-bold text-slate-300 whitespace-nowrap">التاريخ:</label>
                  <input
                    type="date"
                    value={selectedDate}
                    onChange={e => setSelectedDate(e.target.value)}
                    className="input-premium !w-auto text-xs"
                  />
                </div>
              </div>
            </div>
          </div>

          {/* Summary card with progress bar */}
          <div className="card-premium p-5">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-3">
                <div className="p-2.5 bg-emerald-500/15 rounded-xl text-emerald-400">
                  <Users className="w-5 h-5" />
                </div>
                <div>
                  <p className="text-[10px] text-slate-400 font-bold">ملخص التحضير</p>
                  <p className="text-sm font-bold text-white">
                    {activities.find(a => a.id === selectedActivityId)?.name || '—'} · {selectedDate}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <div className="text-center px-3 py-1.5 bg-emerald-500/10 rounded-xl border border-emerald-500/20">
                  <div className="text-[10px] text-emerald-400 font-bold">الحاضرون</div>
                  <div className="text-lg font-black text-emerald-300 tabular-nums">{todayAttendanceCount}</div>
                </div>
                <div className="text-center px-3 py-1.5 bg-white/5 rounded-xl border border-white/10">
                  <div className="text-[10px] text-slate-400 font-bold">الإجمالي</div>
                  <div className="text-lg font-black text-white tabular-nums">{deacons.length}</div>
                </div>
              </div>
            </div>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{
                  width: `${deacons.length > 0 ? (todayAttendanceCount / deacons.length) * 100 : 0}%`,
                }}
              />
            </div>
            <div className="flex items-center justify-between mt-2">
              <span className="text-[10px] text-slate-400">
                {Math.round(deacons.length > 0 ? (todayAttendanceCount / deacons.length) * 100 : 0)}% نسبة الحضور
              </span>
              <div className="flex items-center gap-2">
                <button
                  onClick={handleUnmarkAll}
                  disabled={actionLoadingId === 'bulk' || todayAttendanceCount === 0}
                  className="px-3 py-1.5 bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/30 rounded-xl text-xs font-bold flex items-center gap-1.5 disabled:opacity-40"
                >
                  {actionLoadingId === 'bulk' ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <XCircle className="w-3.5 h-3.5" />}
                  إلغاء الكل
                </button>
                <button
                  onClick={handleMarkAll}
                  disabled={actionLoadingId === 'bulk' || deacons.length === 0}
                  className="btn-emerald px-3 py-1.5 rounded-xl text-xs font-bold flex items-center gap-1.5 disabled:opacity-40"
                >
                  {actionLoadingId === 'bulk' ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <CheckCircle2 className="w-3.5 h-3.5" />}
                  تحديد الكل
                </button>
              </div>
            </div>
          </div>

          {/* Deacon checklist */}
          <div className="card-premium overflow-hidden">
            {deacons.length === 0 ? (
              <div className="p-8 text-center text-slate-400 text-xs">لا يوجد شمامسة لتسجيل حضورهم.</div>
            ) : (
              <div className="divide-y divide-white/5">
                {filteredDeacons.map(deacon => {
                  const isAttended = !!attendanceMap[deacon.id];
                  const isLoading = actionLoadingId === deacon.id;
                  return (
                    <div
                      key={deacon.id}
                      className={clsx(
                        'p-4 flex items-center justify-between transition-colors',
                        isAttended ? 'bg-emerald-500/5' : 'hover:bg-white/5',
                      )}
                    >
                      <div className="flex items-center gap-3">
                        <div
                          className={clsx(
                            'w-10 h-10 rounded-xl flex items-center justify-center font-bold text-sm',
                            isAttended ? 'bg-emerald-500/20 text-emerald-300' : 'bg-white/5 text-slate-300',
                          )}
                        >
                          {deacon.fullName?.charAt(0)}
                        </div>
                        <div>
                          <h5 className="font-bold text-white text-sm">{deacon.fullName}</h5>
                          <span className="text-[11px] text-slate-400" dir="ltr">@{deacon.username}</span>
                        </div>
                      </div>
                      <button
                        onClick={() => handleToggleAttendance(deacon)}
                        disabled={isLoading}
                        className={clsx(
                          'px-5 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 transition-all active:scale-95 disabled:opacity-60',
                          isAttended
                            ? 'btn-emerald'
                            : 'bg-white/5 hover:bg-white/10 text-slate-200 border border-white/10',
                        )}
                      >
                        {isLoading ? (
                          <Loader2 className="w-4 h-4 animate-spin" />
                        ) : isAttended ? (
                          <>
                            <CheckCircle2 className="w-4 h-4" /> حاضر
                          </>
                        ) : (
                          <>
                            <Check className="w-4 h-4" /> تسجيل
                          </>
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 3) SUBSCRIPTIONS TAB                                            */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'subscriptions' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="font-bold text-white text-base">اشتراكات {currentChorus.name} — شهر {currentMonthKey}</h3>
                <p className="text-xs text-slate-400 mt-0.5">
                  قيمة الاشتراك: {currentChorus.settings?.monthlySubscriptionAmount ?? 30} ج ·
                  مكافأة السداد: +{currentChorus.settings?.subscriptionPoints ?? 300} نقطة
                </p>
              </div>
              <div className="flex items-center gap-2">
                <div className="px-4 py-2 bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 rounded-xl text-xs font-bold">
                  المسدّدون: {paidCount}
                </div>
                <div className="px-4 py-2 bg-rose-500/15 text-rose-300 border border-rose-500/30 rounded-xl text-xs font-bold">
                  المتبقّي: {unpaidCount}
                </div>
                <div className="px-4 py-2 bg-amber-500/15 text-amber-300 border border-amber-500/30 rounded-xl text-xs font-bold">
                  المحصّل: {collectedAmount} ج
                </div>
              </div>
            </div>
            <div className="progress-track mt-4">
              <div
                className="progress-fill progress-fill-gold"
                style={{ width: `${deacons.length > 0 ? (paidCount / deacons.length) * 100 : 0}%` }}
              />
            </div>
            <p className="text-[10px] text-slate-400 mt-2 text-center">
              {Math.round(deacons.length > 0 ? (paidCount / deacons.length) * 100 : 0)}% نسبة التحصيل
            </p>
          </div>

          <div className="card-premium overflow-hidden">
            {deacons.length === 0 ? (
              <div className="p-8 text-center text-slate-400 text-xs">لا يوجد شمامسة.</div>
            ) : (
              <div className="divide-y divide-white/5">
                {deacons.map(deacon => {
                  const sub = subscriptions[deacon.id];
                  const isPaid = sub?.paid ?? false;
                  const isLoading = actionLoadingId === `sub_${deacon.id}`;
                  return (
                    <div
                      key={deacon.id}
                      className={clsx(
                        'p-4 flex items-center justify-between transition-colors',
                        isPaid ? 'bg-emerald-500/5' : 'hover:bg-white/5',
                      )}
                    >
                      <div className="flex items-center gap-3">
                        <div className={clsx(
                          'w-10 h-10 rounded-xl flex items-center justify-center',
                          isPaid ? 'bg-emerald-500/20 text-emerald-300' : 'bg-rose-500/20 text-rose-300',
                        )}>
                          <CreditCard className="w-5 h-5" />
                        </div>
                        <div>
                          <h5 className="font-bold text-white text-sm">{deacon.fullName}</h5>
                          <div className="flex items-center gap-2 mt-0.5">
                            <span className="text-[11px] text-slate-400" dir="ltr">@{deacon.username}</span>
                            {sub?.paidAt && (
                              <span className="text-[10px] text-slate-500 bg-white/5 px-2 py-0.5 rounded">
                                {new Date(sub.paidAt).toLocaleDateString('ar-EG')}
                              </span>
                            )}
                          </div>
                        </div>
                      </div>
                      <button
                        onClick={() => handleToggleSubscription(deacon)}
                        disabled={isLoading}
                        className={clsx(
                          'px-5 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 transition-all active:scale-95 disabled:opacity-60',
                          isPaid ? 'btn-emerald' : 'bg-rose-500/15 hover:bg-rose-500/25 text-rose-200 border border-rose-500/30',
                        )}
                      >
                        {isLoading ? (
                          <Loader2 className="w-4 h-4 animate-spin" />
                        ) : isPaid ? (
                          <>
                            <CheckCircle2 className="w-4 h-4" /> مسدّد ({currentChorus.settings?.monthlySubscriptionAmount ?? 30} ج)
                          </>
                        ) : (
                          <>
                            <Plus className="w-4 h-4" /> تسديد
                          </>
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 4) SERVANTS TAB                                                 */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'servants' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="font-bold text-white text-base">خدام ومسؤولو {currentChorus.name}</h3>
                <p className="text-xs text-slate-400 mt-0.5">
                  {servants.length} خادم معيَّن لهذا الخورس — يمكنهم تسجيل الحضور والاشتراكات
                </p>
              </div>
              <button
                onClick={() => setShowAddServantInput(v => !v)}
                className="btn-glow px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2"
              >
                <Plus className="w-4 h-4" />
                إضافة خادم
              </button>
            </div>

            {showAddServantInput && (
              <div className="mt-4 pt-4 border-t border-white/10 animate-fade-in">
                <div className="relative">
                  <Search className="w-4 h-4 text-slate-400 absolute right-3.5 top-1/2 -translate-y-1/2" />
                  <input
                    type="text"
                    value={servantSearchTerm}
                    onChange={e => handleServantSearch(e.target.value)}
                    placeholder="ابحث بالاسم أو اسم المستخدم أو الهاتف..."
                    className="input-premium pr-10"
                  />
                </div>
                {servantSearching && (
                  <div className="mt-2 flex items-center gap-2 text-xs text-slate-400">
                    <Loader2 className="w-3 h-3 animate-spin" /> جاري البحث...
                  </div>
                )}
                {!servantSearching && servantSearchResults.length > 0 && (
                  <div className="mt-3 space-y-2">
                    {servantSearchResults.map(s => (
                      <div
                        key={s.id}
                        className="flex items-center justify-between bg-white/5 hover:bg-white/10 px-3 py-2 rounded-xl border border-white/10"
                      >
                        <div className="flex items-center gap-2">
                          <div className="w-8 h-8 rounded-lg bg-purple-500/20 text-purple-300 flex items-center justify-center text-xs font-bold">
                            {s.fullName?.charAt(0) || 'خ'}
                          </div>
                          <div>
                            <p className="text-xs text-white font-bold">{s.fullName}</p>
                            <p className="text-[10px] text-slate-400" dir="ltr">@{s.username}</p>
                          </div>
                        </div>
                        <button
                          onClick={() => handleAddServant(s)}
                          disabled={actionLoadingId === `add_srv_${s.id}`}
                          className="btn-emerald px-3 py-1.5 rounded-lg text-[11px] font-bold flex items-center gap-1.5 disabled:opacity-50"
                        >
                          {actionLoadingId === `add_srv_${s.id}` ? (
                            <Loader2 className="w-3 h-3 animate-spin" />
                          ) : (
                            <>
                              <Plus className="w-3 h-3" /> إضافة
                            </>
                          )}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
                {!servantSearching && servantSearchTerm && servantSearchResults.length === 0 && (
                  <p className="mt-3 text-xs text-slate-400 text-center py-3">
                    لا توجد نتائج. تأكد أن المستخدم بدور "خادم (assistant)" أو "أدمن خورس".
                  </p>
                )}
              </div>
            )}
          </div>

          {servants.length === 0 ? (
            <div className="card-premium p-12 text-center">
              <ShieldCheck className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300 text-base">لا يوجد خدام معيَّنون لهذا الخورس</h3>
              <p className="text-xs text-slate-500 mt-1">اضغط على "إضافة خادم" للبحث وإضافة خادم موجود.</p>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {servants.map(servant => (
                <div key={servant.id} className="card-premium p-5 space-y-3 animate-fade-in-up">
                  <div className="flex items-center gap-3">
                    <div className="w-12 h-12 rounded-2xl bg-purple-500/15 border border-purple-500/30 flex items-center justify-center text-purple-300">
                      <ShieldCheck className="w-6 h-6" />
                    </div>
                    <div className="flex-1 min-w-0">
                      <h4 className="font-bold text-white text-sm truncate">{servant.fullName}</h4>
                      <span className={clsx(
                        'badge-glow text-[10px] mt-0.5',
                        servant.role === 'chorus_admin' ? 'badge-gold' : 'badge-sky',
                      )}>
                        {servant.role === 'chorus_admin' ? 'أدمن الخورس' : 'خادم'}
                      </span>
                    </div>
                  </div>
                  {servant.ownPhone && (
                    <div className="pt-2 border-t border-white/10 flex items-center justify-between text-xs">
                      <span className="text-slate-400">الهاتف:</span>
                      <a href={`tel:${servant.ownPhone}`} className="font-bold text-sky-400" dir="ltr">
                        {servant.ownPhone}
                      </a>
                    </div>
                  )}
                  <button
                    onClick={() => handleRemoveServant(servant)}
                    disabled={actionLoadingId === `rm_srv_${servant.id}`}
                    className="w-full py-2 rounded-xl text-xs font-bold bg-rose-500/10 hover:bg-rose-500/20 text-rose-300 border border-rose-500/30 flex items-center justify-center gap-1.5 disabled:opacity-50"
                  >
                    {actionLoadingId === `rm_srv_${servant.id}` ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <>
                        <X className="w-3.5 h-3.5" /> إزالة من الخورس
                      </>
                    )}
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 5) STUDY MATERIALS TAB                                          */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'study' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="font-bold text-white text-base">المواد الدراسية والألحان لـ {currentChorus.name}</h3>
                <p className="text-xs text-slate-400 mt-0.5">{studyMaterials.length} عنصر متاح</p>
              </div>
              <button
                onClick={() => navigate('/study')}
                className="btn-emerald px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2"
              >
                <ExternalLink className="w-4 h-4" />
                صفحة المواد الكاملة
              </button>
            </div>
          </div>

          {studyMaterials.length === 0 ? (
            <div className="card-premium p-12 text-center">
              <BookOpen className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300 text-base">لا توجد مواد دراسية لهذا الخورس بعد</h3>
              <p className="text-xs text-slate-500 mt-1">يمكنك إضافة مواد من صفحة المواد الكاملة</p>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {studyMaterials.map(mat => (
                <div key={mat.id} className="card-premium p-5 space-y-3 animate-fade-in-up">
                  <div className="flex items-center justify-between">
                    <span
                      className={clsx(
                        'badge-glow text-[10px]',
                        mat.groupId === 'all' ? 'badge-sky' : 'badge-emerald',
                      )}
                    >
                      {mat.subject === 'hymns' ? 'لحن كنسي' :
                       mat.subject === 'rituals' ? 'طقس' :
                       mat.subject === 'coptic' ? 'قبطي' :
                       mat.subject === 'bible' ? 'كتاب مقدس' :
                       mat.subject === 'creed' ? 'إيمان' :
                       mat.subject === 'patrology' ? 'آباء' : 'روحي'}
                    </span>
                    <span className="text-[10px] text-slate-400">{mat.createdAt?.slice(0, 10)}</span>
                  </div>
                  <h4 className="font-bold text-white text-base">{mat.title}</h4>
                  {mat.description && (
                    <p className="text-xs text-slate-400 line-clamp-2">{mat.description}</p>
                  )}
                  {mat.audioUrl && (
                    <audio controls src={mat.audioUrl} className="w-full h-8 mt-2" />
                  )}
                  {mat.videoUrl && (
                    <a
                      href={mat.videoUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="text-xs font-bold text-purple-300 hover:underline flex items-center gap-1"
                    >
                      <ExternalLink className="w-3.5 h-3.5" /> الفيديو
                    </a>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 6) QUIZZES TAB                                                  */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'quizzes' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
              <div>
                <h3 className="font-bold text-white text-base">اختبارات ومسابقات {currentChorus.name}</h3>
                <p className="text-xs text-slate-400 mt-0.5">{quizzes.length} اختبار · {submissions.length} محاولة إجمالية</p>
              </div>
              <button
                onClick={() => navigate('/quizzes')}
                className="btn-glow px-4 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2"
              >
                <Plus className="w-4 h-4" />
                إدارة الاختبارات
              </button>
            </div>
          </div>

          {quizzes.length === 0 ? (
            <div className="card-premium p-12 text-center">
              <FileQuestion className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300 text-base">لا توجد اختبارات لهذا الخورس بعد</h3>
              <p className="text-xs text-slate-500 mt-1">يمكنك إنشاء اختبار جديد من صفحة إدارة الاختبارات</p>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {quizzes.map(quiz => {
                const quizSubs = submissionsByQuiz[quiz.id] || [];
                const passed = quizSubs.filter(s => s.passed).length;
                return (
                  <div key={quiz.id} className="card-premium p-5 space-y-3 animate-fade-in-up">
                    <div className="flex items-center justify-between">
                      <span className="badge-glow text-[10px]">+{quiz.pointsReward} نقطة</span>
                      <span className="text-[10px] text-slate-400">{quiz.questions.length} سؤال</span>
                    </div>
                    <h4 className="font-bold text-white text-base">{quiz.title}</h4>
                    {quiz.description && (
                      <p className="text-xs text-slate-400 line-clamp-2">{quiz.description}</p>
                    )}
                    <div className="pt-2 border-t border-white/10 grid grid-cols-3 gap-2 text-center">
                      <div>
                        <p className="text-[10px] text-slate-400 font-bold">المحاولات</p>
                        <p className="text-sm font-black text-purple-300">{quizSubs.length}</p>
                      </div>
                      <div>
                        <p className="text-[10px] text-slate-400 font-bold">الناجحون</p>
                        <p className="text-sm font-black text-emerald-300">{passed}</p>
                      </div>
                      <div>
                        <p className="text-[10px] text-slate-400 font-bold">نسبة النجاح</p>
                        <p className="text-sm font-black text-amber-300">
                          {quizSubs.length > 0 ? Math.round((passed / quizSubs.length) * 100) : 0}%
                        </p>
                      </div>
                    </div>
                    <button
                      onClick={() => navigate(`/quizzes/${quiz.id}/results`)}
                      className="w-full text-xs font-bold text-sky-300 hover:text-sky-200 flex items-center justify-center gap-1.5 pt-1"
                    >
                      <ExternalLink className="w-3.5 h-3.5" /> عرض النتائج التفصيلية
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 7) LEADERBOARD TAB                                              */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'leaderboard' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <h3 className="font-bold text-white text-base">لوحة شرف وأوائل {currentChorus.name}</h3>
            <p className="text-xs text-slate-400 mt-0.5">
              ترتيب شمامسة الخورس حسب إجمالي XP والتقدم نحو المستوى التالي
            </p>
          </div>

          {/* Top 3 podium */}
          {rankedDeacons.length >= 1 && (
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              {rankedDeacons.slice(0, 3).map((item, idx) => {
                const rank = idx + 1;
                const levelInfo = computeLevel(item.totalXP);
                const isFirst = rank === 1;
                const isSecond = rank === 2;
                const isThird = rank === 3;
                const podiumColor = isFirst ? '#F5C242' : isSecond ? '#C0C0C0' : '#CD7F32';
                return (
                  <div
                    key={item.deacon.id}
                    className={clsx(
                      'card-premium p-5 text-center relative overflow-hidden animate-scale-in',
                      `stagger-${idx + 1}`,
                      isFirst && 'animate-pulse-glow',
                    )}
                    style={{
                      borderColor: `${podiumColor}55`,
                    }}
                  >
                    {isFirst && (
                      <Crown
                        className="w-8 h-8 mx-auto mb-2 text-amber-400 animate-bounce-soft"
                        style={{ color: podiumColor }}
                      />
                    )}
                    <div
                      className="w-16 h-16 rounded-2xl mx-auto flex items-center justify-center font-black text-2xl mb-3 shadow-lg"
                      style={{
                        background: `linear-gradient(135deg, ${podiumColor}, ${podiumColor}aa)`,
                        color: isFirst ? '#1a1a1a' : '#fff',
                      }}
                    >
                      {item.deacon.fullName?.charAt(0) || 'ش'}
                    </div>
                    <h4 className="font-bold text-white text-sm">{item.deacon.fullName}</h4>
                    <div className="flex items-center justify-center gap-1.5 mt-1">
                      <span className="text-[10px]">{levelInfo.level.icon}</span>
                      <span className="text-[11px] text-slate-300">Lv.{levelInfo.level.level} {levelInfo.level.title}</span>
                    </div>
                    <div className="mt-3 pt-3 border-t border-white/10">
                      <p className="text-2xl font-black tabular-nums" style={{ color: podiumColor }}>
                        {item.totalXP}
                      </p>
                      <p className="text-[10px] text-slate-400">إجمالي XP</p>
                    </div>
                    <div
                      className="absolute top-3 right-3 text-3xl font-black opacity-30"
                      style={{ color: podiumColor }}
                    >
                      {rank}
                    </div>
                  </div>
                );
              })}
            </div>
          )}

          {/* Rest of leaderboard */}
          <div className="card-premium overflow-hidden">
            {rankedDeacons.length === 0 ? (
              <div className="p-8 text-center text-slate-400 text-xs">لا يوجد شمامسة للترتيب بعد.</div>
            ) : (
              <div className="divide-y divide-white/5">
                {rankedDeacons.map((item, idx) => {
                  const rank = idx + 1;
                  const levelInfo = computeLevel(item.totalXP);
                  return (
                    <div key={item.deacon.id} className="p-4 flex items-center justify-between hover:bg-white/5 transition-colors">
                      <div className="flex items-center gap-4">
                        <div
                          className={clsx(
                            'w-9 h-9 rounded-2xl flex items-center justify-center font-black text-sm',
                            rank === 1 ? 'text-slate-900' : rank === 2 ? 'text-slate-800' : rank === 3 ? 'text-white' : 'bg-white/5 text-slate-400',
                          )}
                          style={{
                            background: rank <= 3 ?
                              `linear-gradient(135deg, ${rank === 1 ? '#F5C242' : rank === 2 ? '#C0C0C0' : '#CD7F32'}, ${rank === 1 ? '#C99526' : rank === 2 ? '#a8a8a8' : '#9c5a1f'})` :
                              undefined,
                          }}
                        >
                          {rank}
                        </div>
                        <div>
                          <h5 className="font-bold text-white text-sm flex items-center gap-2">
                            {item.deacon.fullName}
                            {rank === 1 && <Crown className="w-4 h-4 text-amber-400" />}
                          </h5>
                          <span className="text-[11px] text-slate-400" dir="ltr">@{item.deacon.username}</span>
                        </div>
                      </div>
                      <div className="flex items-center gap-3">
                        <div className="w-28 hidden sm:block">
                          <div className="progress-track" style={{ height: '6px' }}>
                            <div
                              className="progress-fill progress-fill-purple"
                              style={{ width: `${levelInfo.progressPercent}%` }}
                            />
                          </div>
                          <div className="flex items-center justify-between text-[9px] text-slate-500 mt-1">
                            <span>Lv.{levelInfo.level.level}</span>
                            <span>{levelInfo.progressPercent}%</span>
                          </div>
                        </div>
                        <div className="text-right">
                          <span className="text-sm font-black text-amber-300 block">{item.totalXP} XP</span>
                          <span className="text-[10px] text-slate-400 block">{item.monthPoints} هذا الشهر</span>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* 8) BROADCAST TAB                                                */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {activeTab === 'broadcast' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex items-center gap-3 mb-4">
              <div className="w-12 h-12 rounded-2xl bg-amber-500/15 border border-amber-500/30 flex items-center justify-center text-amber-300">
                <Send className="w-6 h-6" />
              </div>
              <div>
                <h3 className="font-bold text-white text-base">بث إشعار إلى {currentChorus.name}</h3>
                <p className="text-xs text-slate-400 mt-0.5">
                  سيصل الإشعار حسب الجمهور المختار: {deacons.length} شماس و{linkedParents.length} ولي أمر مرتبط في هذا الخورس
                </p>
              </div>
            </div>

            <form onSubmit={handleSendBroadcast} className="space-y-4">
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">عنوان الإشعار *</label>
                <input
                  type="text"
                  required
                  value={broadcastTitle}
                  onChange={e => setBroadcastTitle(e.target.value)}
                  placeholder="مثال: موعد تدريب ألحان البصخة القادم"
                  className="input-premium"
                />
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">نص الرسالة *</label>
                <textarea
                  required
                  rows={4}
                  value={broadcastMessage}
                  onChange={e => setBroadcastMessage(e.target.value)}
                  placeholder="اكتب تفاصيل الإعلان والتنبيهات الموجهة لشمامسة الخورس..."
                  className="input-premium resize-none"
                />
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">الجمهور المستهدف</label>
                <div className="grid grid-cols-3 gap-2">
                  {[
                    { key: 'deacons' as const, label: 'الشمامسة فقط', count: deacons.length },
                    { key: 'parents' as const, label: 'أولياء الأمور', count: linkedParents.length },
                    { key: 'all' as const, label: 'الجميع', count: deacons.length + linkedParents.length },
                  ].map(opt => (
                    <button
                      key={opt.key}
                      type="button"
                      onClick={() => setBroadcastAudience(opt.key)}
                      className={clsx(
                        'px-3 py-2.5 rounded-xl text-xs font-bold border transition-all',
                        broadcastAudience === opt.key
                          ? 'bg-purple-500/25 border-purple-500/50 text-white'
                          : 'bg-white/5 border-white/10 text-slate-400 hover:bg-white/10',
                      )}
                    >
                      <div>{opt.label}</div>
                      <div className="text-[10px] mt-0.5 opacity-70">{opt.count} مستلم</div>
                    </button>
                  ))}
                </div>
              </div>

              <div className="pt-4 border-t border-white/10 flex items-center justify-between">
                <p className="text-[11px] text-slate-400 flex items-center gap-1.5">
                  <AlertCircle className="w-3.5 h-3.5 text-amber-400" />
                  يتم الإرسال فوراً للجمهور المختار — الشمامسة وأولياء الأمور المرتبطون بهم
                </p>
                <button
                  type="submit"
                  disabled={sendingBroadcast || deacons.length === 0}
                  className="btn-gold px-6 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 disabled:opacity-50"
                >
                  {sendingBroadcast ? (
                    <Loader2 className="w-4 h-4 animate-spin" />
                  ) : (
                    <Send className="w-4 h-4" />
                  )}
                  إرسال الإشعار
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* QUICK ACTIONS FLOATING PANEL                                    */}
      {/* ─────────────────────────────────────────────────────────────── */}
      <div className="fixed bottom-6 left-6 z-30 flex flex-col gap-2">
        <button
          onClick={() => setShowAddDeaconModal(true)}
          className="btn-glow w-12 h-12 rounded-full flex items-center justify-center shadow-lg animate-float"
          title="إضافة شماس جديد"
          aria-label="إضافة شماس"
        >
          <Plus className="w-5 h-5" />
        </button>
        <button
          onClick={() => setActiveTab('attendance')}
          className="btn-emerald w-12 h-12 rounded-full flex items-center justify-center shadow-lg"
          title="تسجيل حضور"
          aria-label="تسجيل حضور"
        >
          <UserCheck className="w-5 h-5" />
        </button>
        <button
          onClick={() => setActiveTab('broadcast')}
          className="btn-gold w-12 h-12 rounded-full flex items-center justify-center shadow-lg"
          title="بث إشعار"
          aria-label="بث إشعار"
        >
          <Send className="w-5 h-5" />
        </button>
      </div>

      {/* ─────────────────────────────────────────────────────────────── */}
      {/* MODAL: Add Deacon                                               */}
      {/* ─────────────────────────────────────────────────────────────── */}
      {showAddDeaconModal && (
        <div
          className="fixed inset-0 bg-black/70 backdrop-blur-sm z-50 flex items-center justify-center p-4 animate-fade-in"
          onClick={() => setShowAddDeaconModal(false)}
        >
          <div
            className="glass rounded-3xl w-full max-w-lg overflow-hidden shadow-2xl animate-scale-in"
            onClick={e => e.stopPropagation()}
            dir="rtl"
          >
            <div className="p-5 border-b border-white/10 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-2xl bg-purple-500/20 text-purple-300 flex items-center justify-center">
                  <Plus className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="font-bold text-white text-base">إضافة شماس جديد لـ {currentChorus.name}</h3>
                  <p className="text-xs text-slate-400">سيتم تعيين الشماس تلقائياً لهذا الخورس</p>
                </div>
              </div>
              <button
                onClick={() => setShowAddDeaconModal(false)}
                className="text-slate-400 hover:text-white"
                aria-label="إغلاق"
              >
                <X className="w-6 h-6" />
              </button>
            </div>

            <form onSubmit={handleCreateDeacon} className="p-6 space-y-4">
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">الاسم الرباعي للشماس *</label>
                <input
                  type="text"
                  required
                  value={newDeaconData.fullName}
                  onChange={e => setNewDeaconData(p => ({ ...p, fullName: e.target.value }))}
                  placeholder="مثال: بيشوي مرقس يوسف"
                  className="input-premium"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">اسم المستخدم (إنجليزي) *</label>
                  <input
                    type="text"
                    required
                    value={newDeaconData.username}
                    onChange={e => setNewDeaconData(p => ({ ...p, username: e.target.value }))}
                    placeholder="bishoy123"
                    className="input-premium"
                    dir="ltr"
                  />
                </div>
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">كلمة المرور المؤقتة *</label>
                  <div className="relative">
                    <input
                      type="text"
                      required
                      value={newDeaconData.password}
                      onChange={e => setNewDeaconData(p => ({ ...p, password: e.target.value }))}
                      placeholder="أو انقر للاستخراج التلقائي"
                      className="input-premium pl-10"
                      dir="ltr"
                    />
                    <button
                      type="button"
                      onClick={() => setNewDeaconData(p => ({ ...p, password: generatePassword(8) }))}
                      className="absolute left-2 top-1/2 -translate-y-1/2 p-1.5 rounded-lg bg-white/5 hover:bg-white/10 text-purple-300"
                      title="استخراج كلمة مرور عشوائية"
                      aria-label="توليد كلمة مرور"
                    >
                      <RefreshCw className="w-4 h-4" />
                    </button>
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">رقم هاتف الشماس</label>
                  <input
                    type="tel"
                    value={newDeaconData.ownPhone}
                    onChange={e => setNewDeaconData(p => ({ ...p, ownPhone: e.target.value }))}
                    placeholder="010..."
                    className="input-premium"
                    dir="ltr"
                  />
                </div>
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">رقم هاتف ولي الأمر</label>
                  <input
                    type="tel"
                    value={newDeaconData.parentPhone}
                    onChange={e => setNewDeaconData(p => ({ ...p, parentPhone: e.target.value }))}
                    placeholder="012..."
                    className="input-premium"
                    dir="ltr"
                  />
                </div>
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">المرحلة الدراسية / العمل</label>
                <input
                  type="text"
                  value={newDeaconData.grade}
                  onChange={e => setNewDeaconData(p => ({ ...p, grade: e.target.value }))}
                  placeholder="مثال: تانية إعدادي / كلية هندسة"
                  className="input-premium"
                />
              </div>

              {errorMsg && (
                <div className="flex items-start gap-2 bg-rose-500/10 border border-rose-500/30 text-rose-200 px-3 py-2 rounded-xl text-xs">
                  <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
                  <span className="flex-1">{errorMsg}</span>
                </div>
              )}

              <div className="pt-4 border-t border-white/10 flex items-center justify-end gap-3">
                <button
                  type="button"
                  onClick={() => setShowAddDeaconModal(false)}
                  className="px-5 py-2.5 bg-white/5 hover:bg-white/10 text-slate-300 font-bold rounded-xl text-xs"
                >
                  إلغاء
                </button>
                <button
                  type="submit"
                  disabled={creatingDeacon}
                  className="btn-glow px-6 py-2.5 rounded-xl text-xs font-bold flex items-center gap-2 disabled:opacity-60"
                >
                  {creatingDeacon && <Loader2 className="w-4 h-4 animate-spin" />}
                  حفظ وتأكيد الإضافة
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
