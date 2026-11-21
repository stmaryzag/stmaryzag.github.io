import { useState, useEffect, useMemo, memo } from 'react';
import { useNavigate } from 'react-router-dom';
import { 
  Users, MapPin, Trophy, Activity, ChevronLeft, Clock, Star, Medal, 
  Phone, Bell, CreditCard, Cake, Sparkles, Send, CheckCircle2,
  AlertCircle, Award, UserCheck, Search, Download, Crown, TrendingUp,
  ArrowUpDown, Eye, EyeOff, ExternalLink, ShieldCheck,
  Layers, Copy, Check, RotateCcw, AlertTriangle, Zap
} from 'lucide-react';
import { 
  collection, query, where, onSnapshot, addDoc, 
  doc, updateDoc 
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import { UserData, UserLevel } from '../../types';
import { calculateDeaconLevel, ComputedLevelInfo } from '../../utils/levels';

// ---------------------------------------------------------------------------
// Password generator — excludes ambiguous chars (0/O, 1/l) for readability.
// ---------------------------------------------------------------------------
const generatePassword = (length = 8): string => {
  const chars = 'ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789';
  let p = '';
  for (let i = 0; i < length; i++) p += chars[Math.floor(Math.random() * chars.length)];
  return p;
};

const MONTH_NAMES_AR = [
  'يناير', 'فبراير', 'مارس', 'إبريل', 'مايو', 'يونيو',
  'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'
];

interface RankedDeacon {
  deacon: UserData;
  totalPoints: number;
  monthPoints: number;
  activePoints: number;
  rank: number;
  isDuplicate: boolean;
  rankDisplay: string;
  levelInfo: ComputedLevelInfo;
  teamName: string;
}

// Unified timeline entry for the "آخر النشاطات" feed.
interface ActivityItem {
  id: string;
  type: 'attendance' | 'points' | 'subscription' | 'request';
  title: string;
  subtitle: string;
  timestamp: number; // ms epoch — used for sorting
  icon: typeof Activity;
  color: string; // tailwind bg-* class
}

// Stable default group id — kept local to this file so we don't depend on a
// types.ts export (which may not yet be present in all branches of the codebase).
// For the default group we intentionally do NOT filter queries by groupId so
// legacy records (which have no groupId field) stay visible.
const DEFAULT_GROUP_ID = 'main';

export const AdminDashboard = () => {
  const { userData } = useAuth();
  const navigate = useNavigate();

  // Active group context — multi-group awareness.
  // For DEFAULT_GROUP_ID ('main') we intentionally do NOT filter queries by
  // groupId because legacy records (created before multi-group support)
  // have NO groupId field set and would otherwise be hidden.
  const { activeGroupId, activeGroup } = useGroup();
  const effectiveGroupId = activeGroupId || DEFAULT_GROUP_ID;
  const activeGroupName = activeGroup?.name || 'الخورس الحالي';
  const isDefaultGroup = effectiveGroupId === DEFAULT_GROUP_ID;

  const [deacons, setDeacons] = useState<UserData[]>([]);
  const [todaysBirthdays, setTodaysBirthdays] = useState<UserData[]>([]);
  const [upcomingBirthdays, setUpcomingBirthdays] = useState<UserData[]>([]);
  const [congratsSent, setCongratsSent] = useState<Record<string, boolean>>({});
  const [congratsLoading, setCongratsLoading] = useState<string | null>(null);

  // Points tracking states
  const [totalPointsMap, setTotalPointsMap] = useState<Record<string, number>>({});
  const [monthPointsMap, setMonthPointsMap] = useState<Record<string, number>>({});
  const [levels, setLevels] = useState<UserLevel[]>([]);
  const [teamsMap, setTeamsMap] = useState<Record<string, string>>({});
  
  // Leaderboard filters
  const [rankingMode, setRankingMode] = useState<'month' | 'total'>('month');
  const [searchTerm, setSearchTerm] = useState('');
  const [selectedTeamFilter, setSelectedTeamFilter] = useState('');
  const [tableRowsLimit, setTableRowsLimit] = useState<number>(20);

  // Subscriptions quick count for current month
  const now = new Date();
  const currentMonthNum = now.getMonth() + 1;
  const currentMonthNameAr = MONTH_NAMES_AR[now.getMonth()];
  const currentMonthKey = `${now.getFullYear()}-${String(currentMonthNum).padStart(2, '0')}`;
  const [paidSubsCount, setPaidSubsCount] = useState(0);

  // -----------------------------------------------------------------------
  // NEW: Group accounts (CRITICAL — username + password per user req #5),
  // activity feed, alerts panel, error banner (fixes silent catches).
  // -----------------------------------------------------------------------
  const [groupAccounts, setGroupAccounts] = useState<UserData[]>([]);
  const [showPasswordMap, setShowPasswordMap] = useState<Record<string, boolean>>({});
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [resettingId, setResettingId] = useState<string | null>(null);

  // Activity feed snapshots
  const [recentAttendance, setRecentAttendance] = useState<any[]>([]);
  const [recentPoints, setRecentPoints] = useState<any[]>([]);
  const [recentSubscriptions, setRecentSubscriptions] = useState<any[]>([]);
  const [pendingRequests, setPendingRequests] = useState<any[]>([]);
  const [unpaidSubsCount, setUnpaidSubsCount] = useState(0);
  const [recentAttendanceByDeacon, setRecentAttendanceByDeacon] = useState<Record<string, number>>({});

  // Top-level error banner — surfaces failures instead of swallowing them.
  const [dashboardError, setDashboardError] = useState<string | null>(null);

  useEffect(() => {
    setDashboardError(null);

    // -----------------------------------------------------------------
    // 1. Deacons in the active group. We de-duplicate via a Map by id —
    //    previously a deacon appearing in multiple teams could be shown
    //    twice in the leaderboard.
    // -----------------------------------------------------------------
    const deaconsRef = isDefaultGroup
      ? collection(db, 'users')
      : query(collection(db, 'users'), where('groupId', '==', effectiveGroupId));
    const unsub = onSnapshot(
      query(deaconsRef as any, where('role', '==', 'deacon')),
      (snap) => {
        const deaconMap = new Map<string, UserData>();
        snap.docs.forEach(d => {
          const u = { id: d.id, ...(d.data() as Record<string, unknown>) } as UserData;
          deaconMap.set(u.id, u); // de-dup by id
        });
        const allDeacons = Array.from(deaconMap.values());
        setDeacons(allDeacons);

        // Calculate Birthdays — also de-duplicated via Map.
        const todayDay = now.getDate();
        const todayMonth = now.getMonth() + 1;

        const todayMap = new Map<string, UserData>();
        const upcomingMap = new Map<string, UserData>();

        allDeacons.forEach(deacon => {
          if (!deacon.birthDate) return;
          let bDay = 0;
          let bMonth = 0;
          const cleanDate = deacon.birthDate.trim();

          if (cleanDate.includes('-')) {
            const parts = cleanDate.split('-');
            if (parts.length === 3) {
              if (parts[0].length === 4) { // YYYY-MM-DD
                bMonth = parseInt(parts[1], 10);
                bDay = parseInt(parts[2], 10);
              } else { // DD-MM-YYYY
                bDay = parseInt(parts[0], 10);
                bMonth = parseInt(parts[1], 10);
              }
            }
          } else if (cleanDate.includes('/')) {
            const parts = cleanDate.split('/');
            if (parts.length === 3) {
              bDay = parseInt(parts[0], 10);
              bMonth = parseInt(parts[1], 10);
            }
          }

          if (bDay === todayDay && bMonth === todayMonth) {
            todayMap.set(deacon.id, deacon);
          } else if (bMonth === todayMonth && bDay > todayDay && bDay <= todayDay + 7) {
            upcomingMap.set(deacon.id, deacon);
          }
        });

        setTodaysBirthdays(Array.from(todayMap.values()));
        setUpcomingBirthdays(Array.from(upcomingMap.values()));
      },
      (err) => {
        console.error('Failed to load deacons:', err);
        setDashboardError('تعذّر تحميل قائمة الشمامسة. حاول مرة أخرى.');
      }
    );

    // -----------------------------------------------------------------
    // 1b. ALL users in the active group (for credentials card) — admins,
    //     assistants, deacons, parents. Sorted by role then name.
    // -----------------------------------------------------------------
    const accountsRef = isDefaultGroup
      ? collection(db, 'users')
      : query(collection(db, 'users'), where('groupId', '==', effectiveGroupId));
    const unsubAccounts = onSnapshot(accountsRef as any, (snap) => {
      const map = new Map<string, UserData>();
      snap.docs.forEach(d => {
        const u = { id: d.id, ...(d.data() as Record<string, unknown>) } as UserData;
        map.set(u.id, u); // de-dup
      });
      const accounts = Array.from(map.values());
      const roleOrder: Record<string, number> = { admin: 0, assistant: 1, deacon: 2, parent: 3 };
      accounts.sort((a, b) => {
        const ra = roleOrder[a.role] ?? 99;
        const rb = roleOrder[b.role] ?? 99;
        if (ra !== rb) return ra - rb;
        return (a.fullName || '').localeCompare(b.fullName || '', 'ar');
      });
      setGroupAccounts(accounts);
    }, (err) => {
      console.error('Failed to load accounts:', err);
      setDashboardError('تعذّر تحميل حسابات المجموعة.');
    });

    // -----------------------------------------------------------------
    // 2. Points (group-scoped) — SUM (don't overwrite). Also keep the
    //    last 10 events for the activity feed.
    // -----------------------------------------------------------------
    const pointsRef = isDefaultGroup
      ? collection(db, 'points_log')
      : query(collection(db, 'points_log'), where('groupId', '==', effectiveGroupId));
    const unsubPoints = onSnapshot(pointsRef as any, (snap) => {
      const totalPts: Record<string, number> = {};
      const monthPts: Record<string, number> = {};
      const recentList: any[] = [];

      snap.docs.forEach(docSnap => {
        const data = docSnap.data();
        if (!data.deaconId) return;
        const pts = Number(data.points) || 0;
        // SUM rather than overwrite (fixes a legacy duplication bug where
        // multiple point entries for the same deacon were overwriting each
        // other instead of accumulating).
        totalPts[data.deaconId] = (totalPts[data.deaconId] || 0) + pts;
        if (data.monthKey === currentMonthKey) {
          monthPts[data.deaconId] = (monthPts[data.deaconId] || 0) + pts;
        }
        recentList.push({
          id: docSnap.id,
          ...data,
          _ts: data.date ? new Date(data.date).getTime() : 0
        });
      });

      setTotalPointsMap(totalPts);
      setMonthPointsMap(monthPts);
      recentList.sort((a, b) => (b._ts || 0) - (a._ts || 0));
      setRecentPoints(recentList.slice(0, 10));
    }, (err) => {
      console.error('Failed to load points:', err);
      setDashboardError('تعذّر تحميل سجل النقاط.');
    });

    // -----------------------------------------------------------------
    // 3. Levels (group-scoped)
    // -----------------------------------------------------------------
    const levelsRef = isDefaultGroup
      ? collection(db, 'levels')
      : query(collection(db, 'levels'), where('groupId', '==', effectiveGroupId));
    const unsubLevels = onSnapshot(levelsRef as any, (snap) => {
      const lvls = snap.docs.map(d => ({ id: d.id, ...d.data() } as UserLevel));
      lvls.sort((a, b) => a.levelNumber - b.levelNumber);
      setLevels(lvls);
    }, (err) => {
      console.error('Failed to load levels:', err);
      setDashboardError('تعذّر تحميل الرتب.');
    });

    // -----------------------------------------------------------------
    // 4. Teams (group-scoped)
    // -----------------------------------------------------------------
    const teamsRef = isDefaultGroup
      ? collection(db, 'teams')
      : query(collection(db, 'teams'), where('groupId', '==', effectiveGroupId));
    const unsubTeams = onSnapshot(teamsRef as any, (snap) => {
      const tmMap: Record<string, string> = {};
      snap.docs.forEach(d => {
        const data = d.data();
        tmMap[d.id] = data.name || 'فريق';
      });
      setTeamsMap(tmMap);
    }, (err) => {
      console.error('Failed to load teams:', err);
      setDashboardError('تعذّر تحميل الفرق.');
    });

    // -----------------------------------------------------------------
    // 5. Subscriptions for current month. We fetch by monthKey only and
    //    split paid/unpaid + filter by groupId in memory to avoid needing
    //    a composite index on (groupId, monthKey, paid).
    // -----------------------------------------------------------------
    const qSubs = query(collection(db, 'subscriptions'), where('monthKey', '==', currentMonthKey));
    const unsubSubs = onSnapshot(qSubs, (snap) => {
      let paid = 0;
      let unpaid = 0;
      const recentList: any[] = [];
      snap.docs.forEach(d => {
        const data = d.data() as any;
        // Filter by group in memory (or accept legacy records w/o groupId
        // when we are on the default group).
        const belongsToGroup = isDefaultGroup
          ? (!data.groupId || data.groupId === effectiveGroupId)
          : data.groupId === effectiveGroupId;
        if (!belongsToGroup) return;
        if (data.paid) paid += 1; else unpaid += 1;
        recentList.push({
          id: d.id,
          ...data,
          _ts: data.paidAt ? new Date(data.paidAt).getTime() : 0
        });
      });
      setPaidSubsCount(paid);
      setUnpaidSubsCount(unpaid);
      recentList.sort((a, b) => (b._ts || 0) - (a._ts || 0));
      setRecentSubscriptions(recentList.slice(0, 5));
    }, (err) => {
      console.error('Failed to load subscriptions:', err);
      setDashboardError('تعذّر تحميل الاشتراكات.');
    });

    // -----------------------------------------------------------------
    // 6. Attendance records — for activity feed + inactive deacons
    //    (0 attendance in last 2 weeks).
    // -----------------------------------------------------------------
    const twoWeeksAgo = new Date();
    twoWeeksAgo.setDate(twoWeeksAgo.getDate() - 14);
    const twoWeeksAgoMs = twoWeeksAgo.getTime();

    const attendanceRef = isDefaultGroup
      ? collection(db, 'attendance_records')
      : query(collection(db, 'attendance_records'), where('groupId', '==', effectiveGroupId));
    const unsubAttendance = onSnapshot(attendanceRef as any, (snap) => {
      const list: any[] = [];
      const recentByDeacon: Record<string, number> = {};
      snap.docs.forEach(d => {
        const data = d.data() as any;
        const ts = data.date ? new Date(data.date).getTime() : 0;
        list.push({ id: d.id, ...data, _ts: ts });
        if (ts >= twoWeeksAgoMs) {
          recentByDeacon[data.deaconId] = (recentByDeacon[data.deaconId] || 0) + 1;
        }
      });
      list.sort((a, b) => (b._ts || 0) - (a._ts || 0));
      setRecentAttendance(list.slice(0, 10));
      setRecentAttendanceByDeacon(recentByDeacon);
    }, (err) => {
      console.error('Failed to load attendance:', err);
      setDashboardError('تعذّر تحميل سجل الحضور.');
    });

    // -----------------------------------------------------------------
    // 7. Pending registration requests (group-scoped)
    // -----------------------------------------------------------------
    const requestsRef = isDefaultGroup
      ? collection(db, 'registration_requests')
      : query(collection(db, 'registration_requests'), where('groupId', '==', effectiveGroupId));
    const unsubRequests = onSnapshot(
      isDefaultGroup ? query(requestsRef as any, where('status', '==', 'pending')) : requestsRef as any,
      (snap) => {
        let list = snap.docs.map(d => ({ id: d.id, ...d.data() } as any));
        // For default group, also filter out pending requests that belong to
        // a non-default group (legacy records w/o groupId stay visible).
        if (!isDefaultGroup) {
          list = list.filter(r => r.groupId === effectiveGroupId);
        }
        setPendingRequests(list);
      },
      (err) => {
        console.error('Failed to load requests:', err);
        setDashboardError('تعذّر تحميل طلبات التسجيل.');
      }
    );

    return () => {
      unsub();
      unsubAccounts();
      unsubPoints();
      unsubLevels();
      unsubTeams();
      unsubSubs();
      unsubAttendance();
      unsubRequests();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentMonthKey, effectiveGroupId, isDefaultGroup]);

  // -----------------------------------------------------------------
  // Reset password: generate a new random `tempPassword` and write it
  // to the user's Firestore document.
  //
  // IMPORTANT LIMITATION: this does NOT update the Firebase Auth
  // password — the client SDK cannot change another user's password
  // without their current credentials. A Cloud Function using the
  // Admin SDK (admin.auth().updateUser(uid, { password })) is required
  // to fully reset the auth credential. Until that function is deployed,
  // the new tempPassword is only useful for admin onboarding / recovery
  // display in this dashboard.
  // -----------------------------------------------------------------
  const handleResetPassword = async (account: UserData) => {
    if (!account.id) return;
    setResettingId(account.id);
    setDashboardError(null);
    try {
      const newPass = generatePassword(10);
      await updateDoc(doc(db, 'users', account.id), { tempPassword: newPass });
      // onSnapshot on `groupAccounts` will refresh the row automatically.
    } catch (e: any) {
      console.error('Reset password failed:', e);
      setDashboardError(
        `تعذّر إعادة تعيين كلمة المرور لـ ${account.fullName}: ${e?.message || e}`
      );
    } finally {
      setResettingId(null);
    }
  };

  const handleCopyUsername = async (account: UserData) => {
    try {
      await navigator.clipboard.writeText(account.username || '');
      setCopiedId(account.id);
      setTimeout(() => setCopiedId(null), 1500);
    } catch (e) {
      console.error('Copy failed:', e);
      setDashboardError('تعذّر نسخ اسم المستخدم.');
    }
  };

  // Send Birthday Notification to Deacon
  const handleSendBirthdayGreeting = async (deacon: UserData) => {
    setCongratsLoading(deacon.id);
    setDashboardError(null);
    try {
      const message = `رسالة من كنيسة السيدة العذراء وماريوحنا الرسول خورس الشمامسة : كل سنة وانت طيب يا ${deacon.fullName} نتمنى لك النجاح دائما 🎉🎂`;
      
      await addDoc(collection(db, 'notifications_inbox'), {
        userId: deacon.id,
        title: '🎂 تهنئة خاصة بعيد ميلادك المبارك',
        body: message,
        date: new Date().toISOString(),
        read: false,
        type: 'birthday',
        icon: 'Cake',
        groupId: effectiveGroupId
      });

      // Also add points reward for birthday!
      await addDoc(collection(db, 'points_log'), {
        deaconId: deacon.id,
        reason: 'هدية عيد الميلاد المبارك 🎂',
        points: 10,
        date: new Date().toISOString(),
        addedBy: userData?.id || 'admin',
        monthKey: currentMonthKey,
        groupId: effectiveGroupId
      });

      setCongratsSent(prev => ({ ...prev, [deacon.id]: true }));
    } catch (e: any) {
      console.error('Birthday greeting failed:', e);
      setDashboardError(`تعذّر إرسال التهنئة لـ ${deacon.fullName}: ${e?.message || e}`);
    } finally {
      setCongratsLoading(null);
    }
  };

  // Calculate descending points rankings (Dense Ranking - الخيار ب مع تمييز المكرر)
  const rankedList: RankedDeacon[] = useMemo(() => {
    const list = deacons.map(d => {
      const tot = Number(totalPointsMap[d.id]) || 0;
      const mon = Number(monthPointsMap[d.id]) || 0;
      const active = rankingMode === 'month' ? mon : tot;
      const lvl = calculateDeaconLevel(tot, levels);
      const tm = d.teamId && teamsMap[d.teamId] ? teamsMap[d.teamId] : (d.grade || 'عام');
      return {
        deacon: d,
        totalPoints: tot,
        monthPoints: mon,
        activePoints: active,
        rank: 0,
        isDuplicate: false,
        rankDisplay: '',
        levelInfo: lvl,
        teamName: tm
      };
    });

    // 1. Sort descending by active points, then total points, then alphabetical name
    list.sort((a, b) => {
      if (b.activePoints !== a.activePoints) {
        return b.activePoints - a.activePoints;
      }
      if (b.totalPoints !== a.totalPoints) {
        return b.totalPoints - a.totalPoints;
      }
      return (a.deacon.fullName || '').localeCompare(b.deacon.fullName || '', 'ar');
    });

    // 2. Count frequency of each active points score
    const scoreCounts: Record<number, number> = {};
    list.forEach(item => {
      scoreCounts[item.activePoints] = (scoreCounts[item.activePoints] || 0) + 1;
    });

    // 3. Dense Ranking calculation (1, 2, 3...) with duplicate detection
    let currentRank = 0;
    let lastScore: number | null = null;

    return list.map((item) => {
      if (lastScore === null || item.activePoints !== lastScore) {
        currentRank += 1;
        lastScore = item.activePoints;
      }

      const isDup = (scoreCounts[item.activePoints] || 0) > 1 && item.activePoints > 0;
      const rankDisplay = isDup ? `${currentRank} (مكرر)` : `${currentRank}`;

      return {
        ...item,
        rank: currentRank,
        isDuplicate: isDup,
        rankDisplay
      };
    });
  }, [deacons, totalPointsMap, monthPointsMap, rankingMode, levels, teamsMap]);

  // Filter list by search term and team
  const filteredRankedList = useMemo(() => {
    return rankedList.filter(item => {
      const matchesSearch = !searchTerm.trim() || 
        item.deacon.fullName?.toLowerCase().includes(searchTerm.toLowerCase()) ||
        item.deacon.username?.toLowerCase().includes(searchTerm.toLowerCase());
      
      const matchesTeam = !selectedTeamFilter || item.deacon.teamId === selectedTeamFilter || item.teamName === selectedTeamFilter;

      return matchesSearch && matchesTeam;
    });
  }, [rankedList, searchTerm, selectedTeamFilter]);

  // Top 3 Ranks Podium (All deacons holding ranks 1, 2, 3)
  const topRank1 = useMemo(() => rankedList.filter(item => item.rank === 1 && item.activePoints > 0), [rankedList]);
  const topRank2 = useMemo(() => rankedList.filter(item => item.rank === 2 && item.activePoints > 0), [rankedList]);
  const topRank3 = useMemo(() => rankedList.filter(item => item.rank === 3 && item.activePoints > 0), [rankedList]);
  const hasTopPodium = topRank1.length > 0;

  // Overall points stats
  const pointsStats = useMemo(() => {
    const totalVals = Object.values(totalPointsMap) as number[];
    const monthVals = Object.values(monthPointsMap) as number[];
    const totalPointsSum = totalVals.reduce((a, b) => a + (Number(b) || 0), 0);
    const monthPointsSum = monthVals.reduce((a, b) => a + (Number(b) || 0), 0);
    const activeDeaconsWithPoints = monthVals.filter(p => (Number(p) || 0) > 0).length;
    const maxScore = rankedList.length > 0 ? (rankedList[0].activePoints || 0) : 0;
    const currentSum = rankingMode === 'month' ? monthPointsSum : totalPointsSum;
    const avgScore = deacons.length > 0 ? Math.round(currentSum / deacons.length) : 0;

    return {
      totalPointsSum,
      monthPointsSum,
      activeDeaconsWithPoints,
      maxScore,
      avgScore
    };
  }, [totalPointsMap, monthPointsMap, deacons, rankedList, rankingMode]);

  // Unique teams list for filter dropdown
  const uniqueTeams = useMemo(() => {
    const teamsSet = new Set<string>();
    deacons.forEach(d => {
      const tName = d.teamId && teamsMap[d.teamId] ? teamsMap[d.teamId] : d.grade;
      if (tName) teamsSet.add(tName);
    });
    return Array.from(teamsSet);
  }, [deacons, teamsMap]);

  // Export to CSV
  const handleExportCSV = () => {
    const headers = ['الترتيب', 'حالة الترتيب', 'الاسم الكامل', 'اسم المستخدم', 'الفريق / المرحلة', 'الرتبة والمستوى', `نقاط ${currentMonthNameAr} ${now.getFullYear()}`, 'إجمالي النقاط الكلي'];
    const rows = filteredRankedList.map(item => [
      item.rank,
      item.isDuplicate ? '"مكرر"' : '"عادي"',
      `"${item.deacon.fullName || ''}"`,
      `"${item.deacon.username || ''}"`,
      `"${item.teamName || ''}"`,
      `"${item.levelInfo.title}"`,
      item.monthPoints,
      item.totalPoints
    ]);

    const csvContent = '\uFEFF' + [headers.join(','), ...rows.map(r => r.join(','))].join('\n');
    const blob = new Blob([csvContent], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.setAttribute('href', url);
    link.setAttribute('download', `كشف_ترتيب_نقاط_الشمامسة_${currentMonthKey}.csv`);
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
  };

  // -------------------------------------------------------------------
  // MEMO: Unified "آخر النشاطات" feed (last 10 actions across the group).
  // Merges attendance / points / subscriptions / requests snapshots.
  // -------------------------------------------------------------------
  const recentActivityFeed: ActivityItem[] = useMemo(() => {
    const items: ActivityItem[] = [];

    recentAttendance.forEach((a) => {
      items.push({
        id: `att-${a.id}`,
        type: 'attendance',
        title: `حضور: ${a.deaconName || 'شماس'}`,
        subtitle: a.activityName || 'نشاط',
        timestamp: a._ts || 0,
        icon: UserCheck,
        color: 'bg-teal-500'
      });
    });

    recentPoints.forEach((p) => {
      const pts = Number(p.points) || 0;
      items.push({
        id: `pts-${p.id}`,
        type: 'points',
        title: `${pts > 0 ? '+' : ''}${pts} نقطة`,
        subtitle: p.reason || 'إضافة نقاط',
        timestamp: p._ts || 0,
        icon: Star,
        color: pts >= 0 ? 'bg-amber-500' : 'bg-rose-500'
      });
    });

    recentSubscriptions.forEach((s) => {
      items.push({
        id: `sub-${s.id}`,
        type: 'subscription',
        title: s.paid ? `اشتراك مدفوع — ${s.deaconName || ''}` : `اشتراك غير مدفوع — ${s.deaconName || ''}`,
        subtitle: `${s.monthKey || currentMonthKey} • 30 ج`,
        timestamp: s._ts || 0,
        icon: CreditCard,
        color: s.paid ? 'bg-emerald-500' : 'bg-rose-400'
      });
    });

    pendingRequests.forEach((r) => {
      items.push({
        id: `req-${r.id}`,
        type: 'request',
        title: `طلب تسجيل: ${r.fullName || 'زائر'}`,
        subtitle: r.phone || r.area || '',
        timestamp: r.createdAt ? new Date(r.createdAt).getTime() : 0,
        icon: Clock,
        color: 'bg-indigo-500'
      });
    });

    items.sort((a, b) => b.timestamp - a.timestamp);
    return items.slice(0, 10);
  }, [recentAttendance, recentPoints, recentSubscriptions, pendingRequests, currentMonthKey]);

  // -------------------------------------------------------------------
  // MEMO: Alerts panel data — inactive deacons + unpaid + pending reqs.
  // -------------------------------------------------------------------
  const inactiveDeacons = useMemo(() => {
    return deacons.filter(d => !(recentAttendanceByDeacon[d.id] > 0));
  }, [deacons, recentAttendanceByDeacon]);

  const alerts = useMemo(() => {
    const list: Array<{
      id: string;
      severity: 'warning' | 'info' | 'danger';
      title: string;
      detail: string;
      actionLabel?: string;
      actionPath?: string;
    }> = [];

    if (inactiveDeacons.length > 0) {
      list.push({
        id: 'inactive-deacons',
        severity: 'warning',
        title: `${inactiveDeacons.length} شماس بدون حضور في آخر أسبوعين`,
        detail: 'يمكنك متابعتهم عبر قسم الافتقاد أو الحضور.',
        actionLabel: 'سجل حضور',
        actionPath: '/admin/attendance'
      });
    }

    if (unpaidSubsCount > 0) {
      list.push({
        id: 'unpaid-subs',
        severity: 'danger',
        title: `${unpaidSubsCount} اشتراك غير مسدد لشهر ${currentMonthNameAr}`,
        detail: 'متابعة تحصيل الـ 30 ج للشمامسة المتأخرين.',
        actionLabel: 'إدارة الاشتراكات',
        actionPath: '/admin/subscriptions'
      });
    }

    if (pendingRequests.length > 0) {
      list.push({
        id: 'pending-requests',
        severity: 'info',
        title: `${pendingRequests.length} طلب تسجيل بانتظار المراجعة`,
        detail: 'راجع والموافقة على الطلبات الجديدة.',
        actionLabel: 'مراجعة الطلبات',
        actionPath: '/admin/requests'
      });
    }

    if (todaysBirthdays.length > 0) {
      list.push({
        id: 'birthdays-today',
        severity: 'info',
        title: `${todaysBirthdays.length} عيد ميلاد اليوم 🎂`,
        detail: todaysBirthdays.map(d => d.fullName).join('، '),
        actionLabel: 'إرسال تهنئة',
        actionPath: '' // in-page scroll, no navigation
      });
    }

    return list;
  }, [inactiveDeacons, unpaidSubsCount, pendingRequests, todaysBirthdays, currentMonthNameAr]);

  // -------------------------------------------------------------------
  // MEMO: Active-deacons count (deacon role, in this group) — surfaced
  // in the header badge alongside total accounts and paid subscriptions.
  // -------------------------------------------------------------------
  const activeDeaconsCount = useMemo(
    () => deacons.filter(d => d.role === 'deacon').length,
    [deacons]
  );

  const sections = [
    {
      title: 'تسجيل الحضور السريع والجماعي',
      desc: 'تحضير الشمامسة بنقرة واحدة وتوزيع نقاط القداسات والأنشطة',
      icon: UserCheck,
      color: 'bg-teal-600',
      badge: 'جديد وسريع',
      path: '/admin/attendance'
    },
    {
      title: 'التقارير والإحصائيات الشاملة',
      desc: 'تقارير مفصلة لكل نشاط أو لكل شماس مع المنحنيات البيانية',
      icon: Activity,
      color: 'bg-indigo-600',
      badge: 'جديد',
      path: '/admin/reports'
    },
    {
      title: 'الاشتراكات الشهرية (30 ج)',
      desc: 'متابعة وتسجيل دفع 30 جنيه شهرياً لكل شماس',
      icon: CreditCard,
      color: 'bg-emerald-600',
      badge: `${paidSubsCount} / ${deacons.length} مسدد`,
      path: '/admin/subscriptions'
    },
    {
      title: 'إدارة المستويات والرتب (User Levels)',
      desc: 'تحديد نقاط ومسميات الرتب والترقيات لجميع الشمامسة',
      icon: Award,
      color: 'bg-amber-600',
      path: '/admin/levels'
    },
    {
      title: 'إدارة الحسابات والشمامسة',
      desc: 'إضافة وتعديل الحسابات واستيراد Excel محلياً',
      icon: Users,
      color: 'bg-blue-500',
      badge: `${deacons.length} شماس`,
      path: '/admin/users'
    },
    {
      title: 'إدارة الأنشطة والقداسات',
      desc: 'تحديد الأنشطة ونقاط الحضور والاعتراف',
      icon: Activity,
      color: 'bg-teal-500',
      path: '/admin/activities'
    },
    {
      title: 'إضافة نقاط يدوياً',
      desc: 'تصحيح ومكافآت استثنائية ونقاط إضافية',
      icon: Star,
      color: 'bg-yellow-500',
      path: '/admin/points'
    },
    {
      title: 'مراجعة طلبات التسجيل',
      desc: 'الموافقة على طلبات الأنشطة والاعتراف',
      icon: Clock,
      color: 'bg-indigo-500',
      badge: pendingRequests.length > 0 ? `${pendingRequests.length} طلب` : undefined,
      path: '/admin/requests'
    },
    {
      title: 'قاعة الشرف والأوائل',
      desc: 'أرشيف الفائزين وترتيب الشمامسة شهرياً',
      icon: Medal,
      color: 'bg-amber-500',
      path: '/admin/hall-of-fame'
    },
    {
      title: 'نظام الافتقاد الأسبوعي',
      desc: 'التوزيع الأسبوعي والزيارات الهاتفية والمنزلية',
      icon: Phone,
      color: 'bg-orange-500',
      path: '/admin/afetqad'
    },
    {
      title: 'إدارة الإشعارات والتنبيهات',
      desc: 'إرسال التنبيهات العامة والمجدولة',
      icon: Bell,
      color: 'bg-purple-500',
      path: '/admin/notifications'
    },
    {
      title: 'إدارة مناطق الافتقاد',
      desc: 'المناطق الجغرافية لتوزيع الشمامسة',
      icon: MapPin,
      color: 'bg-rose-500',
      path: '/admin/areas'
    },
    {
      title: 'إدارة الفرق والمجموعات',
      desc: 'المنافسة والتنافس الجماعي بين المجموعات',
      icon: Trophy,
      color: 'bg-cyan-600',
      path: '/admin/teams'
    },
    // --- NEW multi-group admin pages (files created by other agents) ---
    {
      title: 'إدارة المجاميع (الخورسات)',
      desc: 'إنشاء وتعديل وإدارة الخورسات (المجاميع) المتعددة في الموقع',
      icon: Layers,
      color: 'bg-indigo-700',
      badge: 'جديد',
      path: '/admin/groups'
    },
    {
      title: 'المسابقات الجماعية بين الخورسات',
      desc: 'تنظيم المسابقات والتحديات بين الخورسات المختلفة ومتابعة النتائج',
      icon: Trophy,
      color: 'bg-emerald-700',
      badge: 'جديد',
      path: '/admin/competitions'
    }
  ];

  return (
    <div className="space-y-6">
      {/* Visible error banner — surfaces failures instead of swallowing them */}
      {dashboardError && (
        <div className="flex items-start gap-3 bg-rose-50 border border-rose-200 text-rose-800 p-4 rounded-2xl shadow-sm">
          <AlertTriangle className="w-5 h-5 text-rose-500 shrink-0 mt-0.5" />
          <div className="flex-1 text-sm font-medium leading-relaxed">{dashboardError}</div>
          <button
            onClick={() => setDashboardError(null)}
            className="text-rose-500 hover:text-rose-700 text-xs font-bold shrink-0"
          >
            ✕
          </button>
        </div>
      )}

      {/* Header Banner — shows active group name + multi-group stats */}
      <div className="bg-gradient-to-r from-blue-900 via-indigo-900 to-slate-900 text-white p-6 rounded-3xl shadow-lg border border-blue-800/40">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div>
            <span className="inline-block px-3 py-1 bg-blue-500/30 text-blue-200 text-xs font-bold rounded-full mb-2">
              لوحة تحكم: {activeGroupName}
            </span>
            <h2 className="text-2xl font-black">خورس شمامسة كنيسة العذراء وماريوحنا</h2>
            <p className="text-xs text-blue-200/80 mt-1">
              مرحباً {userData?.fullName || 'بك'} • يمكنك إدارة كل أقسام الخدمة والاشتراكات والمتابعة بسهولة
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-3">
            <div className="bg-white/10 backdrop-blur-md p-3.5 rounded-2xl border border-white/15 text-center min-w-[88px]">
              <span className="text-[10px] text-blue-200 block font-bold">إجمالي الحسابات</span>
              <span className="text-xl font-black">{groupAccounts.length}</span>
            </div>
            <div className="bg-white/10 backdrop-blur-md p-3.5 rounded-2xl border border-white/15 text-center min-w-[88px]">
              <span className="text-[10px] text-indigo-200 block font-bold">شمامسة نشطون</span>
              <span className="text-xl font-black text-indigo-200">{activeDeaconsCount}</span>
            </div>
            <div className="bg-white/10 backdrop-blur-md p-3.5 rounded-2xl border border-white/15 text-center min-w-[88px]">
              <span className="text-[10px] text-emerald-200 block font-bold">اشتراك الشهر (30ج)</span>
              <span className="text-xl font-black text-emerald-300">{paidSubsCount}</span>
            </div>
          </div>
        </div>
      </div>

      {/* ===================================================================== */}
      {/* Quick Actions Panel — إجراءات سريعة                                    */}
      {/* ===================================================================== */}
      <div className="bg-white rounded-3xl border border-slate-200 shadow-sm p-5">
        <div className="flex items-center gap-2 mb-3">
          <div className="p-2 bg-indigo-100 text-indigo-700 rounded-xl">
            <Zap className="w-4 h-4" />
          </div>
          <h3 className="text-base font-extrabold text-slate-900">إجراءات سريعة</h3>
        </div>
        <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
          <button
            onClick={() => navigate('/admin/users?add=1')}
            className="flex flex-col items-center gap-1.5 p-3.5 bg-blue-50 hover:bg-blue-100 border border-blue-100 rounded-2xl text-blue-800 transition-colors"
          >
            <Users className="w-5 h-5" />
            <span className="text-xs font-bold">إضافة شماس جديد</span>
          </button>
          <button
            onClick={() => navigate('/admin/attendance')}
            className="flex flex-col items-center gap-1.5 p-3.5 bg-teal-50 hover:bg-teal-100 border border-teal-100 rounded-2xl text-teal-800 transition-colors"
          >
            <UserCheck className="w-5 h-5" />
            <span className="text-xs font-bold">تسجيل حضور سريع</span>
          </button>
          <button
            onClick={() => navigate('/admin/notifications')}
            className="flex flex-col items-center gap-1.5 p-3.5 bg-purple-50 hover:bg-purple-100 border border-purple-100 rounded-2xl text-purple-800 transition-colors"
          >
            <Bell className="w-5 h-5" />
            <span className="text-xs font-bold">إرسال إشعار</span>
          </button>
          <button
            onClick={() => navigate('/admin/points')}
            className="flex flex-col items-center gap-1.5 p-3.5 bg-amber-50 hover:bg-amber-100 border border-amber-100 rounded-2xl text-amber-800 transition-colors"
          >
            <Star className="w-5 h-5" />
            <span className="text-xs font-bold">إضافة نقاط</span>
          </button>
        </div>
      </div>

      {/* ===================================================================== */}
      {/* Two-column grid: Alerts panel + Recent activity feed                   */}
      {/* ===================================================================== */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Alerts Panel — تنبيهات */}
        <div className="bg-white rounded-3xl border border-slate-200 shadow-sm p-5">
          <div className="flex items-center gap-2 mb-3">
            <div className="p-2 bg-rose-100 text-rose-700 rounded-xl">
              <AlertTriangle className="w-4 h-4" />
            </div>
            <h3 className="text-base font-extrabold text-slate-900">تنبيهات</h3>
            {alerts.length > 0 && (
              <span className="px-2 py-0.5 bg-rose-500 text-white text-[10px] font-black rounded-full">
                {alerts.length}
              </span>
            )}
          </div>
          {alerts.length === 0 ? (
            <p className="text-xs text-slate-500 py-4 text-center">
              ✅ لا توجد تنبيهات حالياً. كل شيء على ما يرام.
            </p>
          ) : (
            <ul className="space-y-2.5">
              {alerts.map(a => {
                const tone =
                  a.severity === 'danger'
                    ? 'bg-rose-50 border-rose-200 text-rose-800'
                    : a.severity === 'warning'
                    ? 'bg-amber-50 border-amber-200 text-amber-800'
                    : 'bg-blue-50 border-blue-200 text-blue-800';
                return (
                  <li key={a.id} className={`flex items-start gap-2.5 p-3 rounded-2xl border ${tone}`}>
                    <AlertTriangle className="w-4 h-4 mt-0.5 shrink-0" />
                    <div className="flex-1 min-w-0">
                      <p className="text-xs font-bold leading-snug">{a.title}</p>
                      {a.detail && (
                        <p className="text-[11px] mt-0.5 opacity-80 leading-snug line-clamp-2">{a.detail}</p>
                      )}
                    </div>
                    {a.actionLabel && a.actionPath && (
                      <button
                        onClick={() => navigate(a.actionPath!)}
                        className="text-[11px] font-bold px-2.5 py-1 bg-white/70 hover:bg-white rounded-lg border border-current/20 shrink-0"
                      >
                        {a.actionLabel}
                      </button>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        {/* Recent Activity Feed — آخر النشاطات */}
        <div className="bg-white rounded-3xl border border-slate-200 shadow-sm p-5">
          <div className="flex items-center gap-2 mb-3">
            <div className="p-2 bg-indigo-100 text-indigo-700 rounded-xl">
              <Activity className="w-4 h-4" />
            </div>
            <h3 className="text-base font-extrabold text-slate-900">آخر النشاطات</h3>
            <span className="text-[10px] text-slate-500 font-bold mr-auto">آخر 10 إجراءات في {activeGroupName}</span>
          </div>
          {recentActivityFeed.length === 0 ? (
            <p className="text-xs text-slate-500 py-4 text-center">
              لا توجد نشاطات حديثة بعد.
            </p>
          ) : (
            <ol className="relative space-y-2.5 max-h-80 overflow-y-auto pr-1
                           [&::-webkit-scrollbar]:w-1.5
                           [&::-webkit-scrollbar-thumb]:bg-slate-300
                           [&::-webkit-scrollbar-thumb]:rounded-full
                           [&::-webkit-scrollbar-track]:bg-transparent">
              {recentActivityFeed.map((item, idx) => {
                const Icon = item.icon;
                const timeStr = item.timestamp
                  ? new Date(item.timestamp).toLocaleString('ar-EG', {
                      day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit'
                    })
                  : '';
                return (
                  <li key={item.id} className="flex items-start gap-3">
                    <div className="relative flex flex-col items-center shrink-0">
                      <div className={`w-8 h-8 rounded-full ${item.color} text-white flex items-center justify-center shadow-xs`}>
                        <Icon className="w-4 h-4" />
                      </div>
                      {idx < recentActivityFeed.length - 1 && (
                        <span className="w-px flex-1 bg-slate-200 mt-1 mb-1" />
                      )}
                    </div>
                    <div className="flex-1 min-w-0 pt-1">
                      <p className="text-xs font-bold text-slate-800 leading-snug truncate">{item.title}</p>
                      <p className="text-[11px] text-slate-500 truncate">{item.subtitle}</p>
                      {timeStr && (
                        <p className="text-[10px] text-slate-400 mt-0.5">{timeStr}</p>
                      )}
                    </div>
                  </li>
                );
              })}
            </ol>
          )}
        </div>
      </div>

      {/* ===================================================================== */}
      {/* CRITICAL: Group Accounts (حسابات المجموعة) — username + password card    */}
      {/* Per user req #5: admin dashboard must show username + password.       */}
      {/* ===================================================================== */}
      <div className="bg-white rounded-3xl border border-slate-200 shadow-sm overflow-hidden">
        <div className="p-5 border-b border-slate-100 bg-gradient-to-l from-indigo-50/50 to-white flex items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="p-2.5 bg-indigo-600 text-white rounded-2xl shadow-xs">
              <ShieldCheck className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-base font-extrabold text-slate-900">حسابات المجموعة ({activeGroupName})</h3>
              <p className="text-xs text-slate-500 mt-0.5">
                عرض اسم المستخدم وكلمة المرور لكل حساب — يمكنك نسخها أو إعادة تعيين كلمة المرور.
              </p>
            </div>
          </div>
          <span className="hidden md:inline-block px-3 py-1 bg-indigo-50 text-indigo-700 text-xs font-bold rounded-full border border-indigo-100">
            {groupAccounts.length} حساب
          </span>
        </div>

        <div className="max-h-96 overflow-y-auto
                        [&::-webkit-scrollbar]:w-2
                        [&::-webkit-scrollbar-thumb]:bg-slate-300
                        [&::-webkit-scrollbar-thumb]:rounded-full
                        [&::-webkit-scrollbar-track]:bg-slate-50">
          <table className="w-full text-right text-xs">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-600 font-extrabold sticky top-0 z-10">
              <tr>
                <th className="py-3 px-4">الاسم الكامل / الدور</th>
                <th className="py-3 px-4">اسم المستخدم</th>
                <th className="py-3 px-4">كلمة المرور</th>
                <th className="py-3 px-4 text-center">إجراءات</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 font-medium text-slate-700">
              {groupAccounts.length === 0 && (
                <tr>
                  <td colSpan={4} className="py-6 text-center text-slate-400 text-xs">
                    لا توجد حسابات في هذه المجموعة بعد.
                  </td>
                </tr>
              )}
              {groupAccounts.map(account => {
                const isVisible = !!showPasswordMap[account.id];
                const roleBadge =
                  account.role === 'admin'
                    ? 'bg-rose-100 text-rose-700 border-rose-200'
                    : account.role === 'assistant'
                    ? 'bg-purple-100 text-purple-700 border-purple-200'
                    : account.role === 'parent'
                    ? 'bg-amber-100 text-amber-800 border-amber-200'
                    : 'bg-blue-100 text-blue-700 border-blue-200';
                const roleLabel =
                  account.role === 'admin' ? 'مدير' :
                  account.role === 'assistant' ? 'مساعد' :
                  account.role === 'parent' ? 'ولي أمر' : 'شماس';

                return (
                  <tr key={account.id} className="hover:bg-indigo-50/30 transition-colors">
                    <td className="py-3 px-4">
                      <div className="flex items-center gap-2.5">
                        {account.photoUrl ? (
                          <img src={account.photoUrl} alt="" className="w-8 h-8 rounded-full object-cover border border-slate-200 shrink-0" />
                        ) : (
                          <div className="w-8 h-8 rounded-full bg-indigo-50 text-indigo-700 font-black text-xs flex items-center justify-center shrink-0 border border-indigo-100">
                            {account.fullName?.[0] || '✝️'}
                          </div>
                        )}
                        <div className="min-w-0">
                          <p className="font-bold text-slate-900 text-sm truncate">{account.fullName || 'بدون اسم'}</p>
                          <span className={`inline-block mt-0.5 px-1.5 py-0.5 rounded-md border text-[10px] font-bold ${roleBadge}`}>
                            {roleLabel}
                          </span>
                        </div>
                      </div>
                    </td>
                    <td className="py-3 px-4">
                      <div className="flex items-center gap-1.5">
                        <code className="text-[11px] font-mono bg-slate-100 px-2 py-1 rounded-md text-slate-700">
                          @{account.username || '—'}
                        </code>
                        <button
                          onClick={() => handleCopyUsername(account)}
                          className="p-1 text-slate-400 hover:text-indigo-600 transition-colors"
                          title="نسخ اسم المستخدم"
                        >
                          {copiedId === account.id
                            ? <Check className="w-3.5 h-3.5 text-emerald-600" />
                            : <Copy className="w-3.5 h-3.5" />}
                        </button>
                      </div>
                    </td>
                    <td className="py-3 px-4">
                      {account.tempPassword ? (
                        <div className="flex items-center gap-1.5">
                          <code className={`text-[11px] font-mono px-2 py-1 rounded-md ${
                            isVisible
                              ? 'bg-emerald-50 text-emerald-800 border border-emerald-200'
                              : 'bg-slate-100 text-slate-500'
                          }`}>
                            {isVisible ? account.tempPassword : '••••••'}
                          </code>
                          <button
                            onClick={() =>
                              setShowPasswordMap(prev => ({ ...prev, [account.id]: !prev[account.id] }))
                            }
                            className="p-1 text-slate-400 hover:text-indigo-600 transition-colors"
                            title={isVisible ? 'إخفاء' : 'إظهار'}
                          >
                            {isVisible
                              ? <EyeOff className="w-3.5 h-3.5" />
                              : <Eye className="w-3.5 h-3.5" />}
                          </button>
                        </div>
                      ) : (
                        <span className="text-slate-400 text-[11px]">—</span>
                      )}
                    </td>
                    <td className="py-3 px-4 text-center">
                      {!account.tempPassword && (
                        <button
                          onClick={() => handleResetPassword(account)}
                          disabled={resettingId === account.id}
                          className="inline-flex items-center gap-1 px-2.5 py-1 bg-amber-500 hover:bg-amber-600 disabled:opacity-60 text-white rounded-lg text-[11px] font-bold transition-colors"
                          title="توليد كلمة مرور جديدة وحفظها في Firestore"
                        >
                          <RotateCcw className={`w-3 h-3 ${resettingId === account.id ? 'animate-spin' : ''}`} />
                          {resettingId === account.id ? 'جارٍ...' : 'إعادة تعيين'}
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Birthday Monitoring Hub (قسم متابعة وتذكير أعياد الميلاد) */}
      <div className="bg-gradient-to-br from-amber-50 via-orange-50/50 to-pink-50/40 p-5 md:p-6 rounded-3xl border border-amber-200 shadow-sm space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-amber-500 text-white rounded-2xl shadow-sm">
              <Cake className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-extrabold text-slate-800 text-base flex items-center gap-2">
                تذكير ومتابعة أعياد ميلاد الشمامسة
                {todaysBirthdays.length > 0 && (
                  <span className="px-2.5 py-0.5 bg-rose-500 text-white rounded-full text-xs animate-pulse">
                    {todaysBirthdays.length} اليوم!
                  </span>
                )}
              </h3>
              <p className="text-xs text-slate-600 mt-0.5">
                إرسال رسالة التهنئة الرسمية وإشعار الشماس تلقائياً
              </p>
            </div>
          </div>
        </div>

        {/* Today's Birthdays List */}
        {todaysBirthdays.length > 0 ? (
          <div className="space-y-2.5">
            <h4 className="text-xs font-bold text-amber-900 flex items-center gap-1.5">
              <Sparkles className="w-4 h-4 text-amber-600" />
              أعياد ميلاد اليوم المباركة:
            </h4>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {todaysBirthdays.map(d => (
                <div key={d.id} className="bg-white p-3.5 rounded-2xl border border-amber-200 shadow-xs flex items-center justify-between">
                  <div className="flex items-center gap-3">
                    {d.photoUrl ? (
                      <img src={d.photoUrl} alt="" className="w-10 h-10 rounded-full object-cover border border-amber-300" />
                    ) : (
                      <div className="w-10 h-10 rounded-full bg-amber-100 text-amber-700 flex items-center justify-center font-bold text-sm">
                        🎂
                      </div>
                    )}
                    <div>
                      <p className="font-bold text-slate-800 text-sm">{d.fullName}</p>
                      <p className="text-xs text-amber-700 font-medium">تاريخ الميلاد: {d.birthDate}</p>
                    </div>
                  </div>

                  <button
                    onClick={() => handleSendBirthdayGreeting(d)}
                    disabled={congratsSent[d.id] || congratsLoading === d.id}
                    className={`px-3.5 py-2 rounded-xl text-xs font-bold flex items-center gap-1.5 transition-all shadow-xs ${
                      congratsSent[d.id]
                        ? 'bg-emerald-100 text-emerald-800 border border-emerald-200'
                        : 'bg-amber-500 hover:bg-amber-600 text-white'
                    }`}
                  >
                    {congratsLoading === d.id ? (
                      <span className="animate-spin text-xs">⏳</span>
                    ) : congratsSent[d.id] ? (
                      <>
                        <CheckCircle2 className="w-3.5 h-3.5" /> تم إرسال التهنئة
                      </>
                    ) : (
                      <>
                        <Send className="w-3.5 h-3.5" /> إرسال تهنئة + 10 نقاط
                      </>
                    )}
                  </button>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <div className="bg-white/80 p-3.5 rounded-2xl border border-amber-100 text-xs text-slate-600 flex items-center justify-between">
            <span className="flex items-center gap-2">
              <Cake className="w-4 h-4 text-amber-500" /> لا يوجد أعياد ميلاد شمامسة اليوم.
            </span>
            {upcomingBirthdays.length > 0 && (
              <span className="font-bold text-amber-800">
                يوجد {upcomingBirthdays.length} شماس يحتفلون خلال الـ 7 أيام القادمة.
              </span>
            )}
          </div>
        )}

        {/* Upcoming Birthdays this week */}
        {upcomingBirthdays.length > 0 && (
          <div className="pt-1">
            <p className="text-[11px] font-bold text-slate-500 mb-2">أعياد الميلاد القادمة خلال هذا الأسبوع:</p>
            <div className="flex flex-wrap gap-2">
              {upcomingBirthdays.map(d => (
                <div key={d.id} className="bg-white/90 px-3 py-1.5 rounded-xl border border-amber-100 text-xs text-slate-700 flex items-center gap-2 font-medium">
                  <span>🎂 {d.fullName}</span>
                  <span className="text-[10px] text-amber-700 bg-amber-50 px-2 py-0.5 rounded-md">({d.birthDate})</span>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* ========================================================================= */}
      {/* 🌟 Points Leaderboard Section (كشف وترتيب الشمامسة حسب النقاط تنازلياً) 🌟 */}
      {/* ========================================================================= */}
      <div className="bg-white rounded-3xl border border-slate-200 shadow-sm p-5 md:p-7 space-y-6">
        {/* Leaderboard Header */}
        <div className="flex flex-col lg:flex-row lg:items-center justify-between gap-4 border-b border-slate-100 pb-5">
          <div className="flex items-center gap-3.5">
            <div className="w-12 h-12 rounded-2xl bg-gradient-to-br from-amber-500 to-amber-600 text-white flex items-center justify-center shadow-md shrink-0">
              <Trophy className="w-6 h-6" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h3 className="text-xl font-black text-slate-900">
                  كشف وترتيب الشمامسة حسب النقاط
                </h3>
                <span className="px-2.5 py-0.5 bg-amber-100 text-amber-900 border border-amber-200 text-xs font-black rounded-full">
                  ترتيب تنازلي مباشر
                </span>
              </div>
              <p className="text-xs text-slate-500 mt-0.5">
                متابعة دقيقة لرصيد كل شماس وترتيبه في الخورس مع إمكانية التصفية والتصدير
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            {/* Mode Toggle: Current Month vs All Time */}
            <div className="bg-slate-100 p-1 rounded-2xl flex items-center gap-1 border border-slate-200 text-xs font-bold">
              <button
                onClick={() => setRankingMode('month')}
                className={`px-3.5 py-2 rounded-xl transition-all flex items-center gap-1.5 ${
                  rankingMode === 'month'
                    ? 'bg-white text-indigo-900 shadow-xs border border-slate-200/80 font-black'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                <Star className="w-3.5 h-3.5 text-amber-500" />
                نقاط شهر {currentMonthNameAr}
              </button>
              <button
                onClick={() => setRankingMode('total')}
                className={`px-3.5 py-2 rounded-xl transition-all flex items-center gap-1.5 ${
                  rankingMode === 'total'
                    ? 'bg-white text-indigo-900 shadow-xs border border-slate-200/80 font-black'
                    : 'text-slate-600 hover:text-slate-900'
                }`}
              >
                <Trophy className="w-3.5 h-3.5 text-amber-500" />
                الترتيب التراكمي العام
              </button>
            </div>

            {/* Export Button */}
            <button
              onClick={handleExportCSV}
              className="px-3.5 py-2 bg-slate-900 hover:bg-slate-800 text-white rounded-xl text-xs font-bold flex items-center gap-1.5 transition-colors shadow-xs"
              title="تصدير كشف النقاط كملف Excel / CSV"
            >
              <Download className="w-3.5 h-3.5" />
              تصدير CSV
            </button>
          </div>
        </div>

        {/* Quick Statistics Banner */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
          <div className="bg-gradient-to-br from-amber-50 to-amber-100/40 p-4 rounded-2xl border border-amber-200/70">
            <span className="text-[11px] text-amber-800 block font-bold flex items-center gap-1">
              <Crown className="w-3.5 h-3.5 text-amber-600" />
              أعلى رصيد (المتصدر)
            </span>
            <span className="text-xl font-black text-amber-900 mt-1 block">
              {pointsStats.maxScore} <span className="text-xs font-normal">نقطة</span>
            </span>
          </div>

          <div className="bg-gradient-to-br from-blue-50 to-indigo-50/40 p-4 rounded-2xl border border-blue-200/70">
            <span className="text-[11px] text-blue-800 block font-bold flex items-center gap-1">
              <TrendingUp className="w-3.5 h-3.5 text-blue-600" />
              متوسط نقاط الشماس
            </span>
            <span className="text-xl font-black text-blue-900 mt-1 block">
              {pointsStats.avgScore} <span className="text-xs font-normal">نقطة</span>
            </span>
          </div>

          <div className="bg-gradient-to-br from-emerald-50 to-teal-50/40 p-4 rounded-2xl border border-emerald-200/70">
            <span className="text-[11px] text-emerald-800 block font-bold flex items-center gap-1">
              <Sparkles className="w-3.5 h-3.5 text-emerald-600" />
              المتفاعلون هذا الشهر
            </span>
            <span className="text-xl font-black text-emerald-900 mt-1 block">
              {pointsStats.activeDeaconsWithPoints} <span className="text-xs font-normal">من {deacons.length}</span>
            </span>
          </div>

          <div className="bg-gradient-to-br from-purple-50 to-fuchsia-50/40 p-4 rounded-2xl border border-purple-200/70">
            <span className="text-[11px] text-purple-800 block font-bold flex items-center gap-1">
              <Trophy className="w-3.5 h-3.5 text-purple-600" />
              إجمالي نقاط الخورس
            </span>
            <span className="text-xl font-black text-purple-900 mt-1 block">
              {rankingMode === 'month' ? pointsStats.monthPointsSum : pointsStats.totalPointsSum} <span className="text-xs font-normal">نقطة</span>
            </span>
          </div>
        </div>

        {/* Top 3 Podium (منصة المتصدرين الأوائل مع دعم المكرر) */}
        {hasTopPodium && !searchTerm && !selectedTeamFilter && (
          <div className="bg-gradient-to-b from-slate-50 to-slate-100/80 p-5 rounded-3xl border border-slate-200/80 space-y-3">
            <div className="flex items-center justify-between">
              <h4 className="text-xs font-black text-slate-700 flex items-center gap-1.5">
                <Crown className="w-4 h-4 text-amber-500" />
                منصة المتصدرين الأوائل ({rankingMode === 'month' ? `شهر ${currentMonthNameAr}` : 'الترتيب العام'}):
              </h4>
              <span className="text-[11px] text-slate-500 font-bold">
                (يتم تصنيف المتساوين في النقاط بنفس المركز مكرر)
              </span>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-3.5 pt-1">
              {/* 1st Place Group (ذهب) */}
              {topRank1.length > 0 && (
                <div className="md:order-2 bg-gradient-to-b from-amber-100 via-amber-50 to-white p-4 rounded-2xl border-2 border-amber-300 shadow-sm flex flex-col items-center text-center relative overflow-hidden">
                  <div className="bg-amber-500 text-white text-[10px] font-black px-3 py-0.5 rounded-full flex items-center gap-1 shadow-xs mb-2">
                    <Crown className="w-3 h-3" />
                    المركز الأول {topRank1.length > 1 ? '(مكرر)' : ''} 🥇
                  </div>

                  <div className="w-full space-y-3">
                    {topRank1.map((item, idx) => (
                      <div key={item.deacon.id} className={idx > 0 ? 'pt-3 border-t border-amber-200/60' : ''}>
                        <div className="relative mx-auto w-16 h-16 mb-2">
                          {item.deacon.photoUrl ? (
                            <img src={item.deacon.photoUrl} alt="" className="w-16 h-16 rounded-full object-cover border-3 border-amber-400 shadow-md" />
                          ) : (
                            <div className="w-16 h-16 rounded-full bg-gradient-to-tr from-amber-400 to-yellow-300 text-white flex items-center justify-center font-black text-xl border-3 border-amber-400 shadow-md">
                              {item.deacon.fullName?.[0] || '✝️'}
                            </div>
                          )}
                          <span className="absolute -bottom-1 -right-1 bg-amber-500 text-white text-[10px] font-black w-6 h-6 rounded-full flex items-center justify-center border-2 border-white shadow-xs">
                            1
                          </span>
                        </div>
                        <p className="font-extrabold text-slate-900 text-sm">{item.deacon.fullName}</p>
                        <p className="text-[11px] text-amber-800 font-bold mt-0.5">{item.teamName} • {item.levelInfo.title}</p>
                      </div>
                    ))}
                  </div>
                  
                  <div className="mt-3 bg-amber-500 text-white font-black text-sm px-4 py-1.5 rounded-xl shadow-xs flex items-center gap-1">
                    <Star className="w-4 h-4 fill-white" />
                    {topRank1[0].activePoints} نقطة
                  </div>
                </div>
              )}

              {/* 2nd Place Group (فضة) */}
              {topRank2.length > 0 && (
                <div className="md:order-1 bg-gradient-to-b from-slate-100 via-slate-50 to-white p-4 rounded-2xl border-2 border-slate-300 shadow-sm flex flex-col items-center text-center relative overflow-hidden">
                  <div className="bg-slate-500 text-white text-[10px] font-black px-3 py-0.5 rounded-full flex items-center gap-1 shadow-xs mb-2">
                    <Medal className="w-3 h-3" />
                    المركز الثاني {topRank2.length > 1 ? '(مكرر)' : ''} 🥈
                  </div>

                  <div className="w-full space-y-3">
                    {topRank2.map((item, idx) => (
                      <div key={item.deacon.id} className={idx > 0 ? 'pt-3 border-t border-slate-200/60' : ''}>
                        <div className="relative mx-auto w-14 h-14 mb-2">
                          {item.deacon.photoUrl ? (
                            <img src={item.deacon.photoUrl} alt="" className="w-14 h-14 rounded-full object-cover border-3 border-slate-300 shadow-sm" />
                          ) : (
                            <div className="w-14 h-14 rounded-full bg-slate-300 text-slate-700 flex items-center justify-center font-black text-lg border-3 border-slate-300 shadow-sm">
                              {item.deacon.fullName?.[0] || '✝️'}
                            </div>
                          )}
                          <span className="absolute -bottom-1 -right-1 bg-slate-600 text-white text-[10px] font-black w-5 h-5 rounded-full flex items-center justify-center border-2 border-white shadow-xs">
                            2
                          </span>
                        </div>
                        <p className="font-extrabold text-slate-900 text-sm">{item.deacon.fullName}</p>
                        <p className="text-[11px] text-slate-600 font-bold mt-0.5">{item.teamName} • {item.levelInfo.title}</p>
                      </div>
                    ))}
                  </div>
                  
                  <div className="mt-3 bg-slate-700 text-white font-black text-sm px-4 py-1.5 rounded-xl shadow-xs flex items-center gap-1">
                    <Star className="w-3.5 h-3.5 fill-white" />
                    {topRank2[0].activePoints} نقطة
                  </div>
                </div>
              )}

              {/* 3rd Place Group (برونز) */}
              {topRank3.length > 0 && (
                <div className="md:order-3 bg-gradient-to-b from-orange-100 via-orange-50 to-white p-4 rounded-2xl border-2 border-orange-300 shadow-sm flex flex-col items-center text-center relative overflow-hidden">
                  <div className="bg-orange-600 text-white text-[10px] font-black px-3 py-0.5 rounded-full flex items-center gap-1 shadow-xs mb-2">
                    <Award className="w-3 h-3" />
                    المركز الثالث {topRank3.length > 1 ? '(مكرر)' : ''} 🥉
                  </div>

                  <div className="w-full space-y-3">
                    {topRank3.map((item, idx) => (
                      <div key={item.deacon.id} className={idx > 0 ? 'pt-3 border-t border-orange-200/60' : ''}>
                        <div className="relative mx-auto w-14 h-14 mb-2">
                          {item.deacon.photoUrl ? (
                            <img src={item.deacon.photoUrl} alt="" className="w-14 h-14 rounded-full object-cover border-3 border-orange-300 shadow-sm" />
                          ) : (
                            <div className="w-14 h-14 rounded-full bg-orange-200 text-orange-800 flex items-center justify-center font-black text-lg border-3 border-orange-300 shadow-sm">
                              {item.deacon.fullName?.[0] || '✝️'}
                            </div>
                          )}
                          <span className="absolute -bottom-1 -right-1 bg-orange-700 text-white text-[10px] font-black w-5 h-5 rounded-full flex items-center justify-center border-2 border-white shadow-xs">
                            3
                          </span>
                        </div>
                        <p className="font-extrabold text-slate-900 text-sm">{item.deacon.fullName}</p>
                        <p className="text-[11px] text-orange-800 font-bold mt-0.5">{item.teamName} • {item.levelInfo.title}</p>
                      </div>
                    ))}
                  </div>
                  
                  <div className="mt-3 bg-orange-600 text-white font-black text-sm px-4 py-1.5 rounded-xl shadow-xs flex items-center gap-1">
                    <Star className="w-3.5 h-3.5 fill-white" />
                    {topRank3[0].activePoints} نقطة
                  </div>
                </div>
              )}
            </div>
          </div>
        )}

        {/* Filter and Search Bar */}
        <div className="flex flex-col md:flex-row items-center justify-between gap-3">
          <div className="relative w-full md:w-80">
            <Search className="w-4 h-4 text-slate-400 absolute right-3.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder="ابحث بالاسم أو اسم المستخدم..."
              className="w-full pl-3 pr-10 py-2 bg-slate-50 border border-slate-200 rounded-xl text-xs font-medium focus:bg-white focus:border-indigo-500 focus:outline-none transition-all"
            />
            {searchTerm && (
              <button
                onClick={() => setSearchTerm('')}
                className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-600 text-xs font-bold"
              >
                ✕
              </button>
            )}
          </div>

          <div className="flex items-center gap-2.5 w-full md:w-auto">
            {uniqueTeams.length > 0 && (
              <select
                value={selectedTeamFilter}
                onChange={(e) => setSelectedTeamFilter(e.target.value)}
                className="px-3 py-2 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-700 focus:bg-white focus:outline-none"
              >
                <option value="">جميع الفرق والمراحل</option>
                {uniqueTeams.map((tm, i) => (
                  <option key={i} value={tm}>{tm}</option>
                ))}
              </select>
            )}

            <span className="text-xs text-slate-500 font-bold whitespace-nowrap">
              ({filteredRankedList.length} شماس مسجل)
            </span>
          </div>
        </div>

        {/* Descending Roster Table */}
        <div className="overflow-x-auto rounded-2xl border border-slate-200/80">
          <table className="w-full text-right text-xs">
            <thead className="bg-slate-50 border-b border-slate-200/80 text-slate-600 font-extrabold">
              <tr>
                <th className="py-3 px-3.5 text-center w-20">الترتيب</th>
                <th className="py-3 px-4">الشماس</th>
                <th className="py-3 px-4">الفريق / المرحلة</th>
                <th className="py-3 px-4">الرتبة والمستوى</th>
                <th className="py-3 px-4 text-center">
                  نقاط شهر {currentMonthNameAr}
                </th>
                <th className="py-3 px-4 text-center">
                  إجمالي النقاط الكلي
                </th>
                <th className="py-3 px-4 text-center">إجراءات سريعة</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100 font-medium text-slate-700">
              {filteredRankedList.slice(0, tableRowsLimit).map((item) => {
                const isTop1 = item.rank === 1 && item.activePoints > 0;
                const isTop2 = item.rank === 2 && item.activePoints > 0;
                const isTop3 = item.rank === 3 && item.activePoints > 0;

                return (
                  <tr 
                    key={item.deacon.id}
                    className={`hover:bg-blue-50/40 transition-colors ${
                      isTop1 ? 'bg-amber-50/30 font-bold' : isTop2 ? 'bg-slate-50/40' : isTop3 ? 'bg-orange-50/20' : ''
                    }`}
                  >
                    {/* Rank Badge with "مكرر" indicator */}
                    <td className="py-3 px-3.5 text-center">
                      <div className="flex flex-col items-center justify-center gap-1">
                        {isTop1 ? (
                          <span className="inline-flex items-center justify-center px-2 py-0.5 rounded-full bg-amber-500 text-white font-black text-xs shadow-xs">
                            🥇 1
                          </span>
                        ) : isTop2 ? (
                          <span className="inline-flex items-center justify-center px-2 py-0.5 rounded-full bg-slate-500 text-white font-black text-xs shadow-xs">
                            🥈 2
                          </span>
                        ) : isTop3 ? (
                          <span className="inline-flex items-center justify-center px-2 py-0.5 rounded-full bg-orange-600 text-white font-black text-xs shadow-xs">
                            🥉 3
                          </span>
                        ) : (
                          <span className="inline-flex items-center justify-center px-2.5 py-0.5 rounded-lg bg-slate-100 text-slate-700 font-bold text-xs">
                            #{item.rank}
                          </span>
                        )}

                        {item.isDuplicate && (
                          <span className="px-1.5 py-0.2 bg-amber-100/80 text-amber-900 border border-amber-300 text-[10px] font-black rounded-md leading-tight">
                            مكرر
                          </span>
                        )}
                      </div>
                    </td>

                    {/* Deacon Info */}
                    <td className="py-3 px-4">
                      <div className="flex items-center gap-3">
                        {item.deacon.photoUrl ? (
                          <img src={item.deacon.photoUrl} alt="" className="w-9 h-9 rounded-full object-cover border border-slate-200 shrink-0" />
                        ) : (
                          <div className="w-9 h-9 rounded-full bg-indigo-50 text-indigo-700 font-black text-xs flex items-center justify-center shrink-0 border border-indigo-100">
                            {item.deacon.fullName?.[0] || '✝️'}
                          </div>
                        )}
                        <div>
                          <p className="font-bold text-slate-900 text-sm flex items-center gap-1.5">
                            {item.deacon.fullName}
                            {isTop1 && <Crown className="w-3.5 h-3.5 text-amber-500 inline" />}
                          </p>
                          <p className="text-[11px] text-slate-500 font-mono">@{item.deacon.username}</p>
                        </div>
                      </div>
                    </td>

                    {/* Team */}
                    <td className="py-3 px-4">
                      <span className="px-2.5 py-1 bg-slate-100 text-slate-700 rounded-lg text-xs font-semibold">
                        {item.teamName}
                      </span>
                    </td>

                    {/* Level */}
                    <td className="py-3 px-4">
                      <span className="px-2.5 py-1 bg-indigo-50 text-indigo-700 border border-indigo-100 rounded-lg text-[11px] font-bold inline-flex items-center gap-1">
                        <Award className="w-3 h-3 text-indigo-500" />
                        {item.levelInfo.title}
                      </span>
                    </td>

                    {/* Current Month Points */}
                    <td className="py-3 px-4 text-center">
                      <span className={`px-2.5 py-1 rounded-xl text-xs font-black inline-block ${
                        item.monthPoints > 0 
                          ? 'bg-emerald-100 text-emerald-800 border border-emerald-200' 
                          : 'text-slate-400 font-normal'
                      }`}>
                        {item.monthPoints > 0 ? `+${item.monthPoints}` : '0'}
                      </span>
                    </td>

                    {/* Total All-Time Points */}
                    <td className="py-3 px-4 text-center">
                      <span className="px-3 py-1 bg-blue-50 text-blue-900 border border-blue-200 rounded-xl text-sm font-black inline-block">
                        {item.totalPoints}
                      </span>
                    </td>

                    {/* Quick Actions */}
                    <td className="py-3 px-4 text-center">
                      <div className="flex items-center justify-center gap-1.5">
                        <button
                          onClick={() => navigate('/admin/reports')}
                          className="p-1.5 text-indigo-600 hover:bg-indigo-50 rounded-lg transition-colors"
                          title="عرض التقرير المفصل"
                        >
                          <Eye className="w-4 h-4" />
                        </button>
                        <button
                          onClick={() => navigate('/admin/points')}
                          className="p-1.5 text-amber-600 hover:bg-amber-50 rounded-lg transition-colors"
                          title="إضافة أو تعديل نقاط"
                        >
                          <Star className="w-4 h-4" />
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}

              {filteredRankedList.length === 0 && (
                <tr>
                  <td colSpan={7} className="py-8 text-center text-slate-500 text-xs">
                    لا توجد بيانات مطابقة لمعايير البحث.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        {/* Expand / Show More Rows Button */}
        {filteredRankedList.length > tableRowsLimit && (
          <div className="text-center pt-2">
            <button
              onClick={() => setTableRowsLimit(prev => prev + 50)}
              className="px-5 py-2.5 bg-slate-100 hover:bg-slate-200 text-slate-800 font-bold text-xs rounded-xl transition-all shadow-xs"
            >
              عرض باقي الشمامسة (متبقي {filteredRankedList.length - tableRowsLimit} شماس)
            </button>
          </div>
        )}
      </div>

      {/* Main Sections Navigation Grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {sections.map((sec, idx) => (
          <button
            key={idx}
            onClick={() => navigate(sec.path)}
            className="flex items-center p-5 bg-white rounded-3xl shadow-sm border border-slate-100 hover:border-blue-300 hover:shadow-md transition-all text-right group"
          >
            <div className={`w-13 h-13 rounded-2xl ${sec.color} text-white flex items-center justify-center shrink-0 ml-4 group-hover:scale-105 transition-transform shadow-sm`}>
              <sec.icon className="w-6 h-6" />
            </div>
            <div className="flex-1">
              <div className="flex items-center gap-2">
                <h3 className="font-bold text-slate-800 text-base">{sec.title}</h3>
                {sec.badge && (
                  <span className="px-2 py-0.5 bg-slate-100 text-slate-700 text-[10px] font-extrabold rounded-md">
                    {sec.badge}
                  </span>
                )}
              </div>
              <p className="text-xs text-slate-500 mt-1 leading-relaxed">{sec.desc}</p>
            </div>
            <ChevronLeft className="w-5 h-5 text-slate-400 group-hover:text-blue-600 transition-colors shrink-0 mr-2" />
          </button>
        ))}
      </div>
    </div>
  );
};
