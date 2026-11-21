import React, { useState, useEffect, useMemo, useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import { collection, query, where, onSnapshot, doc, getDoc, getDocs, addDoc, updateDoc } from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { computeLevel, computeTotalXP, computeMonthPoints, computeStreak, checkUnlockedBadges, fireConfetti, animateNumber, getRankInfo, LEVEL_PROGRESSION, BADGES } from '../../lib/gamification';
import { resolveEffectiveGroupId } from '../../lib/groups';
import { SubscriptionRecord, UserLevel, PointLog, AttendanceRecord, Quiz, QuizSubmission, StudyMaterial, GroupCompetition, GroupCompetitionParticipant, UserData } from '../../types';
import { DEFAULT_LEVELS, calculateDeaconLevel } from '../../utils/levels';
import { subscribeSystemSettings } from '../../utils/systemSettings';
import { getLiturgicalWeekKey, getLiturgicalWeekRange } from '../../utils/afetqadHelper';
import { Star, History, PlusCircle, Trophy, User, X, Loader2, Phone, CheckCircle, CreditCard, Cake, Sparkles, Flame, Shield, Award, ChevronRight, Calendar, ArrowUpRight, CheckCircle2, AlertCircle, HeartHandshake, Clock, Crown, Zap, BookOpen, FileQuestion, Users, TrendingUp, Medal, Target, Layers } from 'lucide-react';
import clsx from 'clsx';

// ---------------------------------------------------------------------------
// Helpers & constants
// ---------------------------------------------------------------------------
const MONTH_NAMES_AR = [
  'يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو',
  'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'
];

const SUBJECT_INFO: Record<string, { name: string; icon: string; color: string }> = {
  hymns:     { name: 'الألحان',          icon: '🎵', color: '#D946EF' },
  rituals:   { name: 'الطقس',            icon: '⛪', color: '#F59E0B' },
  coptic:    { name: 'اللغة القبطية',    icon: '📜', color: '#0EA5E9' },
  bible:     { name: 'الكتاب المقدس',    icon: '📖', color: '#10B981' },
  creed:     { name: 'الإيمان المسيحي',  icon: '✝️', color: '#8B5CF6' },
  patrology: { name: 'آباء الكنيسة',     icon: '📚', color: '#A855F7' },
  spiritual: { name: 'روحيات',           icon: '🙏', color: '#F43F5E' },
};

const TABS = [
  { id: 'points',       label: 'نقاطي',           icon: Star },
  { id: 'attendance',   label: 'الحضور',          icon: Calendar },
  { id: 'quizzes',      label: 'الاختبارات',      icon: Target },
  { id: 'study',        label: 'المواد الدراسية', icon: BookOpen },
  { id: 'leaderboard',  label: 'المتصدرون',       icon: Crown },
  { id: 'competitions', label: 'المسابقات',       icon: Trophy },
] as const;

type TabId = typeof TABS[number]['id'];

interface CompetitionInfo {
  id: string;
  name: string;
  description?: string;
  startDate?: string;
  endDate?: string;
  scoringMode?: 'sum' | 'average_per_deacon';
  score: number;
  rank: number | null;
  totalGroups: number;
  isParticipating: boolean;
  topParticipants?: Array<{ groupId: string; groupName: string; score: number; rank: number }>;
}

interface LeaderboardEntry {
  id: string;
  fullName: string;
  photoUrl?: string;
  totalXP: number;
  monthPoints: number;
  levelNumber: number;
  levelTitle: string;
  levelIcon: string;
  levelColor: string;
  isMe: boolean;
}

const formatArDate = (iso: string) => {
  try {
    return new Date(iso).toLocaleDateString('ar-EG', {
      weekday: 'long', year: 'numeric', month: 'short', day: 'numeric'
    });
  } catch { return iso; }
};

const formatArDateShort = (iso: string) => {
  try {
    return new Date(iso).toLocaleDateString('ar-EG', {
      month: 'short', day: 'numeric'
    });
  } catch { return iso; }
};

// Returns the last N Sundays as Date objects (including today if today is Sunday).
const getLastNSundays = (n: number): Date[] => {
  const sundays: Date[] = [];
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  // Find the most recent Sunday (including today).
  const dayOfWeek = today.getDay(); // 0 = Sunday
  const mostRecentSunday = new Date(today);
  mostRecentSunday.setDate(today.getDate() - dayOfWeek);
  for (let i = 0; i < n; i++) {
    const d = new Date(mostRecentSunday);
    d.setDate(mostRecentSunday.getDate() - i * 7);
    sundays.push(d);
  }
  // Return oldest -> newest for left-to-right display (RTL: newest first)
  return sundays.reverse();
};

const isSameDay = (a: Date, b: Date) =>
  a.getFullYear() === b.getFullYear() &&
  a.getMonth() === b.getMonth() &&
  a.getDate() === b.getDate();

// Check if `target` falls within ±2 days of `sunday`.
const isWithinAttendanceWindow = (target: Date, sunday: Date) => {
  const t = new Date(target); t.setHours(0, 0, 0, 0);
  const s = new Date(sunday); s.setHours(0, 0, 0, 0);
  const diff = Math.abs(t.getTime() - s.getTime()) / (1000 * 60 * 60 * 24);
  return diff <= 2;
};

// ---------------------------------------------------------------------------
// Component
// ---------------------------------------------------------------------------
export const DeaconDashboard = () => {
  const { userData } = useAuth();
  const navigate = useNavigate();

  // --- Live data state ---
  const [pointsLog, setPointsLog] = useState<PointLog[]>([]);
  const [groupPointsLog, setGroupPointsLog] = useState<PointLog[]>([]);
  const [attendanceRecords, setAttendanceRecords] = useState<AttendanceRecord[]>([]);
  const [subscription, setSubscription] = useState<SubscriptionRecord | null>(null);
  const [activities, setActivities] = useState<any[]>([]);
  const [levelsList, setLevelsList] = useState<UserLevel[]>(DEFAULT_LEVELS);
  const [afetqadTasks, setAfetqadTasks] = useState<any[]>([]);
  const [afteqadCallPoints, setAfteqadCallPoints] = useState<number>(50);
  const [quizzes, setQuizzes] = useState<Quiz[]>([]);
  const [quizSubmissions, setQuizSubmissions] = useState<QuizSubmission[]>([]);
  const [studyMaterials, setStudyMaterials] = useState<StudyMaterial[]>([]);
  const [competitions, setCompetitions] = useState<CompetitionInfo[]>([]);
  const [groupDeacons, setGroupDeacons] = useState<UserData[]>([]);

  // --- UI state ---
  const [activeTab, setActiveTab] = useState<TabId>('points');
  const [pointsMonthFilter, setPointsMonthFilter] = useState<string>('all');
  const [expandedSubjects, setExpandedSubjects] = useState<Record<string, boolean>>({});
  const [isModalOpen, setIsModalOpen] = useState(false);
  const [selectedActivity, setSelectedActivity] = useState('');
  const [requestNotes, setRequestNotes] = useState('');
  const [requestLoading, setRequestLoading] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');
  const [toastMsg, setToastMsg] = useState<{ text: string; icon: string } | null>(null);

  // --- Animated XP counter ---
  const [animatedXp, setAnimatedXp] = useState(0);
  const prevXpRef = useRef(0);

  // --- One-shot confetti refs ---
  const levelUpCheckedRef = useRef(false);
  const badgesCheckedRef = useRef(false);
  const toastTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // --- Derived constants ---
  const effectiveGroupId = resolveEffectiveGroupId(userData);
  const now = new Date();
  const currentMonthNum = now.getMonth() + 1;
  const currentMonthName = MONTH_NAMES_AR[now.getMonth()];
  const currentYear = now.getFullYear();
  const currentMonthKey = `${currentYear}-${String(currentMonthNum).padStart(2, '0')}`;

  // Birthday today?
  const isBirthdayToday = useMemo(() => {
    if (!userData?.birthDate) return false;
    const clean = userData.birthDate.trim();
    let bDay = 0, bMonth = 0;
    if (clean.includes('-')) {
      const parts = clean.split('-');
      if (parts.length === 3) {
        if (parts[0].length === 4) { bMonth = parseInt(parts[1], 10); bDay = parseInt(parts[2], 10); }
        else { bDay = parseInt(parts[0], 10); bMonth = parseInt(parts[1], 10); }
      }
    } else if (clean.includes('/')) {
      const parts = clean.split('/');
      if (parts.length === 3) { bDay = parseInt(parts[0], 10); bMonth = parseInt(parts[1], 10); }
    }
    return bDay === now.getDate() && bMonth === currentMonthNum;
  }, [userData?.birthDate, now, currentMonthNum]);

  // --- Live subscriptions ---
  useEffect(() => {
    if (!userData?.id || !effectiveGroupId) return;

    // 1) My own points log (for total XP, month points, recent activity).
    const qPoints = query(collection(db, 'points_log'), where('deaconId', '==', userData.id));
    const unsubPoints = onSnapshot(qPoints, (snap) => {
      const seen = new Set<string>();
      const data: PointLog[] = [];
      snap.docs.forEach(d => {
        if (seen.has(d.id)) return;
        seen.add(d.id);
        data.push({ id: d.id, ...(d.data() as any) });
      });
      data.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime());
      setPointsLog(data);
    }, (err) => console.error('DeaconDashboard: points_log listener failed:', err));

    // 2) All points_log entries in my group (for leaderboard + month rank).
    const qGroupPoints = query(
      collection(db, 'points_log'),
      where('groupId', '==', effectiveGroupId)
    );
    const unsubGroupPoints = onSnapshot(qGroupPoints, (snap) => {
      const seen = new Set<string>();
      const data: PointLog[] = [];
      snap.docs.forEach(d => {
        if (seen.has(d.id)) return;
        seen.add(d.id);
        data.push({ id: d.id, ...(d.data() as any) });
      });
      setGroupPointsLog(data);
    }, (err) => {
      console.error('DeaconDashboard: group points_log listener failed:', err);
      setGroupPointsLog([]);
    });

    // 3) My attendance records (scoped by groupId).
    const qAtt = query(
      collection(db, 'attendance_records'),
      where('deaconId', '==', userData.id),
      where('groupId', '==', effectiveGroupId)
    );
    const unsubAtt = onSnapshot(qAtt, (snap) => {
      const data: AttendanceRecord[] = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) }));
      data.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime());
      setAttendanceRecords(data);
    }, (err) => {
      console.error('DeaconDashboard: attendance listener failed:', err);
      setAttendanceRecords([]);
    });

    // 4) Subscription status (current month).
    const subDocId = `${userData.id}_${currentMonthKey}`;
    const unsubSub = onSnapshot(doc(db, 'subscriptions', subDocId), (docSnap) => {
      if (docSnap.exists()) setSubscription(docSnap.data() as SubscriptionRecord);
      else setSubscription(null);
    }, (err) => console.error('DeaconDashboard: subscription listener failed:', err));

    // 5) Active activities requiring approval (group-scoped).
    const qAct = query(
      collection(db, 'activity_types'),
      where('active', '==', true),
      where('requiresApproval', '==', true),
      where('groupId', '==', effectiveGroupId)
    );
    const unsubAct = onSnapshot(qAct, (snap) => {
      setActivities(snap.docs.map(d => ({ id: d.id, ...d.data() })));
    }, (err) => console.error('DeaconDashboard: activities listener failed:', err));

    // 6) Levels (group-scoped).
    const qLevels = query(
      collection(db, 'levels'),
      where('groupId', '==', effectiveGroupId)
    );
    const unsubLevels = onSnapshot(qLevels, (snap) => {
      if (!snap.empty) {
        const list = snap.docs.map(d => ({ id: d.id, ...d.data() } as UserLevel));
        list.sort((a, b) => a.levelNumber - b.levelNumber);
        setLevelsList(list);
      } else {
        setLevelsList(DEFAULT_LEVELS);
      }
    }, (err) => console.error('DeaconDashboard: levels listener failed:', err));

    // 7) Afetqad assignments for this caller.
    const currentWeekKey = getLiturgicalWeekKey();
    const qAfetqad = query(
      collection(db, 'afetqad_assignments'),
      where('callerId', '==', userData.id),
      where('groupId', '==', effectiveGroupId)
    );
    const unsubAfetqad = onSnapshot(qAfetqad, async (snapshot) => {
      let rawDocs = snapshot.docs;
      const currentWeekDocs = rawDocs.filter(d => d.data().weekKey === currentWeekKey);
      const docsToUse = currentWeekDocs.length > 0 ? currentWeekDocs : rawDocs;
      const seenTargets = new Set<string>();
      const uniqueDocs = docsToUse
        .slice()
        .sort((a, b) => {
          const aDone = a.data().status === 'completed' ? 1 : 0;
          const bDone = b.data().status === 'completed' ? 1 : 0;
          if (aDone !== bDone) return aDone - bDone;
          const aTime = a.data().createdAt ? new Date(a.data().createdAt).getTime() : 0;
          const bTime = b.data().createdAt ? new Date(b.data().createdAt).getTime() : 0;
          return bTime - aTime;
        })
        .filter(d => {
          const tId = d.data().targetId;
          if (!tId) return true;
          if (seenTargets.has(tId)) return false;
          seenTargets.add(tId);
          return true;
        });
      try {
        const tasks = await Promise.all(uniqueDocs.map(async d => {
          const docData = d.data();
          let targetName = 'مجهول';
          let targetPhone = '';
          try {
            const targetSnap = await getDoc(doc(db, 'users', docData.targetId));
            if (targetSnap.exists()) {
              const td: any = targetSnap.data();
              targetName = td.fullName || 'مجهول';
              targetPhone = td.ownPhone || td.parentPhone || '';
            }
          } catch (err) {
            console.error('DeaconDashboard: failed to fetch afetqad target user:', err);
          }
          return { id: d.id, ...docData, targetName, targetPhone };
        }));
        setAfetqadTasks(tasks);
      } catch (err) {
        console.error('DeaconDashboard: failed to resolve afetqad tasks:', err);
        setAfetqadTasks([]);
      }
    }, (err) => {
      console.error('DeaconDashboard: afetqad listener failed:', err);
      setAfetqadTasks([]);
    });

    // 8) Quizzes (active=true, group='all' or my group).
    const qQuizzes = query(
      collection(db, 'quizzes'),
      where('active', '==', true)
    );
    const unsubQuizzes = onSnapshot(qQuizzes, (snap) => {
      const today = new Date().toISOString();
      const list = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as any) }) as Quiz)
        .filter(q => q.groupId === 'all' || q.groupId === effectiveGroupId)
        .filter(q => {
          const start = q.startDate || '';
          const end = q.endDate || '';
          const afterStart = !start || start <= today;
          const beforeEnd = !end || end >= today.slice(0, 10);
          return afterStart && beforeEnd;
        });
      list.sort((a, b) => (b.createdAt || '').localeCompare(a.createdAt || ''));
      setQuizzes(list);
    }, (err) => {
      console.error('DeaconDashboard: quizzes listener failed:', err);
      setQuizzes([]);
    });

    // 9) My quiz submissions (by deaconId).
    const qSubs = query(
      collection(db, 'quiz_submissions'),
      where('deaconId', '==', userData.id)
    );
    const unsubSubs = onSnapshot(qSubs, (snap) => {
      setQuizSubmissions(snap.docs.map(d => ({ id: d.id, ...(d.data() as any) })));
    }, (err) => {
      console.error('DeaconDashboard: quiz_submissions listener failed:', err);
      setQuizSubmissions([]);
    });

    // 10) Study materials (group='all' or my group).
    const qStudy = query(collection(db, 'study_materials'));
    const unsubStudy = onSnapshot(qStudy, (snap) => {
      const list = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as any) }) as StudyMaterial)
        .filter(m => m.groupId === 'all' || m.groupId === effectiveGroupId);
      list.sort((a, b) => (b.createdAt || '').localeCompare(a.createdAt || ''));
      setStudyMaterials(list);
    }, (err) => {
      console.error('DeaconDashboard: study_materials listener failed:', err);
      setStudyMaterials([]);
    });

    // 11) Group deacons (for leaderboard) — read all users in same group.
    const qGroupDeacons = query(
      collection(db, 'users'),
      where('groupId', '==', effectiveGroupId),
      where('role', '==', 'deacon')
    );
    const unsubDeacons = onSnapshot(qGroupDeacons, (snap) => {
      const list = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as UserData);
      setGroupDeacons(list);
    }, (err) => {
      console.error('DeaconDashboard: group deacons listener failed:', err);
      setGroupDeacons([]);
    });

    // 12) System settings.
    const unsubSettings = subscribeSystemSettings((cfg) => {
      setAfteqadCallPoints(cfg.afteqadCallPoints ?? 50);
    });

    return () => {
      unsubPoints();
      unsubGroupPoints();
      unsubAtt();
      unsubSub();
      unsubAct();
      unsubLevels();
      unsubAfetqad();
      unsubQuizzes();
      unsubSubs();
      unsubStudy();
      unsubDeacons();
      unsubSettings();
    };
  }, [userData?.id, effectiveGroupId, currentMonthKey]);

  // --- Inter-group competitions (read-only) ---
  useEffect(() => {
    if (!effectiveGroupId) return;
    const today = new Date().toISOString().slice(0, 10);
    const qComps = query(collection(db, 'group_competitions'), where('active', '==', true));
    const unsub = onSnapshot(qComps, async (snap) => {
      const activeComps = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as any) }) as GroupCompetition & { id: string })
        .filter(c => {
          const end = (c.endDate || '').slice(0, 10);
          const isOngoing = !end || end >= today;
          const parts: string[] = Array.isArray(c.participatingGroupIds) ? c.participatingGroupIds : [];
          const isEligible = parts.length === 0 || parts.includes(effectiveGroupId);
          return isOngoing && isEligible;
        });
      if (activeComps.length === 0) { setCompetitions([]); return; }
      try {
        const results = await Promise.all(activeComps.map(async (c) => {
          try {
            const qParts = query(
              collection(db, 'group_competition_participants'),
              where('competitionId', '==', c.id)
            );
            const partSnap = await getDocs(qParts);
            const participants = partSnap.docs.map(d => ({ id: d.id, ...(d.data() as any) })) as Array<GroupCompetitionParticipant & { id: string }>;
            participants.sort((a, b) => (b.score || 0) - (a.score || 0));
            const myParticipant = participants.find(p => p.groupId === effectiveGroupId);
            const rank = myParticipant ? participants.findIndex(p => p.groupId === effectiveGroupId) + 1 : null;
            // Resolve group names
            const topParticipants = await Promise.all(participants.slice(0, 3).map(async (p) => {
              let gName = p.groupId;
              try {
                const gSnap1 = await getDoc(doc(db, 'chorus_groups', p.groupId));
                if (gSnap1.exists()) gName = (gSnap1.data() as any).name || p.groupId;
                else {
                  const gSnap2 = await getDoc(doc(db, 'groups', p.groupId));
                  if (gSnap2.exists()) gName = (gSnap2.data() as any).name || p.groupId;
                }
              } catch { /* keep id */ }
              return { groupId: p.groupId, groupName: gName, score: p.score || 0, rank: participants.indexOf(p) + 1 };
            }));
            return {
              id: c.id, name: c.name, description: c.description,
              startDate: c.startDate, endDate: c.endDate, scoringMode: c.scoringMode,
              score: myParticipant?.score || 0, rank,
              totalGroups: participants.length,
              isParticipating: !!myParticipant,
              topParticipants
            } as CompetitionInfo;
          } catch (err) {
            console.error(`DeaconDashboard: failed to fetch participants for competition ${c.id}:`, err);
            return {
              id: c.id, name: c.name, description: c.description,
              startDate: c.startDate, endDate: c.endDate, scoringMode: c.scoringMode,
              score: 0, rank: null, totalGroups: 0, isParticipating: false,
              topParticipants: []
            } as CompetitionInfo;
          }
        }));
        setCompetitions(results);
      } catch (err) {
        console.error('DeaconDashboard: competitions resolution failed:', err);
        setCompetitions([]);
      }
    }, (err) => {
      console.error('DeaconDashboard: competitions listener failed:', err);
      setCompetitions([]);
    });
    return () => unsub();
  }, [effectiveGroupId]);

  // --- Memoized gamification computations ---
  const totalXP = useMemo(() => computeTotalXP(pointsLog), [pointsLog]);
  const monthPoints = useMemo(() => computeMonthPoints(pointsLog, currentMonthKey), [pointsLog, currentMonthKey]);
  const levelInfo = useMemo(() => computeLevel(totalXP), [totalXP]);
  const rankInfo = useMemo(() => getRankInfo(levelInfo.rank), [levelInfo.rank]);

  const attendanceDates = useMemo(() => attendanceRecords.map(r => r.date), [attendanceRecords]);
  const streakInfo = useMemo(() => computeStreak(attendanceDates), [attendanceDates]);

  // Quiz stats for badge context
  const quizStats = useMemo(() => {
    const passedCount = quizSubmissions.filter(s => s.passed).length;
    const perfectCount = quizSubmissions.filter(s => s.percentage >= 100).length;
    return { passedCount, perfectCount };
  }, [quizSubmissions]);

  // Subscription months paid (consecutive is best-effort: count of paid months ever)
  const subscriptionMonthsPaid = useMemo(() => {
    // We only track current month's subscription via the live listener.
    // Approximate: 1 month if currently paid; otherwise 0. (Admin can extend later.)
    return subscription?.paid ? 1 : 0;
  }, [subscription]);

  // Top-3 ranks history (best-effort: based on current month rank)
  const currentMonthRank = useMemo(() => {
    if (!groupPointsLog.length || !userData?.id) return 0;
    const totals: Record<string, number> = {};
    groupPointsLog
      .filter(l => l.monthKey === currentMonthKey)
      .forEach(l => {
        if (l.deaconId) totals[l.deaconId] = (totals[l.deaconId] || 0) + (l.points > 0 ? l.points : 0);
      });
    const sorted = Object.entries(totals).sort((a, b) => b[1] - a[1]);
    const rank = sorted.findIndex(([id]) => id === userData.id);
    return rank >= 0 ? rank + 1 : 0;
  }, [groupPointsLog, currentMonthKey, userData?.id]);

  // Afetqad completed count
  const afetqadCompleted = useMemo(() =>
    afetqadTasks.filter(t => t.status === 'completed').length
  , [afetqadTasks]);

  const badgeCtx = useMemo(() => ({
    totalXP,
    attendanceCount: attendanceRecords.length,
    attendanceStreak: streakInfo.current,
    quizPassedCount: quizStats.passedCount,
    perfectQuizCount: quizStats.perfectCount,
    subscriptionMonthsPaid,
    top3Ranks: currentMonthRank > 0 && currentMonthRank <= 3 ? 1 : 0,
    afteqadCompleted: afetqadCompleted,
    afetqadCompleted,
    hymnsClasses: 0,
    hasBirthdayGreeting: isBirthdayToday,
  }), [totalXP, attendanceRecords.length, streakInfo.current, quizStats, subscriptionMonthsPaid, currentMonthRank, afetqadCompleted, isBirthdayToday]);

  const unlockedBadges = useMemo(() => checkUnlockedBadges(badgeCtx), [badgeCtx]);
  const unlockedBadgeIds = useMemo(() => new Set(unlockedBadges.map(b => b.id)), [unlockedBadges]);

  // --- Animated XP counter ---
  useEffect(() => {
    if (totalXP === prevXpRef.current) return;
    animateNumber(prevXpRef.current, totalXP, 900, (v) => setAnimatedXp(v));
    prevXpRef.current = totalXP;
  }, [totalXP]);

  // --- Level-up confetti (one-shot on first data load) ---
  useEffect(() => {
    if (levelUpCheckedRef.current) return;
    if (!userData) return;
    if (pointsLog.length === 0 && totalXP === 0) {
      // Wait until we've actually loaded data (avoid firing on truly new users with 0 XP).
      // But still mark as checked if userData has no currentLevel cache and XP is 0.
    }
    const cachedLevel = userData.currentLevel || 0;
    const computedLevelNum = levelInfo.level.level;
    if (computedLevelNum > cachedLevel && cachedLevel > 0) {
      fireConfetti(60);
      showToast(`🎉 ترقية المستوى! وصلت إلى "${levelInfo.level.title}" (المستوى ${computedLevelNum})`, 'level');
      // Persist updated level so we don't fire again next mount.
      try {
        updateDoc(doc(db, 'users', userData.id), { currentLevel: computedLevelNum, totalXP });
      } catch (err) {
        console.error('DeaconDashboard: failed to persist updated level:', err);
      }
    }
    levelUpCheckedRef.current = true;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [userData?.id, levelInfo.level.level, totalXP]);

  // --- New-badge confetti (one-shot on first data load) ---
  useEffect(() => {
    if (badgesCheckedRef.current) return;
    if (!userData) return;
    const cachedBadgeIds = new Set(userData.badges || []);
    const newlyUnlocked = unlockedBadges.filter(b => !cachedBadgeIds.has(b.id));
    if (newlyUnlocked.length > 0) {
      fireConfetti(40);
      const names = newlyUnlocked.map(b => `${b.icon} ${b.name}`).join('، ');
      showToast(`🏆 فتحت شارة جديدة: ${names}`, 'badge');
      // Persist updated badge list.
      try {
        updateDoc(doc(db, 'users', userData.id), {
          badges: unlockedBadges.map(b => b.id),
        });
      } catch (err) {
        console.error('DeaconDashboard: failed to persist updated badges:', err);
      }
    }
    badgesCheckedRef.current = true;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [userData?.id, unlockedBadges.length]);

  const showToast = (text: string, _icon: string = 'info') => {
    setToastMsg({ text, icon: _icon });
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = setTimeout(() => setToastMsg(null), 5000);
  };

  // --- Leaderboard (top 10 by total XP + my full rank) ---
  const leaderboard = useMemo<LeaderboardEntry[]>(() => {
    if (!groupPointsLog.length || !groupDeacons.length) return [];
    // Compute total XP per deacon (sum of positive points_log entries).
    const xpPerDeacon: Record<string, number> = {};
    const monthPerDeacon: Record<string, number> = {};
    groupPointsLog.forEach(l => {
      const p = l.points > 0 ? l.points : 0;
      xpPerDeacon[l.deaconId] = (xpPerDeacon[l.deaconId] || 0) + p;
      if (l.monthKey === currentMonthKey) {
        monthPerDeacon[l.deaconId] = (monthPerDeacon[l.deaconId] || 0) + p;
      }
    });

    const entries: LeaderboardEntry[] = groupDeacons.map(d => {
      // Use my own computed totalXP for accuracy; others' cached field as fallback.
      const xp = d.id === userData?.id ? totalXP : (xpPerDeacon[d.id] ?? d.totalXP ?? 0);
      const lvl = computeLevel(xp);
      return {
        id: d.id,
        fullName: d.fullName || 'شماس',
        photoUrl: d.photoUrl,
        totalXP: xp,
        monthPoints: monthPerDeacon[d.id] ?? 0,
        levelNumber: lvl.level.level,
        levelTitle: lvl.level.title,
        levelIcon: lvl.level.icon,
        levelColor: lvl.level.color,
        isMe: d.id === userData?.id,
      };
    });

    entries.sort((a, b) => b.totalXP - a.totalXP);
    return entries;
  }, [groupPointsLog, groupDeacons, userData?.id, totalXP, currentMonthKey]);

  const myFullRank = useMemo(() => {
    if (!leaderboard.length || !userData?.id) return { rank: 0, total: 0 };
    const idx = leaderboard.findIndex(e => e.id === userData.id);
    return { rank: idx >= 0 ? idx + 1 : 0, total: leaderboard.length };
  }, [leaderboard, userData?.id]);

  // --- Month rank (for quick stats card) ---
  const monthRankInfo = useMemo(() => {
    if (!groupPointsLog.length || !userData?.id) return { rank: 0, total: 0 };
    const totals: Record<string, number> = {};
    groupPointsLog
      .filter(l => l.monthKey === currentMonthKey)
      .forEach(l => {
        if (l.deaconId) totals[l.deaconId] = (totals[l.deaconId] || 0) + (l.points > 0 ? l.points : 0);
      });
    const sorted = Object.entries(totals).sort((a, b) => b[1] - a[1]);
    const rank = sorted.findIndex(([id]) => id === userData.id) + 1;
    return { rank, total: sorted.length };
  }, [groupPointsLog, currentMonthKey, userData?.id]);

  // --- Calendar (last 8 Sundays) ---
  const calendarSundays = useMemo(() => getLastNSundays(8), []);
  const calendarCells = useMemo(() => {
    return calendarSundays.map(sunday => {
      const attended = attendanceRecords.some(r => {
        try { return isWithinAttendanceWindow(new Date(r.date), sunday); }
        catch { return false; }
      });
      return { sunday, attended };
    });
  }, [calendarSundays, attendanceRecords]);

  // --- Filtered points for the points tab ---
  const filteredPoints = useMemo(() => {
    let list = pointsLog;
    if (pointsMonthFilter !== 'all') {
      list = list.filter(l => l.monthKey === pointsMonthFilter);
    }
    return list.slice(0, 20);
  }, [pointsLog, pointsMonthFilter]);

  const availableMonths = useMemo(() => {
    const set = new Set<string>();
    pointsLog.forEach(l => l.monthKey && set.add(l.monthKey));
    return Array.from(set).sort().reverse();
  }, [pointsLog]);

  // --- Helpers ---
  const handleRequestRegistration = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedActivity || !userData?.id || !effectiveGroupId) return;
    setRequestLoading(true);
    try {
      const act = activities.find(a => a.id === selectedActivity);
      await addDoc(collection(db, 'registration_requests'), {
        deaconId: userData.id,
        deaconName: userData.fullName || '',
        activityTypeId: selectedActivity,
        activityName: act?.name || '',
        notes: requestNotes.trim(),
        date: new Date().toISOString(),
        status: 'pending',
        groupId: effectiveGroupId
      });
      setSuccessMsg('تم إرسال طلبك للخادم للموافقة عليه بنجاح ✨');
      setIsModalOpen(false);
      setSelectedActivity('');
      setRequestNotes('');
      setTimeout(() => setSuccessMsg(''), 4000);
    } catch (error) {
      console.error('DeaconDashboard: failed to submit registration request:', error);
      alert('تعذر إرسال الطلب. يرجى المحاولة مرة أخرى لاحقاً.');
    } finally {
      setRequestLoading(false);
    }
  };

  const markAfetqadDone = async (taskId: string) => {
    if (!window.confirm('هل قمت بالاتصال والاطمئنان على زميلك الشماس؟\n(ملاحظة: ستُضاف نقاط المكافأة تلقائياً عند حضوره في قداس الجمعة القادم)')) return;
    try {
      await updateDoc(doc(db, 'afetqad_assignments', taskId), {
        status: 'completed',
        completedAt: new Date().toISOString(),
        pointsAwarded: false
      });
      setSuccessMsg(`بارك الله فيك! تم تسجيل إتمام الافتقاد بنجاح ⏳ ستُضاف نقاط المكافأة (+${afteqadCallPoints} نقطة) تلقائياً عند حضور زميلك في قداس الجمعة القادم ✨`);
      setTimeout(() => setSuccessMsg(''), 4000);
    } catch (error) {
      console.error('DeaconDashboard: failed to mark afetqad done:', error);
      alert('حدث خطأ أثناء حفظ الافتقاد.');
    }
  };

  const toggleSubject = (subject: string) => {
    setExpandedSubjects(prev => ({ ...prev, [subject]: !prev[subject] }));
  };

  const initials = (userData?.fullName || 'ش').charAt(0);
  const liturgicalWeekRange = getLiturgicalWeekRange();

  // ===========================================================================
  // RENDER
  // ===========================================================================
  if (!userData) {
    return (
      <div className="flex items-center justify-center min-h-[60vh]">
        <Loader2 className="w-8 h-8 animate-spin text-purple-400" />
      </div>
    );
  }

  return (
    <div className="space-y-5 max-w-5xl mx-auto pb-10" dir="rtl">

      {/* 🎂 Birthday celebration banner */}
      {isBirthdayToday && (
        <div className="card-premium p-5 animate-fade-in-up overflow-hidden">
          <div className="absolute top-2 left-4 text-3xl opacity-30">🎈</div>
          <div className="absolute bottom-1 right-12 text-3xl opacity-30">🎂</div>
          <div className="relative flex items-center gap-4">
            <div className="w-14 h-14 rounded-2xl bg-gradient-to-tr from-amber-500/30 to-rose-500/30 flex items-center justify-center shrink-0 border border-amber-300/40">
              <Cake className="w-8 h-8 text-amber-300 animate-bounce-soft" />
            </div>
            <div className="flex-1">
              <span className="badge-gold inline-flex items-center gap-1 mb-1">
                <Sparkles className="w-3.5 h-3.5" /> تهنئة خاصة بيوم ميلادك
              </span>
              <h3 className="font-extrabold text-base md:text-lg leading-relaxed text-white">
                كل سنة وانت طيب يا {userData.fullName} 🎉 نتمنى لك النجاح دائماً 🎂
              </h3>
            </div>
          </div>
        </div>
      )}

      {/* 🌟 HERO CARD */}
      <div className="card-premium p-6 md:p-8 animate-fade-in-up relative overflow-hidden">
        {/* Decorative cosmic blobs */}
        <div className="absolute -right-16 -top-16 w-56 h-56 rounded-full blur-2xl pointer-events-none"
             style={{ background: `radial-gradient(circle, ${levelInfo.level.color}40 0%, transparent 70%)` }} />
        <div className="absolute -left-16 -bottom-16 w-56 h-56 rounded-full blur-2xl pointer-events-none"
             style={{ background: `radial-gradient(circle, ${rankInfo.color}30 0%, transparent 70%)` }} />

        <div className="relative flex flex-col md:flex-row items-center gap-6 justify-between">
          {/* Avatar + greeting */}
          <div className="flex flex-col sm:flex-row items-center gap-5 text-center sm:text-right">
            <div className="relative animate-scale-in">
              {/* Pulsing ring in level color */}
              <div className="absolute inset-0 rounded-full animate-ring-pulse"
                   style={{ boxShadow: `0 0 0 4px ${levelInfo.level.color}40` }} />
              {userData.photoUrl ? (
                <img
                  src={userData.photoUrl}
                  alt={userData.fullName}
                  className="w-24 h-24 sm:w-28 sm:h-28 rounded-full object-cover border-4 shadow-xl"
                  style={{ borderColor: levelInfo.level.color }}
                />
              ) : (
                <div
                  className="w-24 h-24 sm:w-28 sm:h-28 rounded-full flex items-center justify-center border-4 shadow-xl text-white font-black text-3xl"
                  style={{
                    borderColor: levelInfo.level.color,
                    background: `linear-gradient(135deg, ${levelInfo.level.color}, ${rankInfo.color})`
                  }}
                >
                  {initials}
                </div>
              )}
              {/* Rank medallion */}
              <div className="absolute -bottom-2 -right-1 px-2.5 py-0.5 rounded-full text-[10px] font-black flex items-center gap-1 shadow-md"
                   style={{ background: rankInfo.color, color: '#0B1120' }}>
                <Award className="w-3 h-3" /> رتبة {rankInfo.name}
              </div>
            </div>

            <div>
              <div className="flex items-center justify-center sm:justify-start gap-2 mb-1">
                <span className="badge-glow">خورس الشمامسة</span>
                {userData.grade && (
                  <span className="badge-sky">{userData.grade}</span>
                )}
              </div>
              <h2 className="text-2xl sm:text-3xl font-black tracking-tight text-white">
                السلام عليك يا {userData.fullName}
              </h2>
              <p className="text-xs font-bold mt-1" style={{ color: levelInfo.level.color }}>
                {levelInfo.level.icon} {levelInfo.level.title}
              </p>
            </div>
          </div>

          {/* Big circular level badge */}
          <div className="flex flex-col items-center animate-fade-in">
            <div
              className="w-28 h-28 sm:w-32 sm:h-32 rounded-full flex flex-col items-center justify-center text-center shadow-2xl animate-pulse-glow border-4 border-white/20"
              style={{ background: `radial-gradient(circle at 30% 30%, ${levelInfo.level.color}, ${levelInfo.level.color}cc)` }}
            >
              <span className="text-4xl sm:text-5xl drop-shadow-lg">{levelInfo.level.icon}</span>
              <span className="text-[10px] font-black text-white/90 mt-1 px-2 leading-tight">{levelInfo.level.title}</span>
            </div>
            <span className="mt-2 badge-gold">
              <Layers className="w-3.5 h-3.5" /> المستوى {levelInfo.level.level}
            </span>
          </div>
        </div>

        {/* XP progress bar */}
        <div className="mt-6 pt-5 border-t border-white/10 space-y-2">
          <div className="flex justify-between items-center text-xs font-bold">
            <span className="text-slate-300 flex items-center gap-1">
              <Zap className="w-3.5 h-3.5 text-amber-300" />
              {levelInfo.nextLevel
                ? <>التقدم نحو <span style={{ color: levelInfo.nextLevel.color }}>{levelInfo.nextLevel.title}</span></>
                : <span className="text-gradient-gold">🌟 المستوى الأقصى — كاهن فخري</span>
              }
            </span>
            <span className="text-amber-300 font-mono">
              {animatedXp.toLocaleString('en-US')} / {(levelInfo.nextLevel ? levelInfo.nextLevel.minXp : totalXP).toLocaleString('en-US')} XP
              <span className="text-slate-400 mx-1">•</span>
              <span className="text-emerald-300">{Math.round(levelInfo.progressPercent)}%</span>
            </span>
          </div>
          <div className="progress-track">
            <div
              className="progress-fill progress-fill-gold"
              style={{ width: `${levelInfo.progressPercent}%` }}
            />
          </div>
          {levelInfo.nextLevel && (
            <p className="text-[10px] text-slate-400 text-center">
              باقي <strong className="text-amber-300 font-mono">{Math.max(0, levelInfo.nextLevel.minXp - totalXP).toLocaleString('en-US')}</strong> XP للوصول للمستوى التالي
            </p>
          )}
        </div>
      </div>

      {/* ⚡ QUICK STATS ROW */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        {/* Month points */}
        <div className="card-premium p-4 animate-fade-in-up stagger-1">
          <div className="flex items-center justify-between mb-2">
            <span className="text-[11px] text-slate-400 font-bold">نقاط هذا الشهر</span>
            <div className="w-9 h-9 rounded-xl flex items-center justify-center"
                 style={{ background: 'linear-gradient(135deg, #FFE399, #C99526)' }}>
              <Star className="w-5 h-5 text-slate-900 fill-slate-900" />
            </div>
          </div>
          <div className="text-3xl font-black text-gradient-gold font-mono leading-none">
            {monthPoints.toLocaleString('en-US')}
          </div>
          <p className="text-[10px] text-slate-500 mt-1">{currentMonthName} {currentYear}</p>
        </div>

        {/* Total XP */}
        <div className="card-premium p-4 animate-fade-in-up stagger-2">
          <div className="flex items-center justify-between mb-2">
            <span className="text-[11px] text-slate-400 font-bold">إجمالي النقاط</span>
            <div className="w-9 h-9 rounded-xl flex items-center justify-center"
                 style={{ background: 'linear-gradient(135deg, #C4B5FD, #6D28D9)' }}>
              <Trophy className="w-5 h-5 text-white" />
            </div>
          </div>
          <div className="text-3xl font-black text-gradient-purple font-mono leading-none">
            {totalXP.toLocaleString('en-US')}
          </div>
          <p className="text-[10px] text-slate-500 mt-1">XP تراكمي</p>
        </div>

        {/* Streak */}
        <div className="card-premium p-4 animate-fade-in-up stagger-3">
          <div className="flex items-center justify-between mb-2">
            <span className="text-[11px] text-slate-400 font-bold">سلسلة الحضور</span>
            <div className={clsx(
              "w-9 h-9 rounded-xl flex items-center justify-center",
              streakInfo.current >= 7 && "animate-bounce-soft"
            )} style={{ background: 'linear-gradient(135deg, #6EE7B7, #047857)' }}>
              <Flame className="w-5 h-5 text-white fill-orange-400" />
            </div>
          </div>
          <div className="flex items-baseline gap-1.5">
            <span className="text-3xl font-black text-gradient-emerald font-mono leading-none">
              {streakInfo.current}
            </span>
            <span className="text-xs text-slate-400 font-bold">أيام</span>
          </div>
          <p className="text-[10px] text-slate-500 mt-1">
            الأطول: {streakInfo.longest} يوم
          </p>
        </div>

        {/* Rank in group */}
        <div className="card-premium p-4 animate-fade-in-up stagger-4">
          <div className="flex items-center justify-between mb-2">
            <span className="text-[11px] text-slate-400 font-bold">ترتيبي في الخورس</span>
            <div className="w-9 h-9 rounded-xl flex items-center justify-center"
                 style={{ background: 'linear-gradient(135deg, #7DD3FC, #0369A1)' }}>
              <Crown className="w-5 h-5 text-white fill-white/30" />
            </div>
          </div>
          <div className="flex items-baseline gap-1.5">
            <span className="text-3xl font-black font-mono leading-none" style={{ color: rankInfo.color }}>
              #{monthRankInfo.rank || '—'}
            </span>
            <span className="text-xs text-slate-400 font-bold">من {monthRankInfo.total} شماس</span>
          </div>
          <p className="text-[10px] text-slate-500 mt-1">شهر {currentMonthName}</p>
        </div>
      </div>

      {/* 🏆 BADGES ROW */}
      <div className="card-premium p-5 animate-fade-in-up stagger-5">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-2">
            <div className="w-9 h-9 rounded-xl bg-purple-500/20 border border-purple-400/30 flex items-center justify-center">
              <Shield className="w-5 h-5 text-purple-300" />
            </div>
            <div>
              <h3 className="font-extrabold text-white text-sm">الأوسمة والإنجازات</h3>
              <p className="text-[10px] text-slate-400">
                {unlockedBadges.length} من {BADGES.length} مفتوحة
              </p>
            </div>
          </div>
          <span className="badge-glow text-[10px]">
            <Sparkles className="w-3 h-3" /> +{unlockedBadges.reduce((s, b) => s + (b.xpReward || 0), 0)} XP
          </span>
        </div>

        <div className="flex gap-3 overflow-x-auto no-scrollbar pb-2">
          {BADGES.map(badge => {
            const unlocked = unlockedBadgeIds.has(badge.id);
            return (
              <div
                key={badge.id}
                className={clsx(
                  "shrink-0 w-20 flex flex-col items-center text-center group cursor-help transition-all",
                  unlocked ? "opacity-100" : "opacity-40 grayscale"
                )}
                title={`${badge.name} — ${badge.description}${unlocked ? '' : ' (مقفل)'}`}
              >
                <div
                  className={clsx(
                    "w-14 h-14 rounded-full flex items-center justify-center text-2xl border-2 shadow-md transition-transform group-hover:scale-110",
                    unlocked && "animate-pulse-glow"
                  )}
                  style={{
                    background: unlocked
                      ? `linear-gradient(135deg, ${badge.color}40, ${badge.color})`
                      : 'rgba(35, 45, 92, 0.6)',
                    borderColor: unlocked ? badge.color : 'rgba(255,255,255,0.1)',
                  }}
                >
                  {badge.icon}
                </div>
                <span className="text-[10px] font-bold text-slate-300 mt-1.5 leading-tight line-clamp-2">
                  {badge.name}
                </span>
                {unlocked && badge.xpReward ? (
                  <span className="text-[9px] text-emerald-400 font-mono">+{badge.xpReward} XP</span>
                ) : !unlocked ? (
                  <span className="text-[9px] text-slate-500">🔒 مقفل</span>
                ) : null}
              </div>
            );
          })}
        </div>
      </div>

      {/* 📑 TAB NAVIGATION */}
      <div className="card-premium p-2 animate-fade-in-up">
        <div className="flex gap-1 overflow-x-auto no-scrollbar">
          {TABS.map(tab => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={clsx(
                  "shrink-0 flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs font-bold transition-all whitespace-nowrap",
                  isActive
                    ? "bg-gradient-to-br from-purple-600/80 to-indigo-600/80 text-white shadow-md"
                    : "text-slate-400 hover:text-white hover:bg-white/5"
                )}
              >
                <Icon className="w-4 h-4" />
                {tab.label}
                {tab.id === 'quizzes' && quizzes.length > 0 && (
                  <span className="bg-rose-500 text-white text-[9px] font-black rounded-full px-1.5 py-0.5">
                    {quizzes.length}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Toast */}
      {toastMsg && (
        <div className="fixed top-4 left-1/2 -translate-x-1/2 z-50 animate-fade-in-up">
          <div className="card-premium px-5 py-3 flex items-center gap-2 shadow-2xl border border-amber-300/40">
            <Sparkles className="w-5 h-5 text-amber-300 animate-bounce-soft" />
            <span className="text-sm font-bold text-white">{toastMsg.text}</span>
            <button onClick={() => setToastMsg(null)} className="text-slate-400 hover:text-white">
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>
      )}

      {/* Success message */}
      {successMsg && (
        <div className="card-premium p-3 border border-emerald-400/30 flex items-center justify-center gap-2">
          <CheckCircle className="w-4 h-4 text-emerald-400" />
          <span className="text-xs font-bold text-emerald-300">{successMsg}</span>
        </div>
      )}

      {/* ===================================================================== */}
      {/* TAB CONTENT                                                           */}
      {/* ===================================================================== */}

      {/* POINTS TAB */}
      {activeTab === 'points' && (
        <div className="space-y-4 animate-fade-in">
          {/* Summary card */}
          <div className="card-premium p-5">
            <div className="grid grid-cols-2 gap-4">
              <div className="text-center p-3 rounded-xl bg-white/5 border border-white/10">
                <Star className="w-5 h-5 text-amber-300 mx-auto mb-1" />
                <p className="text-[10px] text-slate-400">نقاط هذا الشهر</p>
                <p className="text-2xl font-black text-gradient-gold font-mono">{monthPoints}</p>
              </div>
              <div className="text-center p-3 rounded-xl bg-white/5 border border-white/10">
                <Trophy className="w-5 h-5 text-purple-300 mx-auto mb-1" />
                <p className="text-[10px] text-slate-400">إجمالي كل الوقت</p>
                <p className="text-2xl font-black text-gradient-purple font-mono">{totalXP}</p>
              </div>
            </div>
          </div>

          {/* Month filter */}
          <div className="card-premium p-4">
            <div className="flex items-center gap-2 mb-3">
              <History className="w-4 h-4 text-slate-400" />
              <h3 className="font-extrabold text-white text-sm">سجل النقاط (آخر 20 نشاط)</h3>
            </div>
            <div className="flex gap-2 overflow-x-auto no-scrollbar">
              <button
                onClick={() => setPointsMonthFilter('all')}
                className={clsx(
                  "shrink-0 px-3 py-1.5 rounded-lg text-[11px] font-bold transition-all",
                  pointsMonthFilter === 'all'
                    ? "bg-purple-600 text-white"
                    : "bg-white/5 text-slate-400 hover:text-white"
                )}
              >
                الكل
              </button>
              {availableMonths.map(mk => {
                const [y, m] = mk.split('-');
                const mNum = parseInt(m, 10);
                const label = `${MONTH_NAMES_AR[mNum - 1]} ${y}`;
                return (
                  <button
                    key={mk}
                    onClick={() => setPointsMonthFilter(mk)}
                    className={clsx(
                      "shrink-0 px-3 py-1.5 rounded-lg text-[11px] font-bold transition-all",
                      pointsMonthFilter === mk
                        ? "bg-purple-600 text-white"
                        : "bg-white/5 text-slate-400 hover:text-white"
                    )}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Points timeline */}
          <div className="card-premium p-5">
            <div className="space-y-2">
              {filteredPoints.map((log, idx) => (
                <div
                  key={log.id || idx}
                  className="animate-slide-in-right flex items-center justify-between p-3 rounded-xl bg-white/5 border border-white/10 hover:border-purple-400/30 transition-all"
                  style={{ animationDelay: `${Math.min(idx, 8) * 0.04}s` }}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div className={clsx(
                      "w-10 h-10 rounded-xl flex items-center justify-center shrink-0",
                      log.points > 0
                        ? "bg-emerald-500/15 border border-emerald-400/30"
                        : "bg-rose-500/15 border border-rose-400/30"
                    )}>
                      {log.points > 0
                        ? <Star className="w-5 h-5 text-emerald-400 fill-emerald-400" />
                        : <AlertCircle className="w-5 h-5 text-rose-400" />
                      }
                    </div>
                    <div className="min-w-0">
                      <p className="font-bold text-white text-sm truncate">{log.reason}</p>
                      <p className="text-[10px] text-slate-400 mt-0.5 flex items-center gap-1.5">
                        <Calendar className="w-3 h-3" />
                        {formatArDate(log.date)}
                      </p>
                      {log.addedBy && log.addedBy !== 'system' && (
                        <p className="text-[9px] text-slate-500 mt-0.5">بواسطة: {log.addedBy}</p>
                      )}
                    </div>
                  </div>
                  <div className={clsx(
                    "font-black text-base px-3 py-1.5 rounded-xl font-mono shrink-0",
                    log.points > 0
                      ? "bg-emerald-500/15 text-emerald-300 border border-emerald-400/30"
                      : "bg-rose-500/15 text-rose-300 border border-rose-400/30"
                  )}>
                    {log.points > 0 ? '+' : ''}{log.points}
                  </div>
                </div>
              ))}

              {filteredPoints.length === 0 && (
                <div className="text-center py-8">
                  <History className="w-10 h-10 text-slate-600 mx-auto mb-2" />
                  <p className="text-xs text-slate-400">لا توجد نقاط مسجلة في هذه الفترة.</p>
                  <p className="text-[10px] text-slate-500 mt-1">ابدأ بتسجيل حضورك في القداسات والأنشطة!</p>
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* ATTENDANCE TAB */}
      {activeTab === 'attendance' && (
        <div className="space-y-4 animate-fade-in">
          {/* Streak counter */}
          <div className="card-premium p-5">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="w-12 h-12 rounded-xl bg-gradient-to-br from-emerald-500/30 to-emerald-700/30 border border-emerald-400/30 flex items-center justify-center">
                  <Flame className={clsx("w-6 h-6 text-emerald-300", streakInfo.current >= 7 && "animate-bounce-soft")} />
                </div>
                <div>
                  <p className="text-[11px] text-slate-400 font-bold">سلسلة الحضور الحالية</p>
                  <p className="text-2xl font-black text-gradient-emerald font-mono">
                    {streakInfo.current} <span className="text-xs text-slate-400">أسبوع متتالي</span>
                  </p>
                  <p className="text-[10px] text-slate-500 mt-0.5">أطول سلسلة: {streakInfo.longest} أسبوع</p>
                </div>
              </div>
              <button
                onClick={() => setIsModalOpen(true)}
                className="btn-glow text-xs flex items-center gap-1.5"
              >
                <PlusCircle className="w-4 h-4" /> تسجيل حضور
              </button>
            </div>
          </div>

          {/* Subscription status card */}
          <div className={clsx(
            "card-premium p-5 border-2",
            subscription?.paid
              ? "border-emerald-400/40"
              : "border-amber-400/40"
          )}>
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div className="flex items-center gap-3">
                <div className={clsx(
                  "w-12 h-12 rounded-xl flex items-center justify-center shrink-0",
                  subscription?.paid
                    ? "bg-emerald-500/20 border border-emerald-400/40"
                    : "bg-amber-500/20 border border-amber-400/40"
                )}>
                  <CreditCard className={clsx(
                    "w-6 h-6",
                    subscription?.paid ? "text-emerald-300" : "text-amber-300"
                  )} />
                </div>
                <div>
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-xs font-bold text-slate-400">الاشتراك الشهري ({currentMonthName} {currentYear})</span>
                    <span className="badge-gold text-[10px]">30 جنيه</span>
                  </div>
                  {subscription?.paid ? (
                    <div className="flex items-center gap-1.5 mt-0.5">
                      <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                      <h4 className="font-extrabold text-emerald-300 text-sm">تم سداد الاشتراك ✅</h4>
                    </div>
                  ) : (
                    <div className="flex items-center gap-1.5 mt-0.5">
                      <AlertCircle className="w-4 h-4 text-amber-400" />
                      <h4 className="font-extrabold text-amber-300 text-sm">في انتظار السداد</h4>
                    </div>
                  )}
                </div>
              </div>
              <div className="text-xs text-slate-300 bg-white/5 px-4 py-2.5 rounded-xl border border-white/10">
                {subscription?.paid ? (
                  <div>
                    <p className="text-emerald-300 font-bold">
                      تاريخ الدفع: {subscription.paidAt ? formatArDateShort(subscription.paidAt) : 'مسجل'}
                    </p>
                    <p className="text-[10px] text-slate-400">المستلم: {subscription.recordedByName || 'المسؤول'}</p>
                  </div>
                ) : (
                  <p className="text-amber-300 font-medium">يرجى تسليم 30 جنيه للخادم المسؤول</p>
                )}
              </div>
            </div>
          </div>

          {/* Calendar of last 8 Sundays */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-4">
              <Calendar className="w-4 h-4 text-purple-300" />
              <h3 className="font-extrabold text-white text-sm">تقويم الحضور (آخر 8 أسابيع)</h3>
            </div>
            <div className="grid grid-cols-8 gap-2">
              {calendarCells.map(({ sunday, attended }, idx) => (
                <div key={idx} className="flex flex-col items-center gap-1">
                  <div className={clsx(
                    "w-9 h-9 rounded-xl flex items-center justify-center text-[10px] font-bold border-2 transition-all",
                    attended
                      ? "bg-emerald-500/20 border-emerald-400 text-emerald-300 shadow-md"
                      : "bg-white/5 border-white/10 text-slate-500"
                  )}>
                    {attended ? <CheckCircle2 className="w-4 h-4" /> : '—'}
                  </div>
                  <span className="text-[9px] text-slate-400">
                    {sunday.toLocaleDateString('ar-EG', { day: 'numeric', month: 'numeric' })}
                  </span>
                </div>
              ))}
            </div>
            <p className="text-[10px] text-slate-500 mt-3 text-center">
              كل خلية تمثل أحد أيام الآحاد. ✅ = حضرت القداس.
            </p>
          </div>

          {/* Recent attendance records */}
          <div className="card-premium p-5">
            <div className="flex items-center gap-2 mb-4">
              <CheckCircle2 className="w-4 h-4 text-emerald-300" />
              <h3 className="font-extrabold text-white text-sm">سجلات الحضور الأخيرة (10)</h3>
            </div>
            <div className="space-y-2">
              {attendanceRecords.slice(0, 10).map((rec, idx) => {
                // Look up points earned on the same date for this deacon
                const matchedPoints = pointsLog
                  .filter(p => p.date.slice(0, 10) === rec.date.slice(0, 10))
                  .reduce((s, p) => s + (p.points > 0 ? p.points : 0), 0);
                return (
                  <div key={rec.id || idx} className="animate-slide-in-right flex items-center justify-between p-3 rounded-xl bg-white/5 border border-white/10">
                    <div className="flex items-center gap-3">
                      <div className="w-9 h-9 rounded-lg bg-emerald-500/15 border border-emerald-400/30 flex items-center justify-center">
                        <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                      </div>
                      <div>
                        <p className="font-bold text-white text-sm">
                          {rec.activityName || 'قداس'}
                        </p>
                        <p className="text-[10px] text-slate-400">{formatArDate(rec.date)}</p>
                      </div>
                    </div>
                    <span className="badge-emerald text-[11px] font-mono">
                      +{matchedPoints} XP
                    </span>
                  </div>
                );
              })}
              {attendanceRecords.length === 0 && (
                <div className="text-center py-6">
                  <Calendar className="w-10 h-10 text-slate-600 mx-auto mb-2" />
                  <p className="text-xs text-slate-400">لا توجد سجلات حضور بعد.</p>
                </div>
              )}
            </div>
          </div>

          {/* Afetqad tasks */}
          <div className="card-premium p-5">
            <div className="flex items-center justify-between mb-3">
              <div className="flex items-center gap-2">
                <HeartHandshake className="w-4 h-4 text-orange-300" />
                <div>
                  <h3 className="font-extrabold text-white text-sm">افتقاد واطمئنان أسبوعي</h3>
                  <p className="text-[10px] text-slate-400">{liturgicalWeekRange}</p>
                </div>
              </div>
              <span className="badge-gold text-[10px]">
                +{afteqadCallPoints} XP عند حضور القداس
              </span>
            </div>
            <div className="space-y-2">
              {afetqadTasks.map(task => (
                <div key={task.id} className="flex items-center justify-between p-3 rounded-xl bg-white/5 border border-white/10 text-xs">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <p className="font-bold text-white">{task.targetName}</p>
                      {task.priority && (
                        <span className="badge-rose text-[9px] px-1.5 py-0">غائب</span>
                      )}
                    </div>
                    {task.targetPhone && (
                      <a href={`tel:${task.targetPhone}`} className="text-sky-400 font-mono text-[11px] block mt-0.5 hover:underline">
                        <Phone className="w-3 h-3 inline ml-1" />{task.targetPhone}
                      </a>
                    )}
                  </div>
                  {task.status === 'completed' ? (
                    task.pointsAwarded ? (
                      <span className="badge-emerald text-[10px] flex items-center gap-1 shrink-0">
                        <CheckCircle2 className="w-3.5 h-3.5" /> +{task.awardedPoints || afteqadCallPoints} XP
                      </span>
                    ) : (
                      <span className="badge-gold text-[10px] flex items-center gap-1 shrink-0">
                        <Clock className="w-3.5 h-3.5" /> بانتظار الحضور
                      </span>
                    )
                  ) : (
                    <button
                      onClick={() => markAfetqadDone(task.id)}
                      className="btn-emerald text-[11px] px-3 py-1.5 shrink-0"
                    >
                      تأكيد الاتصال
                    </button>
                  )}
                </div>
              ))}
              {afetqadTasks.length === 0 && (
                <p className="text-center text-slate-400 text-xs py-2">لا توجد مهام افتقاد مخصصة لك هذا الأسبوع.</p>
              )}
            </div>
          </div>
        </div>
      )}

      {/* QUIZZES TAB */}
      {activeTab === 'quizzes' && (
        <div className="space-y-3 animate-fade-in">
          {quizzes.length === 0 && (
            <div className="card-premium p-8 text-center">
              <FileQuestion className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300">لا توجد اختبارات متاحة حالياً</h3>
              <p className="text-xs text-slate-500 mt-1">تابع صفحتك لاكتشاف الاختبارات الجديدة فور نشرها!</p>
            </div>
          )}

          {quizzes.map((quiz, idx) => {
            const submission = quizSubmissions.find(s => s.quizId === quiz.id);
            const subjectInfo = SUBJECT_INFO[quiz.subject] || { name: quiz.subject, icon: '📚', color: '#8B5CF6' };
            return (
              <div key={quiz.id} className="card-premium p-5 animate-fade-in-up" style={{ animationDelay: `${idx * 0.05}s` }}>
                <div className="flex items-start justify-between gap-3 flex-wrap">
                  <div className="flex items-start gap-3 min-w-0 flex-1">
                    {/* Subject badge */}
                    <div
                      className="w-12 h-12 rounded-xl flex items-center justify-center text-2xl border-2 shrink-0"
                      style={{
                        background: `linear-gradient(135deg, ${subjectInfo.color}40, ${subjectInfo.color})`,
                        borderColor: subjectInfo.color,
                      }}
                    >
                      {subjectInfo.icon}
                    </div>
                    <div className="min-w-0">
                      <h3 className="font-extrabold text-white text-sm truncate">{quiz.title}</h3>
                      {quiz.description && (
                        <p className="text-[11px] text-slate-400 mt-0.5 line-clamp-2">{quiz.description}</p>
                      )}
                      <div className="flex items-center gap-2 flex-wrap mt-2">
                        <span className="badge-sky text-[10px]">
                          <BookOpen className="w-3 h-3" /> {subjectInfo.name}
                        </span>
                        <span className="badge-glow text-[10px]">
                          <Target className="w-3 h-3" /> {quiz.questions.length} سؤال
                        </span>
                        {quiz.timeLimitMinutes && quiz.timeLimitMinutes > 0 && (
                          <span className="badge-gold text-[10px]">
                            <Clock className="w-3 h-3" /> {quiz.timeLimitMinutes} دقيقة
                          </span>
                        )}
                        <span className="badge-emerald text-[10px]">
                          <Trophy className="w-3 h-3" /> +{quiz.pointsReward} XP
                        </span>
                      </div>
                    </div>
                  </div>

                  {/* Status / action */}
                  <div className="flex flex-col items-end gap-2 shrink-0">
                    {submission ? (
                      <>
                        <span className={clsx("text-[10px] flex items-center gap-1 px-2.5 py-0.5 rounded-full font-bold border",
                          submission.passed
                            ? "bg-emerald-500/15 text-emerald-300 border-emerald-400/30"
                            : "bg-rose-500/15 text-rose-300 border-rose-400/30")}>
                          {submission.passed
                            ? <><CheckCircle2 className="w-3 h-3" /> اجتازت ({submission.percentage}%)</>
                            : <><AlertCircle className="w-3 h-3" /> لم تجتز ({submission.percentage}%)</>
                          }
                        </span>
                        <button
                          onClick={() => navigate(`/quizzes/${quiz.id}/results`)}
                          className="btn-glow text-[11px] px-3 py-1.5 flex items-center gap-1"
                        >
                          عرض النتائج <ChevronRight className="w-3 h-3" />
                        </button>
                      </>
                    ) : (
                      <>
                        <span className="badge-gold text-[10px] flex items-center gap-1">
                          <Clock className="w-3 h-3" /> لم تُختبَر
                        </span>
                        <button
                          onClick={() => navigate(`/quizzes/${quiz.id}`)}
                          className="btn-gold text-[11px] px-3 py-1.5 flex items-center gap-1"
                        >
                          ابدأ الاختبار <ArrowUpRight className="w-3 h-3" />
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* STUDY TAB */}
      {activeTab === 'study' && (
        <div className="space-y-3 animate-fade-in">
          {studyMaterials.length === 0 && (
            <div className="card-premium p-8 text-center">
              <BookOpen className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300">لا توجد مواد دراسية متاحة</h3>
              <p className="text-xs text-slate-500 mt-1">سيتم إضافة المواد الدراسية والألحان قريباً.</p>
            </div>
          )}

          {/* Group by subject */}
          {Object.entries(SUBJECT_INFO).map(([subjectKey, info]) => {
            const materials = studyMaterials.filter(m => m.subject === subjectKey);
            if (materials.length === 0) return null;
            const expanded = expandedSubjects[subjectKey] ?? true;
            return (
              <div key={subjectKey} className="card-premium overflow-hidden">
                <button
                  onClick={() => toggleSubject(subjectKey)}
                  className="w-full p-4 flex items-center justify-between hover:bg-white/5 transition-colors"
                >
                  <div className="flex items-center gap-3">
                    <div
                      className="w-10 h-10 rounded-xl flex items-center justify-center text-xl border-2"
                      style={{
                        background: `linear-gradient(135deg, ${info.color}40, ${info.color})`,
                        borderColor: info.color,
                      }}
                    >
                      {info.icon}
                    </div>
                    <div className="text-right">
                      <h3 className="font-extrabold text-white text-sm">{info.name}</h3>
                      <p className="text-[10px] text-slate-400">{materials.length} مادة دراسية</p>
                    </div>
                  </div>
                  <ChevronRight className={clsx("w-4 h-4 text-slate-400 transition-transform", expanded && "rotate-90")} />
                </button>
                {expanded && (
                  <div className="px-4 pb-4 space-y-2 animate-fade-in">
                    {materials.map((mat, idx) => (
                      <div key={mat.id} className="p-3 rounded-xl bg-white/5 border border-white/10 flex items-center justify-between gap-2">
                        <div className="min-w-0 flex-1">
                          <p className="font-bold text-white text-sm truncate">{mat.title}</p>
                          {mat.description && (
                            <p className="text-[11px] text-slate-400 mt-0.5 line-clamp-1">{mat.description}</p>
                          )}
                          <div className="flex items-center gap-2 flex-wrap mt-1.5">
                            {mat.audioUrl && (
                              <span className="badge-emerald text-[9px]">🎵 صوت</span>
                            )}
                            {mat.videoUrl && (
                              <span className="badge-rose text-[9px]">🎥 فيديو</span>
                            )}
                            {mat.attachmentUrl && (
                              <span className="badge-sky text-[9px]">📄 مرفق</span>
                            )}
                            {mat.content && (
                              <span className="badge-glow text-[9px]">📝 نص</span>
                            )}
                          </div>
                        </div>
                        <button
                          onClick={() => navigate('/study')}
                          className="btn-glow text-[10px] px-3 py-1.5 shrink-0 flex items-center gap-1"
                        >
                          دراسة <ChevronRight className="w-3 h-3" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* LEADERBOARD TAB */}
      {activeTab === 'leaderboard' && (
        <div className="space-y-3 animate-fade-in">
          {/* Top 3 podium */}
          {leaderboard.length >= 3 && (
            <div className="grid grid-cols-3 gap-2">
              {[1, 0, 2].map(podiumIdx => {
                const entry = leaderboard[podiumIdx];
                if (!entry) return null;
                const podiumStyle = podiumIdx === 0
                  ? { color: '#FFD700', icon: '👑', label: 'المركز الأول' }
                  : podiumIdx === 1
                  ? { color: '#C0C0C0', icon: '🥈', label: 'المركز الثاني' }
                  : { color: '#CD7F32', icon: '🥉', label: 'المركز الثالث' };
                return (
                  <div key={entry.id} className={clsx(
                    "card-premium p-3 flex flex-col items-center text-center border-2",
                    podiumIdx === 0 && "animate-bounce-soft -mt-2"
                  )} style={{ borderColor: podiumStyle.color }}>
                    <div className="text-2xl mb-1">{podiumStyle.icon}</div>
                    <div
                      className="w-12 h-12 rounded-full flex items-center justify-center text-white font-black text-lg border-2"
                      style={{
                        borderColor: podiumStyle.color,
                        background: entry.photoUrl ? 'transparent' : `linear-gradient(135deg, ${entry.levelColor}, ${podiumStyle.color})`
                      }}
                    >
                      {entry.photoUrl
                        ? <img src={entry.photoUrl} alt={entry.fullName} className="w-full h-full rounded-full object-cover" />
                        : entry.fullName.charAt(0)
                      }
                    </div>
                    <p className="text-[10px] font-bold text-white mt-1.5 truncate w-full">{entry.isMe ? 'أنت' : entry.fullName}</p>
                    <span className="text-[9px]" style={{ color: entry.levelColor }}>
                      {entry.levelIcon} {entry.levelTitle}
                    </span>
                    <p className="text-xs font-black font-mono mt-0.5" style={{ color: podiumStyle.color }}>
                      {entry.totalXP.toLocaleString('en-US')}
                    </p>
                    <span className="text-[8px] text-slate-500">XP</span>
                  </div>
                );
              })}
            </div>
          )}

          {/* Ranks 4-10 */}
          <div className="card-premium p-3">
            <div className="space-y-1.5">
              {leaderboard.slice(0, 10).map((entry, idx) => {
                if (idx < 3) return null; // already shown in podium
                return (
                  <div key={entry.id} className={clsx(
                    "flex items-center justify-between p-2.5 rounded-xl border transition-all",
                    entry.isMe
                      ? "bg-amber-500/10 border-amber-400/40 shadow-md"
                      : "bg-white/5 border-white/10"
                  )}>
                    <div className="flex items-center gap-2.5 min-w-0">
                      <span className="w-7 h-7 rounded-full bg-white/5 border border-white/10 flex items-center justify-center text-xs font-black text-slate-300 shrink-0">
                        {idx + 1}
                      </span>
                      <div
                        className="w-8 h-8 rounded-full flex items-center justify-center text-white font-bold text-sm border-2 shrink-0"
                        style={{
                          borderColor: entry.levelColor,
                          background: entry.photoUrl ? 'transparent' : `linear-gradient(135deg, ${entry.levelColor}, ${entry.levelColor}80)`
                        }}
                      >
                        {entry.photoUrl
                          ? <img src={entry.photoUrl} alt={entry.fullName} className="w-full h-full rounded-full object-cover" />
                          : entry.fullName.charAt(0)
                        }
                      </div>
                      <div className="min-w-0">
                        <p className={clsx("font-bold text-sm truncate", entry.isMe ? "text-amber-300" : "text-white")}>
                          {entry.isMe ? 'أنت' : entry.fullName}
                        </p>
                        <span className="text-[9px]" style={{ color: entry.levelColor }}>
                          {entry.levelIcon} {entry.levelTitle}
                        </span>
                      </div>
                    </div>
                    <div className="text-left shrink-0">
                      <p className="font-black text-sm font-mono text-gradient-purple">
                        {entry.totalXP.toLocaleString('en-US')}
                      </p>
                      <p className="text-[9px] text-slate-400">({entry.monthPoints} هذا الشهر)</p>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* My full rank position */}
          {myFullRank.rank > 10 && (
            <div className="card-premium p-4 flex items-center justify-between border-2 border-amber-400/40">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-xl bg-amber-500/20 border border-amber-400/40 flex items-center justify-center">
                  <TrendingUp className="w-5 h-5 text-amber-300" />
                </div>
                <div>
                  <p className="text-[10px] text-slate-400 font-bold">ترتيبك الكلي في الخورس</p>
                  <p className="text-sm font-bold text-white">
                    أنت في المركز <span className="text-amber-300 font-mono">#{myFullRank.rank}</span> من {myFullRank.total} شماس
                  </p>
                </div>
              </div>
              <button
                onClick={() => setActiveTab('points')}
                className="btn-glow text-[10px] px-3 py-1.5 flex items-center gap-1"
              >
                <ArrowUpRight className="w-3 h-3" /> اجمع نقاطاً
              </button>
            </div>
          )}

          {leaderboard.length === 0 && (
            <div className="card-premium p-8 text-center">
              <Users className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <p className="text-xs text-slate-400">لا يوجد متصدرون بعد في خورسك.</p>
            </div>
          )}
        </div>
      )}

      {/* COMPETITIONS TAB */}
      {activeTab === 'competitions' && (
        <div className="space-y-3 animate-fade-in">
          {competitions.length === 0 && (
            <div className="card-premium p-8 text-center">
              <Trophy className="w-12 h-12 text-slate-600 mx-auto mb-3" />
              <h3 className="font-bold text-slate-300">لا توجد مسابقات نشطة حالياً</h3>
              <p className="text-xs text-slate-500 mt-1">ستظهر المسابقات الجماعية بين الخورسات هنا.</p>
            </div>
          )}

          {competitions.map((comp, idx) => (
            <div key={comp.id} className="card-premium p-5 animate-fade-in-up" style={{ animationDelay: `${idx * 0.05}s` }}>
              <div className="flex items-start justify-between gap-3 mb-3">
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <div className="w-9 h-9 rounded-xl bg-purple-500/20 border border-purple-400/30 flex items-center justify-center">
                      <Trophy className="w-5 h-5 text-purple-300" />
                    </div>
                    <h3 className="font-extrabold text-white text-sm truncate">{comp.name}</h3>
                  </div>
                  {comp.description && (
                    <p className="text-[11px] text-slate-400 mt-1.5 line-clamp-2 pr-11">{comp.description}</p>
                  )}
                  <div className="flex items-center gap-2 mt-2 text-[10px] text-slate-400">
                    <Calendar className="w-3 h-3" />
                    {comp.startDate && comp.endDate
                      ? `${formatArDateShort(comp.startDate)} — ${formatArDateShort(comp.endDate)}`
                      : comp.endDate
                      ? `ينتهي: ${formatArDateShort(comp.endDate)}`
                      : 'مفتوحة'
                    }
                  </div>
                </div>

                {/* My group's rank badge */}
                {comp.isParticipating ? (
                  <div className="text-center shrink-0 bg-white/5 px-3 py-2 rounded-xl border border-purple-400/30">
                    <div className="text-xl font-black font-mono" style={{ color: comp.rank && comp.rank <= 3 ? '#FFD700' : '#C4B5FD' }}>
                      {comp.rank ? `#${comp.rank}` : '—'}
                    </div>
                    <div className="text-[9px] text-slate-400 font-bold">من {comp.totalGroups} خورس</div>
                  </div>
                ) : (
                  <span className="badge-sky text-[10px] shrink-0">غير مشارك</span>
                )}
              </div>

              {/* My group's score */}
              {comp.isParticipating && (
                <div className="flex items-center justify-between text-xs p-3 rounded-xl bg-purple-500/10 border border-purple-400/20 mb-3">
                  <span className="text-slate-300 font-bold flex items-center gap-1.5">
                    <TrendingUp className="w-4 h-4 text-purple-300" />
                    نقاط خورسك:
                  </span>
                  <span className="font-mono font-black text-purple-300">{comp.score.toLocaleString('en-US')}</span>
                </div>
              )}

              {/* Top 3 groups */}
              {comp.topParticipants && comp.topParticipants.length > 0 && (
                <div>
                  <p className="text-[10px] font-bold text-slate-400 uppercase tracking-wide mb-2 flex items-center gap-1">
                    <Medal className="w-3 h-3" /> المتصدرون بين الخورسات
                  </p>
                  <div className="space-y-1.5">
                    {comp.topParticipants.map((p, i) => {
                      const isMine = p.groupId === effectiveGroupId;
                      const medal = i === 0 ? '🥇' : i === 1 ? '🥈' : '🥉';
                      return (
                        <div key={p.groupId} className={clsx(
                          "flex items-center justify-between p-2 rounded-lg text-xs border",
                          isMine ? "bg-amber-500/10 border-amber-400/40" : "bg-white/5 border-white/10"
                        )}>
                          <div className="flex items-center gap-2">
                            <span className="text-base">{medal}</span>
                            <span className={clsx("font-bold", isMine ? "text-amber-300" : "text-white")}>
                              {p.groupName}{isMine && ' (خورسك)'}
                            </span>
                          </div>
                          <span className="font-mono font-bold text-slate-300">{p.score.toLocaleString('en-US')}</span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          ))}
        </div>
      )}

      {/* ===================================================================== */}
      {/* REGISTRATION REQUEST MODAL                                             */}
      {/* ===================================================================== */}
      {isModalOpen && (
        <div className="fixed inset-0 bg-slate-950/70 z-50 flex items-center justify-center p-4 backdrop-blur-sm">
          <div className="card-premium w-full max-w-md overflow-hidden animate-scale-in">
            <div className="flex items-center justify-between p-5 border-b border-white/10 bg-gradient-to-l from-purple-600/20 to-indigo-600/20">
              <div className="flex items-center gap-2">
                <PlusCircle className="w-5 h-5 text-purple-300" />
                <h3 className="font-bold text-white">طلب تسجيل نشاط جديد</h3>
              </div>
              <button
                onClick={() => setIsModalOpen(false)}
                className="w-8 h-8 rounded-full bg-white/5 text-slate-400 hover:text-white flex items-center justify-center font-bold transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleRequestRegistration} className="p-6 space-y-4">
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-2">اختر نوع النشاط أو القداس:</label>
                <div className="space-y-2 max-h-56 overflow-y-auto pr-1 no-scrollbar">
                  {activities.map(act => (
                    <label
                      key={act.id}
                      className={clsx(
                        "flex items-center justify-between p-3.5 rounded-xl border-2 cursor-pointer transition-all",
                        selectedActivity === act.id
                          ? "border-purple-500 bg-purple-500/10 shadow-md"
                          : "border-white/10 hover:border-purple-400/40 hover:bg-white/5"
                      )}
                    >
                      <div className="flex items-center gap-2">
                        <input
                          type="radio"
                          name="activity"
                          value={act.id}
                          checked={selectedActivity === act.id}
                          onChange={(e) => setSelectedActivity(e.target.value)}
                          className="w-4 h-4 accent-purple-500"
                        />
                        <span className="font-bold text-white text-xs">{act.name}</span>
                      </div>
                      <span className="badge-emerald text-[10px]">+{act.defaultPoints} XP</span>
                    </label>
                  ))}
                  {activities.length === 0 && (
                    <p className="text-center text-xs text-slate-400 py-4">لا توجد أنشطة متاحة للطلب حالياً.</p>
                  )}
                </div>
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1">ملاحظات إضافية (اختياري):</label>
                <input
                  type="text"
                  placeholder="مثال: قداس الأربعاء بكنيسة مارمرقس..."
                  value={requestNotes}
                  onChange={(e) => setRequestNotes(e.target.value)}
                  className="input-premium"
                />
              </div>

              <button
                type="submit"
                disabled={!selectedActivity || requestLoading}
                className="btn-glow w-full py-3.5 flex items-center justify-center gap-2 disabled:opacity-50 text-sm"
              >
                {requestLoading
                  ? <Loader2 className="w-4 h-4 animate-spin" />
                  : <><CheckCircle className="w-4 h-4" /> إرسال الطلب للخادم</>
                }
              </button>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
