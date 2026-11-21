// ============================================================================
// ParentDashboard — premium, gamified view of the parent's child deacon.
// Resolves the linked child (via parentOfDeaconId or p_<username>), reads the
// child's groupId, and renders hero card + quick stats + badges + 5 tabs +
// servant contact info. All queries are scoped by the child's groupId.
// ============================================================================

import React, { useState, useEffect, useMemo, useRef } from 'react';
import {
  collection, query, where, onSnapshot, doc, getDoc, getDocs, updateDoc
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import {
  computeLevel, computeTotalXP, computeMonthPoints, computeStreak,
  checkUnlockedBadges, fireConfetti, animateNumber, getRankInfo
} from '../../lib/gamification';
import { resolveEffectiveGroupId } from '../../lib/groups';
import type {
  SubscriptionRecord, PointLog, AttendanceRecord, Quiz, QuizSubmission,
  UserData
} from '../../types';
import {
  Star, History, Trophy, User, CreditCard, CheckCircle2, AlertCircle,
  Phone, Award, Shield, HeartHandshake, Sparkles, TrendingUp, CalendarCheck,
  BarChart3, Loader2, Flame, Crown, BookOpen, FileQuestion, Cake
} from 'lucide-react';
import clsx from 'clsx';

const MONTH_NAMES_AR = [
  'يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو',
  'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'
];

type TabKey = 'points' | 'attendance' | 'subscription' | 'quizzes' | 'leaderboard';

const TABS: { key: TabKey; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { key: 'points',      label: 'نقاط ابنك',   icon: Star },
  { key: 'attendance',  label: 'الحضور',      icon: CalendarCheck },
  { key: 'subscription',label: 'الاشتراك',    icon: CreditCard },
  { key: 'quizzes',     label: 'الاختبارات',  icon: FileQuestion },
  { key: 'leaderboard', label: 'المتصدرون',  icon: Trophy },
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
// Helper: last N month keys (oldest first).
// ---------------------------------------------------------------------------
const lastNMonthKeys = (n: number): string[] => {
  const keys: string[] = [];
  const d = new Date();
  d.setDate(1);
  for (let i = n - 1; i >= 0; i--) {
    const t = new Date(d.getFullYear(), d.getMonth() - i, 1);
    const k = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, '0')}`;
    keys.push(k);
  }
  return keys;
};

// ---------------------------------------------------------------------------
// Helper: last N weeks (each entry {startDate, endDate, label}).
// ---------------------------------------------------------------------------
const lastNWeeks = (n: number): { start: Date; end: Date; label: string }[] => {
  const out: { start: Date; end: Date; label: string }[] = [];
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  // Align to start of the most recent Sunday (start of week in our calendar).
  const dayOfWeek = today.getDay(); // 0 = Sun
  const sunday = new Date(today);
  sunday.setDate(today.getDate() - dayOfWeek);
  for (let i = n - 1; i >= 0; i--) {
    const start = new Date(sunday);
    start.setDate(sunday.getDate() - i * 7);
    const end = new Date(start);
    end.setDate(start.getDate() + 6);
    out.push({
      start, end,
      label: `${start.getDate()}/${start.getMonth() + 1}`
    });
  }
  return out;
};

export const ParentDashboard = () => {
  const { userData } = useAuth();

  // Resolved child deacon id & group
  const [resolvedDeaconId, setResolvedDeaconId] = useState<string | null>(
    userData?.parentOfDeaconId || null
  );
  const [childData, setChildData] = useState<UserData | null>(null);
  const [childGroupId, setChildGroupId] = useState<string | null>(null);
  const [assistantData, setAssistantData] = useState<UserData | null>(null);
  const [groupDeacons, setGroupDeacons] = useState<UserData[]>([]);

  // Live data
  const [pointsLog, setPointsLog] = useState<PointLog[]>([]);
  const [attendanceRecords, setAttendanceRecords] = useState<AttendanceRecord[]>([]);
  const [quizSubmissions, setQuizSubmissions] = useState<QuizSubmission[]>([]);
  const [currentSubscription, setCurrentSubscription] = useState<SubscriptionRecord | null>(null);
  const [subscriptionHistory, setSubscriptionHistory] = useState<SubscriptionRecord[]>([]);
  const [monthPointsByDeacon, setMonthPointsByDeacon] = useState<Record<string, number>>({});

  // UI state
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [activeTab, setActiveTab] = useState<TabKey>('points');
  const [pointsMonthFilter, setPointsMonthFilter] = useState<string>('all');

  const now = new Date();
  const currentMonthNum = now.getMonth() + 1;
  const currentMonthName = MONTH_NAMES_AR[now.getMonth()];
  const currentYear = now.getFullYear();
  const currentMonthKey = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}`;

  // Resolve the child deacon id from the parent's username (p_<deacon>) if needed.
  useEffect(() => {
    let isMounted = true;
    async function resolveDeacon() {
      if (userData?.parentOfDeaconId) {
        setResolvedDeaconId(userData.parentOfDeaconId);
        return;
      }
      if (userData?.username && userData.username.startsWith('p_')) {
        const deaconUsername = userData.username.substring(2);
        try {
          const qDeacon = query(
            collection(db, 'users'),
            where('role', '==', 'deacon'),
            where('username', '==', deaconUsername)
          );
          const snap = await getDocs(qDeacon);
          if (!snap.empty && isMounted) {
            const deaconDoc = snap.docs[0];
            const dId = deaconDoc.id;
            setResolvedDeaconId(dId);
            if (userData.id) {
              await updateDoc(doc(db, 'users', userData.id), {
                parentOfDeaconId: dId
              }).catch(() => {});
            }
          }
        } catch (e) {
          console.error('ParentDashboard: failed to resolve deacon by username:', e);
          setError('تعذر العثور على حساب الشماس المرتبط بك.');
        }
      }
    }
    resolveDeacon();
    return () => { isMounted = false; };
  }, [userData]);

  // Subscribe to child's user doc — this is where we learn the child's groupId.
  useEffect(() => {
    if (!resolvedDeaconId) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError('');
    setChildGroupId(null);

    const unsubChild = onSnapshot(doc(db, 'users', resolvedDeaconId), async (snap) => {
      if (snap.exists()) {
        const data = { id: snap.id, ...snap.data() } as UserData;
        setChildData(data);
        setChildGroupId(data.groupId || null);

        // Fetch the assigned servant (assistant) if linked.
        if (data.assignedAssistantId) {
          try {
            const aSnap = await getDoc(doc(db, 'users', data.assignedAssistantId));
            if (aSnap.exists()) {
              setAssistantData({ id: aSnap.id, ...aSnap.data() } as UserData);
            }
          } catch (err) {
            console.error('ParentDashboard: assistant fetch failed:', err);
          }
        } else {
          setAssistantData(null);
        }
      } else {
        setChildData(null);
      }
      setLoading(false);
    }, (err) => {
      console.error('ParentDashboard: child listener failed:', err);
      setError('تعذر تحميل بيانات ابنك الشماس. حاول مرة أخرى.');
      setLoading(false);
    });

    // Live subscription status for the current month.
    const subDocId = `${resolvedDeaconId}_${currentMonthKey}`;
    const unsubSub = onSnapshot(doc(db, 'subscriptions', subDocId), (docSnap) => {
      setCurrentSubscription(docSnap.exists() ? (docSnap.data() as SubscriptionRecord) : null);
    }, (err) => {
      console.error('ParentDashboard: subscription listener failed:', err);
    });

    return () => {
      unsubChild();
      unsubSub();
    };
  }, [resolvedDeaconId, currentMonthKey]);

  // Once we know the child's groupId, subscribe to all child-scoped + group-scoped data.
  useEffect(() => {
    if (!resolvedDeaconId || !childGroupId) return;

    // Points log — child only, group-scoped (defence in depth).
    const qPoints = query(
      collection(db, 'points_log'),
      where('deaconId', '==', resolvedDeaconId),
      where('groupId', '==', childGroupId)
    );
    const unsubPoints = onSnapshot(qPoints, (snapshot) => {
      const seen = new Set<string>();
      const data: PointLog[] = [];
      snapshot.docs.forEach(d => {
        if (seen.has(d.id)) return;
        seen.add(d.id);
        data.push({ id: d.id, ...(d.data() as any) } as PointLog);
      });
      data.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime());
      setPointsLog(data);
    }, (err) => {
      console.error('ParentDashboard: points_log listener failed:', err);
      setPointsLog([]);
    });

    // Attendance records — child only, group-scoped.
    const qAttendance = query(
      collection(db, 'attendance_records'),
      where('deaconId', '==', resolvedDeaconId),
      where('groupId', '==', childGroupId)
    );
    const unsubAtt = onSnapshot(qAttendance, (snapshot) => {
      const seen = new Set<string>();
      const data: AttendanceRecord[] = [];
      snapshot.docs.forEach(d => {
        if (seen.has(d.id)) return;
        seen.add(d.id);
        data.push({ id: d.id, ...(d.data() as any) } as AttendanceRecord);
      });
      data.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime());
      setAttendanceRecords(data);
    }, (err) => {
      console.error('ParentDashboard: attendance listener failed:', err);
      setAttendanceRecords([]);
    });

    // Quiz submissions — child only.
    const qQuizSubs = query(
      collection(db, 'quiz_submissions'),
      where('deaconId', '==', resolvedDeaconId)
    );
    const unsubQuiz = onSnapshot(qQuizSubs, (snapshot) => {
      const list = snapshot.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as QuizSubmission);
      list.sort((a, b) => new Date(b.submittedAt).getTime() - new Date(a.submittedAt).getTime());
      setQuizSubmissions(list);
    }, (err) => {
      console.error('ParentDashboard: quiz_submissions listener failed:', err);
      setQuizSubmissions([]);
    });

    // All deacons in the child's group (for leaderboard + name lookups).
    const qGroupDeacons = query(
      collection(db, 'users'),
      where('role', '==', 'deacon'),
      where('groupId', '==', childGroupId)
    );
    const unsubDeacons = onSnapshot(qGroupDeacons, (snapshot) => {
      const list = snapshot.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as UserData);
      list.sort((a, b) => (a.fullName || '').localeCompare(b.fullName || ''));
      setGroupDeacons(list);
    }, (err) => {
      console.error('ParentDashboard: group deacons listener failed:', err);
      setGroupDeacons([]);
    });

    // All points_log for current month + group (for leaderboard).
    const qMonthPoints = query(
      collection(db, 'points_log'),
      where('monthKey', '==', currentMonthKey),
      where('groupId', '==', childGroupId)
    );
    const unsubMonthPts = onSnapshot(qMonthPoints, (snapshot) => {
      const totals: Record<string, number> = {};
      snapshot.docs.forEach(d => {
        const data = d.data() as PointLog;
        if (data.deaconId) {
          totals[data.deaconId] = (totals[data.deaconId] || 0) + (data.points || 0);
        }
      });
      setMonthPointsByDeacon(totals);
    }, (err) => {
      console.error('ParentDashboard: month points listener failed:', err);
      setMonthPointsByDeacon({});
    });

    return () => {
      unsubPoints();
      unsubAtt();
      unsubQuiz();
      unsubDeacons();
      unsubMonthPts();
    };
  }, [resolvedDeaconId, childGroupId, currentMonthKey]);

  // Fetch last 6 months subscription history (one-shot).
  useEffect(() => {
    if (!resolvedDeaconId) return;
    let cancelled = false;
    const monthKeys = lastNMonthKeys(6);
    Promise.all(monthKeys.map(mk => {
      const id = `${resolvedDeaconId}_${mk}`;
      return getDoc(doc(db, 'subscriptions', id))
        .then(snap => snap.exists()
          ? ({ id: snap.id, ...(snap.data() as any) }) as SubscriptionRecord
          : null)
        .catch((err) => {
          console.error('ParentDashboard: subscription history fetch failed:', err);
          return null;
        });
    })).then((records) => {
      if (cancelled) return;
      const filtered = records.filter((r): r is SubscriptionRecord => r !== null);
      filtered.sort((a, b) => (b.monthKey || '').localeCompare(a.monthKey || ''));
      setSubscriptionHistory(filtered);
    });
    return () => { cancelled = true; };
  }, [resolvedDeaconId]);

  // ---------------------------------------------------------------------
  // Computed values
  // ---------------------------------------------------------------------
  const totalXP = useMemo(() => computeTotalXP(pointsLog), [pointsLog]);
  const levelInfo = useMemo(() => computeLevel(totalXP), [totalXP]);
  const monthPoints = useMemo(
    () => computeMonthPoints(pointsLog, currentMonthKey),
    [pointsLog, currentMonthKey]
  );

  const streakInfo = useMemo(() => {
    const dates = attendanceRecords
      .map(r => r.date)
      .filter(Boolean)
      .map(d => d.slice(0, 10));
    return computeStreak(dates);
  }, [attendanceRecords]);

  const leaderboard = useMemo(() => {
    return groupDeacons
      .map(d => ({
        id: d.id,
        name: d.fullName || d.username || 'شماس',
        points: monthPointsByDeacon[d.id] || 0,
        photoUrl: d.photoUrl
      }))
      .sort((a, b) => b.points - a.points);
  }, [groupDeacons, monthPointsByDeacon]);

  const childRank = useMemo(() => {
    const idx = leaderboard.findIndex(l => l.id === resolvedDeaconId);
    return idx >= 0 ? idx + 1 : null;
  }, [leaderboard, resolvedDeaconId]);

  const unlockedBadges = useMemo(() => {
    const passedQuizCount = quizSubmissions.filter(s => s.passed).length;
    const perfectQuizCount = quizSubmissions.filter(s => s.percentage >= 100).length;
    const subscriptionMonthsPaid = subscriptionHistory.filter(s => s.paid).length;
    const top3Ranks = 0; // not directly known at this layer; conservative default
    return checkUnlockedBadges({
      totalXP,
      attendanceCount: attendanceRecords.length,
      attendanceStreak: streakInfo.current,
      quizPassedCount: passedQuizCount,
      perfectQuizCount,
      subscriptionMonthsPaid,
      top3Ranks,
      afteqadCompleted: 0,
      hymnsClasses: 0,
      hasBirthdayGreeting: false,
    });
  }, [totalXP, attendanceRecords, streakInfo, quizSubmissions, subscriptionHistory]);

  // Birthday detection — used for a festive hero accent.
  const isBirthdayToday = useMemo(() => {
    if (!childData?.birthDate) return false;
    const clean = childData.birthDate.trim();
    let bDay = 0, bMonth = 0;
    if (clean.includes('-')) {
      const parts = clean.split('-');
      if (parts.length === 3) {
        if (parts[0].length === 4) {
          bMonth = parseInt(parts[1], 10);
          bDay = parseInt(parts[2], 10);
        } else {
          bDay = parseInt(parts[0], 10);
          bMonth = parseInt(parts[1], 10);
        }
      }
    } else if (clean.includes('/')) {
      const parts = clean.split('/');
      if (parts.length === 3) {
        bDay = parseInt(parts[0], 10);
        bMonth = parseInt(parts[1], 10);
      }
    }
    return bDay === now.getDate() && bMonth === currentMonthNum;
  }, [childData, now, currentMonthNum]);

  // Fire confetti once on first load if there's a birthday.
  useEffect(() => {
    if (isBirthdayToday) {
      fireConfetti(60);
    }
  }, [isBirthdayToday]);

  // Attendance rate for last 8 weeks (used by attendance tab + sparkline).
  const attendanceByWeek = useMemo(() => {
    const weeks = lastNWeeks(8);
    return weeks.map(w => {
      const count = attendanceRecords.filter(r => {
        const d = r.date ? new Date(r.date) : null;
        if (!d) return false;
        return d >= w.start && d <= new Date(w.end.getTime() + 86399999);
      }).length;
      return { ...w, count };
    });
  }, [attendanceRecords]);

  const attendanceRate = useMemo(() => {
    const expected = 6; // ~6 sessions per month
    const last4Weeks = attendanceByWeek.slice(-4).reduce((s, w) => s + w.count, 0);
    return Math.min(100, Math.round((last4Weeks / expected) * 100));
  }, [attendanceByWeek]);

  const filteredPoints = useMemo(() => {
    if (pointsMonthFilter === 'all') return pointsLog.slice(0, 20);
    return pointsLog.filter(p => p.monthKey === pointsMonthFilter).slice(0, 20);
  }, [pointsLog, pointsMonthFilter]);

  const availableMonthKeys = useMemo(() => {
    const set = new Set<string>(pointsLog.map(p => p.monthKey));
    return Array.from(set).sort().reverse();
  }, [pointsLog]);

  // Stats for the quick-stats row.
  const quickStats = [
    {
      label: 'نقاط الشهر',
      value: monthPoints,
      icon: TrendingUp,
      color: 'gold' as const,
      suffix: ' نقطة'
    },
    {
      label: 'إجمالي XP',
      value: totalXP,
      icon: Sparkles,
      color: 'purple' as const,
      suffix: ' XP'
    },
    {
      label: 'تتابع الحضور',
      value: streakInfo.current,
      icon: Flame,
      color: 'rose' as const,
      suffix: ' قداس'
    },
    {
      label: 'ترتيب الخورس',
      value: childRank || 0,
      icon: Trophy,
      color: 'emerald' as const,
      suffix: childRank ? `/${leaderboard.length}` : ''
    },
  ];

  // ---------------------------------------------------------------------
  // Loading state
  // ---------------------------------------------------------------------
  if (loading) {
    return (
      <div className="flex flex-col items-center justify-center min-h-[60vh] gap-3 text-center">
        <Loader2 className="w-10 h-10 text-[var(--color-gold)] animate-spin" />
        <p className="text-sm text-[var(--color-text-muted)]">
          جاري تحميل بيانات ابنك الشماس…
        </p>
      </div>
    );
  }

  // ---------------------------------------------------------------------
  // Empty state — no linked deacon
  // ---------------------------------------------------------------------
  if (!resolvedDeaconId || !childData) {
    return (
      <div className="max-w-md mx-auto p-4 md:p-6">
        <div className="card-premium p-8 text-center animate-fade-in-up">
          <div className="w-16 h-16 mx-auto rounded-full bg-[rgba(244,63,94,0.15)] flex items-center justify-center mb-4 animate-pulse-glow">
            <AlertCircle className="w-8 h-8 text-[var(--color-rose)]" />
          </div>
          <h2 className="text-xl font-black text-[var(--color-text)] mb-2">
            لم يتم ربط حسابك بابن شماس
          </h2>
          <p className="text-sm text-[var(--color-text-muted)] leading-relaxed">
            لم يتم ربط حسابك بابن شماس بعد. تواصل مع الخادم.
          </p>
        </div>
      </div>
    );
  }

  const childName = childData.fullName || childData.username || 'ابنك الشماس';
  const rankInfo = getRankInfo(levelInfo.rank);
  const effectiveGroupId = childGroupId || resolveEffectiveGroupId(userData);

  return (
    <div className="max-w-5xl mx-auto p-4 md:p-6 space-y-6">
      {/* Error banner */}
      {error && (
        <div className="card-premium p-4 flex items-center gap-3 border-l-4 border-l-[var(--color-rose)] animate-fade-in">
          <AlertCircle className="w-5 h-5 text-[var(--color-rose)] shrink-0" />
          <p className="text-sm text-[var(--color-text)]">{error}</p>
        </div>
      )}

      {/* ---------------------------------------------------------------- */}
      {/* HERO CARD                                                        */}
      {/* ---------------------------------------------------------------- */}
      <div
        className="card-premium p-6 md:p-8 animate-fade-in-up"
        style={{ background: `linear-gradient(135deg, ${levelInfo.level.color}22 0%, rgba(26,35,72,0.9) 60%)` }}
      >
        <div className="flex flex-col md:flex-row items-start md:items-center gap-5">
          {/* Avatar + level ring */}
          <div className="relative shrink-0">
            <div
              className="w-24 h-24 md:w-28 md:h-28 rounded-full flex items-center justify-center text-4xl font-black shadow-lg animate-float"
              style={{
                background: `linear-gradient(135deg, ${levelInfo.level.color}, ${levelInfo.level.color}99)`,
                boxShadow: `0 0 30px ${rankInfo.glow}, 0 0 60px ${rankInfo.glow}`,
              }}
            >
              {childData.photoUrl ? (
                <img src={childData.photoUrl} alt={childName} className="w-full h-full rounded-full object-cover" />
              ) : (
                <span className="text-white">{childName.charAt(0)}</span>
              )}
            </div>
            <div
              className="absolute -bottom-2 -right-2 px-2.5 py-1 rounded-full text-xs font-black flex items-center gap-1 glass-soft border-2"
              style={{ borderColor: levelInfo.level.color, color: levelInfo.level.color }}
            >
              <Shield className="w-3 h-3" />
              مستوى {levelInfo.level.level}
            </div>
          </div>

          {/* Hero info */}
          <div className="flex-1 min-w-0">
            <div className="flex items-center gap-2 flex-wrap mb-1">
              <span className="badge-glow">
                <Sparkles className="w-3 h-3" />
                لوحة الأهل
              </span>
              <span
                className="badge-gold"
                style={{ color: levelInfo.level.color, borderColor: `${levelInfo.level.color}55`, background: `${levelInfo.level.color}22` }}
              >
                {levelInfo.level.icon} {levelInfo.level.title}
              </span>
              <span className="badge-emerald">
                <Shield className="w-3 h-3" />
                {rankInfo.name}
              </span>
              {isBirthdayToday && (
                <span className="badge-rose animate-bounce-soft">
                  <Cake className="w-3 h-3" />
                  عيد ميلاد مبارك
                </span>
              )}
            </div>

            <h1 className="text-2xl md:text-3xl font-black text-[var(--color-text)] mb-1 leading-tight">
              تقدم {childData.gender === 'female' ? 'ابنتك' : 'ابنك'}{' '}
              <span className="text-gradient-gold">{childName}</span>
            </h1>
            <p className="text-xs text-[var(--color-text-muted)] mb-3">
              الخورس: {effectiveGroupId} • تحديث مباشر
            </p>

            {/* XP progress */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="text-[var(--color-text-muted)] font-bold">
                  {levelInfo.nextLevel
                    ? `${levelInfo.xpIntoLevel.toLocaleString('ar-EG')} / ${levelInfo.xpForNextLevel.toLocaleString('ar-EG')} XP للمستوى التالي`
                    : 'أعلى مستوى محقق ✨'}
                </span>
                <span className="font-black" style={{ color: levelInfo.level.color }}>
                  {Math.round(levelInfo.progressPercent)}%
                </span>
              </div>
              <div className="progress-track h-3">
                <div
                  className="progress-fill-gold"
                  style={{ width: `${levelInfo.progressPercent}%` }}
                />
              </div>
              {levelInfo.nextLevel && (
                <p className="text-[11px] text-[var(--color-text-subtle)]">
                  التالي: <span className="font-bold">{levelInfo.nextLevel.icon} {levelInfo.nextLevel.title}</span>{' '}
                  ({levelInfo.nextLevel.minXp.toLocaleString('ar-EG')} XP)
                </p>
              )}
            </div>
          </div>

          {/* Right-side total XP circle */}
          <div className="hidden md:flex flex-col items-center shrink-0">
            <div className="text-4xl font-black text-gradient-gold">
              <AnimatedNumber value={totalXP} />
            </div>
            <span className="text-xs text-[var(--color-text-muted)] font-bold mt-0.5">إجمالي XP</span>
          </div>
        </div>
      </div>

      {/* ---------------------------------------------------------------- */}
      {/* QUICK STATS ROW                                                  */}
      {/* ---------------------------------------------------------------- */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        {quickStats.map((stat, idx) => {
          const Icon = stat.icon;
          const colorMap: Record<string, string> = {
            gold:    'var(--color-gold)',
            purple:  'var(--color-purple)',
            rose:    'var(--color-rose)',
            emerald: 'var(--color-emerald)',
          };
          const color = colorMap[stat.color];
          return (
            <div
              key={stat.label}
              className={clsx('card-premium p-4 animate-fade-in-up', `stagger-${Math.min(idx + 1, 6)}`)}
            >
              <div
                className="w-9 h-9 rounded-xl flex items-center justify-center mb-2"
                style={{ background: `${color}22`, color }}
              >
                <Icon className="w-5 h-5" />
              </div>
              <div className="text-2xl font-black text-[var(--color-text)]">
                <AnimatedNumber value={stat.value} suffix={stat.suffix} />
              </div>
              <div className="text-xs text-[var(--color-text-muted)] font-bold mt-0.5">
                {stat.label}
              </div>
            </div>
          );
        })}
      </div>

      {/* ---------------------------------------------------------------- */}
      {/* BADGES ROW                                                       */}
      {/* ---------------------------------------------------------------- */}
      <div className="card-premium p-5 animate-fade-in-up">
        <div className="flex items-center justify-between mb-3">
          <div className="flex items-center gap-2">
            <Award className="w-5 h-5 text-[var(--color-gold)]" />
            <h3 className="font-black text-[var(--color-text)]">أوسمة ابنك</h3>
          </div>
          <span className="badge-gold">
            {unlockedBadges.length} مكتمل
          </span>
        </div>

        {unlockedBadges.length === 0 ? (
          <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
            لا توجد أوسمة محققة بعد — استمر في التشجيع، الأوسمة ستُفتح تلقائياً.
          </div>
        ) : (
          <div className="flex gap-3 overflow-x-auto no-scrollbar pb-2">
            {unlockedBadges.map((b, idx) => (
              <div
                key={b.id}
                className={clsx('glass-soft p-3 rounded-2xl text-center min-w-[110px] animate-scale-in', `stagger-${Math.min(idx + 1, 6)}`)}
                style={{ borderColor: `${b.color}55` }}
              >
                <div
                  className="w-12 h-12 mx-auto rounded-full flex items-center justify-center text-2xl mb-2 animate-bounce-soft"
                  style={{ background: `${b.color}22`, boxShadow: `0 0 16px ${b.color}66` }}
                >
                  {b.icon}
                </div>
                <div className="text-xs font-black text-[var(--color-text)] leading-tight">{b.name}</div>
                <div className="text-[10px] text-[var(--color-text-muted)] mt-0.5 leading-tight">{b.description}</div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* ---------------------------------------------------------------- */}
      {/* TAB NAVIGATION                                                   */}
      {/* ---------------------------------------------------------------- */}
      <div className="glass rounded-2xl p-1.5 flex gap-1 overflow-x-auto no-scrollbar">
        {TABS.map(tab => {
          const Icon = tab.icon;
          const active = activeTab === tab.key;
          return (
            <button
              key={tab.key}
              onClick={() => setActiveTab(tab.key)}
              className={clsx(
                'flex-1 min-w-[110px] px-3 py-2.5 rounded-xl text-xs font-black flex items-center justify-center gap-1.5 transition-all',
                active
                  ? 'btn-glow'
                  : 'text-[var(--color-text-muted)] hover:text-[var(--color-text)] hover:bg-white/5'
              )}
            >
              <Icon className="w-4 h-4" />
              {tab.label}
            </button>
          );
        })}
      </div>

      {/* ---------------------------------------------------------------- */}
      {/* TAB CONTENT                                                     */}
      {/* ---------------------------------------------------------------- */}

      {/* POINTS TAB */}
      {activeTab === 'points' && (
        <div className="space-y-4 animate-fade-in">
          {/* Summary card */}
          <div className="card-premium p-5 flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-xs text-[var(--color-text-muted)] font-bold">مجموع نقاط شهر {currentMonthName}</p>
              <p className="text-3xl font-black text-gradient-gold">
                +<AnimatedNumber value={monthPoints} />
              </p>
            </div>
            <div>
              <p className="text-xs text-[var(--color-text-muted)] font-bold">إجمالي النقاط (للتاريخ)</p>
              <p className="text-3xl font-black text-gradient-purple">
                <AnimatedNumber value={totalXP} />
              </p>
            </div>
            <div className="flex flex-col gap-1">
              <label className="text-xs text-[var(--color-text-muted)] font-bold">فلترة بالشهر</label>
              <select
                value={pointsMonthFilter}
                onChange={(e) => setPointsMonthFilter(e.target.value)}
                className="input-premium !py-2 !px-3 !w-auto min-w-[160px]"
              >
                <option value="all">كل الأشهر</option>
                {availableMonthKeys.map(mk => (
                  <option key={mk} value={mk}>{mk}</option>
                ))}
              </select>
            </div>
          </div>

          {/* Points list */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-3">
              <History className="w-5 h-5 text-[var(--color-purple)]" />
              <h3 className="font-black text-[var(--color-text)]">آخر النقاط (20)</h3>
            </div>
            {filteredPoints.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                لا توجد سجلات نقاط بعد لهذا الابن.
              </div>
            ) : (
              <div className="space-y-2">
                {filteredPoints.map((log) => {
                  const positive = log.points > 0;
                  return (
                    <div
                      key={log.id}
                      className="glass-soft rounded-xl p-3 flex items-center justify-between gap-3"
                    >
                      <div className="min-w-0">
                        <p className="text-sm font-bold text-[var(--color-text)] truncate">{log.reason}</p>
                        <p className="text-[11px] text-[var(--color-text-subtle)] mt-0.5">
                          {new Date(log.date).toLocaleDateString('ar-EG', {
                            day: 'numeric', month: 'long', year: 'numeric'
                          })}
                        </p>
                      </div>
                      <span
                        className={clsx(
                          'px-3 py-1.5 rounded-full text-sm font-black shrink-0',
                          positive ? 'badge-emerald' : 'badge-rose'
                        )}
                      >
                        {positive ? '+' : ''}{log.points.toLocaleString('ar-EG')}
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ATTENDANCE TAB */}
      {activeTab === 'attendance' && (
        <div className="space-y-4 animate-fade-in">
          {/* Attendance rate card */}
          <div className="card-premium p-5">
            <div className="flex items-center justify-between mb-2">
              <div className="flex items-center gap-2">
                <CalendarCheck className="w-5 h-5 text-[var(--color-emerald)]" />
                <h3 className="font-black text-[var(--color-text)]">معدل الحضور (آخر 4 أسابيع)</h3>
              </div>
              <span className="badge-emerald text-lg font-black">
                {attendanceRate}%
              </span>
            </div>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${attendanceRate}%` }}
              />
            </div>
            <p className="text-xs text-[var(--color-text-muted)] mt-2">
              إجمالي سجلات الحضور: <span className="font-bold text-[var(--color-text)]">{attendanceRecords.length.toLocaleString('ar-EG')}</span> •
              أطول تتابع: <span className="font-bold text-[var(--color-text)]">{streakInfo.longest.toLocaleString('ar-EG')}</span> قداس
            </p>
          </div>

          {/* Calendar of last 8 weeks */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-3">
              <BarChart3 className="w-5 h-5 text-[var(--color-sky)]" />
              <h3 className="font-black text-[var(--color-text)]">تقويم آخر 8 أسابيع</h3>
            </div>
            <div className="grid grid-cols-8 gap-2">
              {attendanceByWeek.map((w, idx) => (
                <div key={idx} className="text-center">
                  <div className="text-[10px] text-[var(--color-text-subtle)] mb-1">{w.label}</div>
                  <div className="h-16 rounded-lg flex items-end justify-center pb-1"
                    style={{ background: w.count > 0 ? `rgba(16,185,129,${Math.min(0.3 + w.count * 0.2, 1)})` : 'rgba(255,255,255,0.05)' }}
                    title={`${w.count} حضور`}
                  >
                    <span className={clsx('text-xs font-black', w.count > 0 ? 'text-white' : 'text-[var(--color-text-subtle)]')}>
                      {w.count}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Recent attendance */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-3">
              <History className="w-5 h-5 text-[var(--color-emerald)]" />
              <h3 className="font-black text-[var(--color-text)]">آخر سجلات الحضور</h3>
            </div>
            {attendanceRecords.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                لا توجد سجلات حضور بعد.
              </div>
            ) : (
              <div className="space-y-2">
                {attendanceRecords.slice(0, 12).map(r => (
                  <div key={r.id} className="glass-soft rounded-xl p-3 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-2">
                      <CheckCircle2 className="w-4 h-4 text-[var(--color-emerald)] shrink-0" />
                      <div>
                        <p className="text-sm font-bold text-[var(--color-text)]">{r.activityName || 'قداس'}</p>
                        <p className="text-[11px] text-[var(--color-text-subtle)]">
                          {new Date(r.date).toLocaleDateString('ar-EG', {
                            weekday: 'long', day: 'numeric', month: 'long'
                          })}
                        </p>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* SUBSCRIPTION TAB */}
      {activeTab === 'subscription' && (
        <div className="space-y-4 animate-fade-in">
          {/* Current month status */}
          <div className="card-premium p-5">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-2">
                <CreditCard className="w-5 h-5 text-[var(--color-gold)]" />
                <h3 className="font-black text-[var(--color-text)]">
                  اشتراك شهر {currentMonthName} {currentYear}
                </h3>
              </div>
              {currentSubscription?.paid ? (
                <span className="badge-emerald">
                  <CheckCircle2 className="w-3 h-3" /> مدفوع
                </span>
              ) : (
                <span className="badge-rose">
                  <AlertCircle className="w-3 h-3" /> غير مدفوع
                </span>
              )}
            </div>
            {currentSubscription?.paid && (
              <p className="text-xs text-[var(--color-text-muted)]">
                تم السداد بواسطة: <span className="font-bold text-[var(--color-text)]">{currentSubscription.recordedByName || 'الخادم'}</span> •
                التاريخ: <span className="font-bold text-[var(--color-text)]">{currentSubscription.paidAt ? new Date(currentSubscription.paidAt).toLocaleDateString('ar-EG') : '—'}</span>
              </p>
            )}
          </div>

          {/* Payment history */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-3">
              <History className="w-5 h-5 text-[var(--color-purple)]" />
              <h3 className="font-black text-[var(--color-text)]">سجل الاشتراكات (آخر 6 أشهر)</h3>
            </div>
            <div className="grid grid-cols-2 md:grid-cols-3 gap-3">
              {lastNMonthKeys(6).reverse().map(mk => {
                const rec = subscriptionHistory.find(s => s.monthKey === mk);
                const paid = !!rec?.paid;
                const [y, m] = mk.split('-');
                const monthName = MONTH_NAMES_AR[(parseInt(m, 10) - 1)] || mk;
                return (
                  <div
                    key={mk}
                    className={clsx(
                      'rounded-2xl p-3 text-center border',
                      paid ? 'border-[var(--color-emerald)] bg-[rgba(16,185,129,0.12)]' : 'border-[var(--color-border)] bg-[rgba(255,255,255,0.03)]'
                    )}
                  >
                    <div className="text-xs text-[var(--color-text-muted)] font-bold">{monthName} {y}</div>
                    <div className="my-2">
                      {paid ? (
                        <CheckCircle2 className="w-7 h-7 mx-auto text-[var(--color-emerald)]" />
                      ) : (
                        <AlertCircle className="w-7 h-7 mx-auto text-[var(--color-text-subtle)]" />
                      )}
                    </div>
                    <div className={clsx('text-xs font-black', paid ? 'text-[var(--color-emerald)]' : 'text-[var(--color-text-muted)]')}>
                      {paid ? 'مدفوع' : 'غير مدفوع'}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      )}

      {/* QUIZZES TAB */}
      {activeTab === 'quizzes' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-3">
              <FileQuestion className="w-5 h-5 text-[var(--color-purple)]" />
              <h3 className="font-black text-[var(--color-text)]">اختبارات ابنك</h3>
            </div>
            {quizSubmissions.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                لم يُقدّم ابنك أي اختبارات بعد.
              </div>
            ) : (
              <div className="space-y-2">
                {quizSubmissions.map(sub => {
                  const pct = Math.round(sub.percentage);
                  return (
                    <div key={sub.id} className="glass-soft rounded-xl p-3">
                      <div className="flex items-start justify-between gap-3 mb-2">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2 flex-wrap">
                            <BookOpen className="w-4 h-4 text-[var(--color-sky)] shrink-0" />
                            <p className="text-sm font-bold text-[var(--color-text)] truncate">{sub.quizTitle}</p>
                          </div>
                          <p className="text-[11px] text-[var(--color-text-subtle)] mt-0.5">
                            {new Date(sub.submittedAt).toLocaleDateString('ar-EG', {
                              day: 'numeric', month: 'long', year: 'numeric'
                            })}
                          </p>
                        </div>
                        <span className={clsx('px-2.5 py-1 rounded-full text-xs font-black', sub.passed ? 'badge-emerald' : 'badge-rose')}>
                          {sub.passed ? 'ناجح' : 'لم يجتز'}
                        </span>
                      </div>
                      <div className="flex items-center justify-between gap-3">
                        <div className="flex-1">
                          <div className="progress-track h-2">
                            <div
                              className={clsx('progress-fill', sub.passed ? '' : 'progress-fill-rose')}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                        <div className="flex items-center gap-2 text-xs">
                          <span className="text-[var(--color-text-muted)]">النتيجة:</span>
                          <span className="font-black text-[var(--color-text)]">{pct}%</span>
                          {sub.pointsAwarded > 0 && (
                            <span className="badge-gold">+{sub.pointsAwarded.toLocaleString('ar-EG')} نقطة</span>
                          )}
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

      {/* LEADERBOARD TAB */}
      {activeTab === 'leaderboard' && (
        <div className="space-y-4 animate-fade-in">
          <div className="card-premium p-5">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-2">
                <Trophy className="w-5 h-5 text-[var(--color-gold)]" />
                <h3 className="font-black text-[var(--color-text)]">متصدروا الخورس</h3>
              </div>
              {childRank && (
                <span className="badge-gold">
                  ترتيب ابنك: #{childRank.toLocaleString('ar-EG')}
                </span>
              )}
            </div>

            {leaderboard.length === 0 ? (
              <div className="text-center py-6 text-sm text-[var(--color-text-muted)]">
                لا يوجد شمامسة في هذا الخورس بعد.
              </div>
            ) : (
              <div className="space-y-2">
                {leaderboard.slice(0, 10).map((entry, idx) => {
                  const isChild = entry.id === resolvedDeaconId;
                  const rank = idx + 1;
                  return (
                    <div
                      key={entry.id}
                      className={clsx(
                        'rounded-xl p-3 flex items-center gap-3 transition-all',
                        isChild ? 'animate-ring-pulse' : ''
                      )}
                      style={{
                        background: isChild
                          ? 'linear-gradient(135deg, rgba(245,194,66,0.18), rgba(139,92,246,0.12))'
                          : 'rgba(255,255,255,0.04)',
                        border: isChild ? '1.5px solid var(--color-gold)' : '1px solid rgba(255,255,255,0.05)'
                      }}
                    >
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
                      <div className="flex-1 min-w-0 flex items-center gap-2">
                        {entry.photoUrl ? (
                          <img src={entry.photoUrl} alt="" className="w-7 h-7 rounded-full object-cover shrink-0" />
                        ) : (
                          <div className="w-7 h-7 rounded-full bg-white/10 flex items-center justify-center text-xs font-bold shrink-0">
                            {entry.name.charAt(0)}
                          </div>
                        )}
                        <p className="text-sm font-bold text-[var(--color-text)] truncate">
                          {entry.name}
                          {isChild && <span className="text-[var(--color-gold)] mr-1"> (ابنك)</span>}
                        </p>
                      </div>
                      <span className="text-sm font-black text-gradient-gold shrink-0">
                        {entry.points.toLocaleString('ar-EG')}
                      </span>
                    </div>
                  );
                })}
                {childRank && childRank > 10 && (
                  <div className="text-center text-xs text-[var(--color-text-muted)] py-2">
                    ترتيب ابنك الكامل: <span className="font-black text-[var(--color-gold)]">#{childRank.toLocaleString('ar-EG')}</span> من {leaderboard.length.toLocaleString('ar-EG')}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* ---------------------------------------------------------------- */}
      {/* CONTACT INFO CARD                                                */}
      {/* ---------------------------------------------------------------- */}
      <div className="card-premium p-5 animate-fade-in-up">
        <div className="flex items-center gap-2 mb-3">
          <HeartHandshake className="w-5 h-5 text-[var(--color-rose)]" />
          <h3 className="font-black text-[var(--color-text)]">بيانات الخادم والخورس</h3>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {/* Assistant */}
          <div className="glass-soft rounded-xl p-3 flex items-center gap-3">
            <div className="w-10 h-10 rounded-full bg-[var(--color-purple)] flex items-center justify-center shrink-0">
              <User className="w-5 h-5 text-white" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="text-[11px] text-[var(--color-text-muted)] font-bold">الخادم المسؤول</p>
              <p className="text-sm font-black text-[var(--color-text)] truncate">
                {assistantData?.fullName || 'لم يُعيَّن خادم بعد'}
              </p>
            </div>
            {assistantData?.ownPhone && (
              <a
                href={`https://wa.me/${assistantData.ownPhone.replace(/[^0-9]/g, '')}`}
                target="_blank"
                rel="noopener noreferrer"
                className="btn-emerald px-3 py-1.5 rounded-lg text-xs flex items-center gap-1.5 shrink-0"
              >
                <Phone className="w-3.5 h-3.5" />
                واتساب
              </a>
            )}
          </div>

          {/* Chorus */}
          <div className="glass-soft rounded-xl p-3 flex items-center gap-3">
            <div className="w-10 h-10 rounded-full bg-[var(--color-gold)] flex items-center justify-center shrink-0">
              <Shield className="w-5 h-5 text-[#1a1a1a]" />
            </div>
            <div className="min-w-0 flex-1">
              <p className="text-[11px] text-[var(--color-text-muted)] font-bold">الخورس</p>
              <p className="text-sm font-black text-[var(--color-text)] truncate">
                {effectiveGroupId}
              </p>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
