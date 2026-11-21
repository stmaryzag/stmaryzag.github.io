// ============================================================================
// AdminDashboard — Premium Gamified Admin Dashboard (100/10 UI/UX)
//
// Features:
//   • Hero header with animated count-up stat cards
//   • Quick actions panel (6 gradient action buttons)
//   • 5 tabs: Overview • Group Accounts • Recent Activity • Alerts • Leaderboard
//   • Live onSnapshot subscriptions (users, points_log, attendance, subs, requests,
//     competitions, quizzes) — all filtered by activeGroupId
//   • Gamification: computeLevel, computeTotalXP, getRankInfo, fireConfetti,
//     animateNumber from lib/gamification
//   • CRITICAL: credentials (username + password) display preserved & prominent
//
// All text is RTL Arabic. Named export: AdminDashboard.
// ============================================================================

import React, { useState, useEffect, useMemo, useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  collection, query, where, onSnapshot, doc, updateDoc, addDoc,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import {
  computeLevel, computeTotalXP, fireConfetti, animateNumber, getRankInfo, LEVEL_PROGRESSION,
} from '../../lib/gamification';
import { resolveEffectiveGroupId } from '../../lib/groups';
import type {
  UserData, ChorusGroup, SubscriptionRecord, PointLog, AttendanceRecord,
  RegistrationRequest, GroupCompetition, Quiz,
} from '../../types';
import {
  Users, MapPin, Trophy, Activity, ChevronLeft, Clock, Star, Medal,
  Phone, Bell, CreditCard, Cake, Sparkles, Send, CheckCircle2,
  AlertCircle, Award, UserCheck, Search, Download, Crown, TrendingUp,
  ArrowUpDown, Eye, ExternalLink, ShieldCheck, Layers, FileQuestion,
  BookOpen, Plus, Zap, AlertTriangle, Copy, Check, RotateCcw, EyeOff,
} from 'lucide-react';
import clsx from 'clsx';

// =========================================================================
// Constants & Helpers
// =========================================================================

const MONTH_NAMES_AR = [
  'يناير', 'فبراير', 'مارس', 'إبريل', 'مايو', 'يونيو',
  'يوليو', 'أغسطس', 'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر',
];

/** Generate a readable random password (no ambiguous chars like 0/O or 1/l). */
const generatePassword = (length = 10): string => {
  const chars = 'ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789';
  let p = '';
  for (let i = 0; i < length; i++) p += chars[Math.floor(Math.random() * chars.length)];
  return p;
};

/** Relative time formatter — "منذ 5 دقائق". */
const relativeTime = (ts: number): string => {
  if (!ts) return '';
  const diffMs = Date.now() - ts;
  if (diffMs < 0) return 'الآن';
  const diffMin = Math.floor(diffMs / 60000);
  if (diffMin < 1) return 'الآن';
  if (diffMin < 60) return `منذ ${diffMin} دقيقة`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `منذ ${diffHr} ساعة`;
  const diffDay = Math.floor(diffHr / 24);
  if (diffDay < 7) return `منذ ${diffDay} يوم`;
  return new Date(ts).toLocaleDateString('ar-EG', { day: '2-digit', month: '2-digit' });
};

type IconType = typeof Users;

// =========================================================================
// AnimatedCount — count-up display using gamification.animateNumber
// =========================================================================
const AnimatedCount: React.FC<{ value: number; durationMs?: number; className?: string }> = React.memo(
  ({ value, durationMs = 900, className }) => {
    const [display, setDisplay] = useState(0);
    const prevRef = useRef(0);

    useEffect(() => {
      let cancelled = false;
      animateNumber(prevRef.current, value, durationMs, (v) => {
        if (!cancelled) setDisplay(v);
      });
      prevRef.current = value;
      return () => { cancelled = true; };
    }, [value, durationMs]);

    return <span className={className}>{display.toLocaleString('ar-EG')}</span>;
  },
);

// =========================================================================
// StatCard — gradient icon + animated count
// =========================================================================
const StatCard: React.FC<{
  icon: IconType;
  label: string;
  value: number;
  gradient: string;
  delay?: number;
}> = ({ icon: Icon, label, value, gradient, delay = 0 }) => (
  <div
    className="glass-soft p-4 rounded-2xl border border-white/5 hover:border-white/20 transition-all hover:scale-[1.03] animate-fade-in-up"
    style={{ animationDelay: `${delay}s` }}
  >
    <div className="flex items-center gap-3">
      <div className={clsx('w-11 h-11 rounded-xl bg-gradient-to-br flex items-center justify-center shadow-lg shrink-0', gradient)}>
        <Icon className="w-5 h-5 text-white" />
      </div>
      <div className="min-w-0 flex-1">
        <p className="text-[11px] text-slate-400 font-bold truncate">{label}</p>
        <AnimatedCount value={value} className="text-2xl font-black text-slate-50 tabular-nums" />
      </div>
    </div>
  </div>
);

// =========================================================================
// QuickAction — gradient action button
// =========================================================================
const QuickAction: React.FC<{
  icon: IconType;
  label: string;
  gradient: string;
  onClick: () => void;
}> = ({ icon: Icon, label, gradient, onClick }) => (
  <button
    onClick={onClick}
    className={clsx(
      'group relative flex flex-col items-center gap-2 p-4 rounded-2xl bg-gradient-to-br text-white',
      'transition-all hover:scale-[1.04] hover:shadow-xl active:scale-95 overflow-hidden',
      gradient,
    )}
  >
    <span className="absolute inset-0 bg-white/0 group-hover:bg-white/10 transition-colors" />
    <Icon className="w-6 h-6 relative z-10 drop-shadow" />
    <span className="text-xs font-bold relative z-10 text-center leading-tight">{label}</span>
  </button>
);

// =========================================================================
// Types for tab props
// =========================================================================
type TabId = 'overview' | 'accounts' | 'activity' | 'alerts' | 'leaderboard';

interface QuickLink {
  title: string;
  desc: string;
  icon: IconType;
  color: string;
  path: string;
  badge?: string;
}

interface AlertItem {
  id: string;
  severity: 'danger' | 'warning' | 'info';
  title: string;
  detail: string;
  count: number;
  actionLabel: string;
  actionPath: string;
  icon: IconType;
}

interface ActivityItem {
  id: string;
  type: 'attendance' | 'points' | 'subscription' | 'request';
  title: string;
  subtitle: string;
  actor?: string;
  timestamp: number;
  icon: IconType;
  color: string;
  glow: string;
}

interface LeaderboardEntry {
  deacon: UserData;
  totalXP: number;
  monthPoints: number;
  levelInfo: ReturnType<typeof computeLevel>;
  rankInfo: ReturnType<typeof getRankInfo>;
}

// =========================================================================
// Main AdminDashboard Component
// =========================================================================
export const AdminDashboard = () => {
  const { userData } = useAuth();
  const navigate = useNavigate();
  const { activeGroupId, activeGroup } = useGroup();

  const effectiveGroupId = resolveEffectiveGroupId(userData) || activeGroupId;
  const activeGroupName = activeGroup?.name || 'الخورس الحالي';
  const activeGroupColor = activeGroup?.color || '#8B5CF6';
  const activeGroupIcon = activeGroup?.icon || '🕊️';

  // ----- Tab state -----
  const [activeTab, setActiveTab] = useState<TabId>('overview');

  // ----- Live data state -----
  const [allUsers, setAllUsers] = useState<UserData[]>([]);
  const [deaconUsers, setDeaconUsers] = useState<UserData[]>([]);
  const [pointsLogs, setPointsLogs] = useState<PointLog[]>([]);
  const [attendanceRecords, setAttendanceRecords] = useState<AttendanceRecord[]>([]);
  const [subscriptions, setSubscriptions] = useState<SubscriptionRecord[]>([]);
  const [pendingRequests, setPendingRequests] = useState<RegistrationRequest[]>([]);
  const [competitions, setCompetitions] = useState<GroupCompetition[]>([]);
  const [quizzes, setQuizzes] = useState<Quiz[]>([]);

  // ----- UI state -----
  const [dashboardError, setDashboardError] = useState<string | null>(null);
  const [lastUpdated, setLastUpdated] = useState<Date>(new Date());
  const [refreshing, setRefreshing] = useState(false);

  // Accounts tab state
  const [accountsSearch, setAccountsSearch] = useState('');
  const [roleFilter, setRoleFilter] = useState<'all' | UserData['role']>('all');
  const [showPasswordMap, setShowPasswordMap] = useState<Record<string, boolean>>({});
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [resettingId, setResettingId] = useState<string | null>(null);

  // Birthday state
  const [congratsSent, setCongratsSent] = useState<Record<string, boolean>>({});
  const [congratsLoading, setCongratsLoading] = useState<string | null>(null);

  // Time helpers
  const now = useMemo(() => new Date(), []);
  const currentMonthNum = now.getMonth() + 1;
  const currentMonthNameAr = MONTH_NAMES_AR[now.getMonth()];
  const currentMonthKey = `${now.getFullYear()}-${String(currentMonthNum).padStart(2, '0')}`;

  // ---------------------------------------------------------------------
  // LIVE SUBSCRIPTIONS — every query filters by groupId (strict)
  // ---------------------------------------------------------------------
  useEffect(() => {
    setDashboardError(null);
    if (!effectiveGroupId) return;

    // 1. Users — filter by groupId, filter role in memory (avoids composite index)
    const unsubUsers = onSnapshot(
      query(collection(db, 'users'), where('groupId', '==', effectiveGroupId)),
      (snap) => {
        const map = new Map<string, UserData>();
        snap.docs.forEach((d) => {
          const u = { id: d.id, ...(d.data() as Record<string, unknown>) } as UserData;
          map.set(u.id, u); // de-dup by id
        });
        const list = Array.from(map.values());
        setAllUsers(list);
        setDeaconUsers(list.filter((u) => u.role === 'deacon'));
        setLastUpdated(new Date());
      },
      (err) => {
        console.error('users snapshot failed', err);
        setDashboardError('تعذّر تحميل بيانات المستخدمين.');
      },
    );

    // 2. points_log
    const unsubPoints = onSnapshot(
      query(collection(db, 'points_log'), where('groupId', '==', effectiveGroupId)),
      (snap) => {
        const list: PointLog[] = snap.docs.map((d) => ({ id: d.id, ...(d.data() as any) } as PointLog));
        setPointsLogs(list);
      },
      (err) => {
        console.error('points_log snapshot failed', err);
        setDashboardError('تعذّر تحميل سجل النقاط.');
      },
    );

    // 3. attendance_records
    const unsubAttendance = onSnapshot(
      query(collection(db, 'attendance_records'), where('groupId', '==', effectiveGroupId)),
      (snap) => {
        const list: AttendanceRecord[] = snap.docs.map((d) => ({ id: d.id, ...(d.data() as any) } as AttendanceRecord));
        setAttendanceRecords(list);
      },
      (err) => {
        console.error('attendance snapshot failed', err);
        setDashboardError('تعذّر تحميل سجل الحضور.');
      },
    );

    // 4. subscriptions for current month — filter by groupId in memory
    const unsubSubs = onSnapshot(
      query(collection(db, 'subscriptions'), where('monthKey', '==', currentMonthKey)),
      (snap) => {
        const list: SubscriptionRecord[] = [];
        snap.docs.forEach((d) => {
          const data = d.data() as any;
          if (data.groupId !== effectiveGroupId) return; // strict group filter
          list.push({ id: d.id, ...data } as SubscriptionRecord);
        });
        setSubscriptions(list);
      },
      (err) => {
        console.error('subscriptions snapshot failed', err);
        setDashboardError('تعذّر تحميل الاشتراكات الشهرية.');
      },
    );

    // 5. registration_requests (pending only)
    const unsubRequests = onSnapshot(
      query(
        collection(db, 'registration_requests'),
        where('groupId', '==', effectiveGroupId),
        where('status', '==', 'pending'),
      ),
      (snap) => {
        const map = new Map<string, RegistrationRequest>();
        snap.docs.forEach((d) => {
          map.set(d.id, { id: d.id, ...(d.data() as any) } as RegistrationRequest); // de-dup
        });
        setPendingRequests(Array.from(map.values()));
      },
      (err) => {
        console.error('requests snapshot failed', err);
        setDashboardError('تعذّر تحميل طلبات التسجيل.');
      },
    );

    // 6. group_competitions — subscribe to all, filter participatingGroupIds in memory
    const unsubCompetitions = onSnapshot(
      collection(db, 'group_competitions'),
      (snap) => {
        const list: GroupCompetition[] = [];
        snap.docs.forEach((d) => {
          const data = d.data() as any;
          const comp = { id: d.id, ...data } as GroupCompetition;
          const participating =
            !comp.participatingGroupIds ||
            comp.participatingGroupIds.length === 0 ||
            comp.participatingGroupIds.includes(effectiveGroupId);
          if (participating) list.push(comp);
        });
        setCompetitions(list);
      },
      (err) => {
        console.error('competitions snapshot failed', err);
        // non-critical — don't show error banner
      },
    );

    // 7. quizzes — filter in memory (groupId === 'all' OR === effectiveGroupId)
    const unsubQuizzes = onSnapshot(
      collection(db, 'quizzes'),
      (snap) => {
        const list: Quiz[] = [];
        snap.docs.forEach((d) => {
          const data = d.data() as any;
          if (data.groupId === 'all' || data.groupId === effectiveGroupId) {
            list.push({ id: d.id, ...data } as Quiz);
          }
        });
        setQuizzes(list);
      },
      (err) => {
        console.error('quizzes snapshot failed', err);
      },
    );

    return () => {
      unsubUsers();
      unsubPoints();
      unsubAttendance();
      unsubSubs();
      unsubRequests();
      unsubCompetitions();
      unsubQuizzes();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [effectiveGroupId, currentMonthKey]);

  // ---------------------------------------------------------------------
  // DERIVED STATE (useMemo)
  // ---------------------------------------------------------------------

  // Points grouped by deacon (for computeTotalXP)
  const pointsByDeacon = useMemo(() => {
    const map: Record<string, PointLog[]> = {};
    pointsLogs.forEach((log) => {
      if (!log.deaconId) return;
      if (!map[log.deaconId]) map[log.deaconId] = [];
      map[log.deaconId].push(log);
    });
    return map;
  }, [pointsLogs]);

  // Total XP per deacon via gamification helper
  const totalXPMap = useMemo(() => {
    const map: Record<string, number> = {};
    (Object.entries(pointsByDeacon) as [string, PointLog[]][]).forEach(([id, logs]) => {
      map[id] = computeTotalXP(logs);
    });
    return map;
  }, [pointsByDeacon]);

  // Month points per deacon
  const monthPointsMap = useMemo(() => {
    const map: Record<string, number> = {};
    pointsLogs.forEach((log) => {
      if (!log.deaconId) return;
      if (log.monthKey !== currentMonthKey) return;
      const pts = log.points > 0 ? log.points : 0;
      map[log.deaconId] = (map[log.deaconId] || 0) + pts;
    });
    return map;
  }, [pointsLogs, currentMonthKey]);

  // Stats
  const stats = useMemo(() => {
    const paidSubsThisMonth = subscriptions.filter((s) => s.paid).length;
    return {
      totalAccounts: allUsers.length,
      activeDeacons: deaconUsers.length,
      paidSubsThisMonth,
      pendingReqCount: pendingRequests.length,
      unpaidSubsCount: subscriptions.length - paidSubsThisMonth,
    };
  }, [allUsers, deaconUsers, subscriptions, pendingRequests]);

  // Leaderboard: top 10 deacons by total XP
  const leaderboard = useMemo<LeaderboardEntry[]>(() => {
    const list = deaconUsers.map((d) => {
      const totalXP = totalXPMap[d.id] || 0;
      const monthPoints = monthPointsMap[d.id] || 0;
      const levelInfo = computeLevel(totalXP);
      const rankInfo = getRankInfo(levelInfo.rank);
      return { deacon: d, totalXP, monthPoints, levelInfo, rankInfo };
    });
    list.sort((a, b) => b.totalXP - a.totalXP || b.monthPoints - a.monthPoints);
    return list.slice(0, 10);
  }, [deaconUsers, totalXPMap, monthPointsMap]);

  // Birthdays — today + upcoming this week
  const birthdays = useMemo(() => {
    const todayDay = now.getDate();
    const todayMonth = now.getMonth() + 1;
    const today: UserData[] = [];
    const upcoming: UserData[] = [];

    deaconUsers.forEach((d) => {
      if (!d.birthDate) return;
      const clean = d.birthDate.trim();
      let bDay = 0;
      let bMonth = 0;
      if (clean.includes('-')) {
        const parts = clean.split('-');
        if (parts.length === 3) {
          if (parts[0].length === 4) {
            // YYYY-MM-DD
            bMonth = parseInt(parts[1], 10);
            bDay = parseInt(parts[2], 10);
          } else {
            // DD-MM-YYYY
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
      if (bDay === todayDay && bMonth === todayMonth) {
        today.push(d);
      } else if (bMonth === todayMonth && bDay > todayDay && bDay <= todayDay + 7) {
        upcoming.push(d);
      }
    });

    return { today, upcoming };
  }, [deaconUsers, now]);

  // Recent activity feed (last 15 events)
  const recentActivityFeed = useMemo<ActivityItem[]>(() => {
    const items: ActivityItem[] = [];

    attendanceRecords.slice(0, 30).forEach((a) => {
      const ts = a.date
        ? new Date(a.date).getTime()
        : a.createdAt
        ? new Date(a.createdAt).getTime()
        : 0;
      items.push({
        id: `att-${a.id}`,
        type: 'attendance',
        title: `حضور: ${a.deaconName || 'شماس'}`,
        subtitle: a.activityName || 'قداس',
        actor: a.recordedByName,
        timestamp: ts,
        icon: UserCheck,
        color: 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30',
        glow: 'shadow-[0_0_12px_rgba(16,185,129,0.35)]',
      });
    });

    pointsLogs.slice(0, 30).forEach((p) => {
      const pts = Number(p.points) || 0;
      const ts = p.date ? new Date(p.date).getTime() : 0;
      items.push({
        id: `pts-${p.id}`,
        type: 'points',
        title: `${pts > 0 ? '+' : ''}${pts} نقطة`,
        subtitle: p.reason || 'إضافة نقاط',
        actor: p.addedBy,
        timestamp: ts,
        icon: Star,
        color:
          pts >= 0
            ? 'bg-amber-500/20 text-amber-300 border border-amber-500/30'
            : 'bg-rose-500/20 text-rose-300 border border-rose-500/30',
        glow: pts >= 0 ? 'shadow-[0_0_12px_rgba(245,194,66,0.35)]' : '',
      });
    });

    subscriptions.slice(0, 15).forEach((s) => {
      const ts = s.paidAt ? new Date(s.paidAt).getTime() : 0;
      items.push({
        id: `sub-${s.id}`,
        type: 'subscription',
        title: s.paid ? 'اشتراك مدفوع' : 'اشتراك غير مسدد',
        subtitle: `${s.deaconName || 'شماس'} • ${s.monthKey}`,
        timestamp: ts,
        icon: CreditCard,
        color: s.paid
          ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30'
          : 'bg-rose-500/20 text-rose-300 border border-rose-500/30',
        glow: '',
      });
    });

    pendingRequests.forEach((r) => {
      const ts = r.createdAt ? new Date(r.createdAt).getTime() : 0;
      items.push({
        id: `req-${r.id}`,
        type: 'request',
        title: `طلب تسجيل: ${r.fullName || 'زائر'}`,
        subtitle: r.phone || r.area || '',
        timestamp: ts,
        icon: Clock,
        color: 'bg-sky-500/20 text-sky-300 border border-sky-500/30',
        glow: '',
      });
    });

    items.sort((a, b) => b.timestamp - a.timestamp);
    return items.slice(0, 15);
  }, [attendanceRecords, pointsLogs, subscriptions, pendingRequests]);

  // Alerts
  const inactiveDeaconCount = useMemo(() => {
    const twoWeeksAgoMs = Date.now() - 14 * 24 * 60 * 60 * 1000;
    const recentByDeacon: Record<string, number> = {};
    attendanceRecords.forEach((a) => {
      const ts = a.date ? new Date(a.date).getTime() : 0;
      if (ts >= twoWeeksAgoMs && a.deaconId) {
        recentByDeacon[a.deaconId] = (recentByDeacon[a.deaconId] || 0) + 1;
      }
    });
    return deaconUsers.filter((d) => !(recentByDeacon[d.id] > 0)).length;
  }, [attendanceRecords, deaconUsers]);

  const alerts = useMemo<AlertItem[]>(() => {
    const list: AlertItem[] = [];

    if (inactiveDeaconCount > 0) {
      list.push({
        id: 'inactive-deacons',
        severity: 'warning',
        title: 'شمامسة بدون حضور',
        detail: `${inactiveDeaconCount} شماس لم يحضر أي قداس خلال الأسبوعين الماضيين. تابعهم عبر قسم الحضور.`,
        count: inactiveDeaconCount,
        actionLabel: 'تسجيل حضور',
        actionPath: '/admin/attendance',
        icon: UserCheck,
      });
    }

    if (stats.unpaidSubsCount > 0) {
      list.push({
        id: 'unpaid-subs',
        severity: 'danger',
        title: 'اشتراكات غير مسددة',
        detail: `${stats.unpaidSubsCount} اشتراك غير مسدد لشهر ${currentMonthNameAr}. تابع تحصيل 30 ج لكل شماس.`,
        count: stats.unpaidSubsCount,
        actionLabel: 'إدارة الاشتراكات',
        actionPath: '/admin/subscriptions',
        icon: CreditCard,
      });
    }

    if (stats.pendingReqCount > 0) {
      list.push({
        id: 'pending-requests',
        severity: 'info',
        title: 'طلبات تسجيل بانتظار المراجعة',
        detail: `${stats.pendingReqCount} طلب تسجيل جديد بانتظار الموافقة.`,
        count: stats.pendingReqCount,
        actionLabel: 'مراجعة الطلبات',
        actionPath: '/admin/requests',
        icon: Clock,
      });
    }

    if (birthdays.today.length > 0) {
      list.push({
        id: 'birthdays-today',
        severity: 'info',
        title: 'أعياد ميلاد اليوم 🎂',
        detail: birthdays.today.map((d) => d.fullName).join('، '),
        count: birthdays.today.length,
        actionLabel: 'إرسال تهنئة',
        actionPath: '',
        icon: Cake,
      });
    }

    return list;
  }, [inactiveDeaconCount, stats, currentMonthNameAr, birthdays.today]);

  // Filtered accounts for accounts tab
  const filteredAccounts = useMemo(() => {
    let list = allUsers;
    if (roleFilter !== 'all') {
      list = list.filter((u) => u.role === roleFilter);
    }
    const term = accountsSearch.trim().toLowerCase();
    if (term) {
      list = list.filter(
        (u) =>
          (u.fullName || '').toLowerCase().includes(term) ||
          (u.username || '').toLowerCase().includes(term),
      );
    }
    const roleOrder: Record<string, number> = {
      admin: 0, assistant: 1, chorus_admin: 2, deacon: 3, parent: 4,
    };
    return [...list].sort((a, b) => {
      const ra = roleOrder[a.role] ?? 99;
      const rb = roleOrder[b.role] ?? 99;
      if (ra !== rb) return ra - rb;
      return (a.fullName || '').localeCompare(b.fullName || '', 'ar');
    });
  }, [allUsers, accountsSearch, roleFilter]);

  // Quick links for overview tab
  const quickLinks = useMemo<QuickLink[]>(() => [
    { title: 'إدارة المجاميع', desc: 'إنشاء وتعديل الخورسات (المجاميع) المتعددة', icon: Layers, color: 'from-indigo-600 to-purple-700', path: '/admin/groups', badge: activeGroup ? 'نشط' : undefined },
    { title: 'المسابقات الجماعية', desc: 'تنظيم المسابقات بين الخورسات', icon: Trophy, color: 'from-emerald-600 to-teal-700', path: '/admin/competitions', badge: competitions.length > 0 ? `${competitions.length}` : undefined },
    { title: 'الشمامسة', desc: 'إضافة وتعديل حسابات الشمامسة', icon: Users, color: 'from-blue-600 to-cyan-700', path: '/admin/users', badge: `${deaconUsers.length}` },
    { title: 'الفرق', desc: 'إدارة الفرق والمجموعات الداخلية', icon: Users, color: 'from-cyan-600 to-sky-700', path: '/admin/teams' },
    { title: 'المناطق', desc: 'المناطق الجغرافية للافتقاد', icon: MapPin, color: 'from-rose-600 to-pink-700', path: '/admin/areas' },
    { title: 'الأنشطة', desc: 'القداسات والأنشطة ونقاطها', icon: Activity, color: 'from-teal-600 to-emerald-700', path: '/admin/activities' },
    { title: 'المستويات', desc: 'تحديد نقاط ومسميات الرتب', icon: Award, color: 'from-amber-600 to-yellow-700', path: '/admin/levels' },
    { title: 'النقاط', desc: 'إضافة وتعديل نقاط الشمامسة', icon: Star, color: 'from-amber-500 to-orange-700', path: '/admin/points' },
    { title: 'الطلبات', desc: 'مراجعة طلبات التسجيل', icon: Clock, color: 'from-indigo-500 to-blue-700', path: '/admin/requests', badge: stats.pendingReqCount > 0 ? `${stats.pendingReqCount}` : undefined },
    { title: 'الاشتراكات', desc: 'متابعة دفع 30 ج شهرياً', icon: CreditCard, color: 'from-emerald-500 to-green-700', path: '/admin/subscriptions', badge: `${stats.paidSubsThisMonth}/${stats.activeDeacons}` },
    { title: 'الإشعارات', desc: 'إرسال الإشعارات العامة والمجدولة', icon: Bell, color: 'from-purple-600 to-fuchsia-700', path: '/admin/notifications' },
    { title: 'أفإقاد', desc: 'نظام الافتقاد الأسبوعي', icon: Phone, color: 'from-orange-500 to-red-700', path: '/admin/afetqad' },
    { title: 'قاعة الشرف', desc: 'أرشيف الفائزين شهرياً', icon: Medal, color: 'from-yellow-600 to-amber-700', path: '/admin/hall-of-fame' },
    { title: 'التقارير', desc: 'تقارير مفصلة بالأنشطة والنقاط', icon: Activity, color: 'from-violet-600 to-indigo-700', path: '/admin/reports' },
    { title: 'الاختبارات', desc: 'إنشاء وإدارة الاختبارات', icon: FileQuestion, color: 'from-fuchsia-600 to-purple-700', path: '/quizzes', badge: quizzes.length > 0 ? `${quizzes.length}` : undefined },
    { title: 'المواد الدراسية', desc: 'الألحان والطقس والمواد', icon: BookOpen, color: 'from-sky-600 to-blue-700', path: '/study' },
  ], [activeGroup, competitions.length, deaconUsers.length, stats, quizzes.length]);

  // ---------------------------------------------------------------------
  // HANDLERS
  // ---------------------------------------------------------------------
  const handleRefresh = () => {
    setRefreshing(true);
    setLastUpdated(new Date());
    setTimeout(() => setRefreshing(false), 600);
  };

  const handleResetPassword = async (account: UserData) => {
    if (!account.id) return;
    setResettingId(account.id);
    setDashboardError(null);
    try {
      const newPass = generatePassword(10);
      await updateDoc(doc(db, 'users', account.id), { tempPassword: newPass });
      // onSnapshot on users will refresh the row automatically
    } catch (e: any) {
      console.error('Reset password failed', e);
      setDashboardError(`تعذّر إعادة تعيين كلمة المرور لـ ${account.fullName}: ${e?.message || e}`);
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
      console.error('Copy failed', e);
      setDashboardError('تعذّر نسخ اسم المستخدم.');
    }
  };

  const handleCopyPassword = async (account: UserData) => {
    if (!account.tempPassword) return;
    try {
      await navigator.clipboard.writeText(account.tempPassword);
      setCopiedId(`${account.id}-pwd`);
      setTimeout(() => setCopiedId(null), 1500);
    } catch (e) {
      console.error('Copy password failed', e);
      setDashboardError('تعذّر نسخ كلمة المرور.');
    }
  };

  const handleSendBirthdayGreeting = async (deacon: UserData) => {
    setCongratsLoading(deacon.id);
    setDashboardError(null);
    try {
      const message = `رسالة من كنيسة السيدة العذراء وماريوحنا الرسول — خورس الشمامسة: كل سنة وانت طيب يا ${deacon.fullName} 🎉🎂`;
      await addDoc(collection(db, 'notifications_inbox'), {
        userId: deacon.id,
        title: '🎂 تهنئة خاصة بعيد ميلادك المبارك',
        body: message,
        date: new Date().toISOString(),
        read: false,
        type: 'birthday',
        icon: 'Cake',
        groupId: effectiveGroupId,
      });
      // Birthday points reward (matches the 'birthday_greeted' badge xpReward: 25)
      await addDoc(collection(db, 'points_log'), {
        deaconId: deacon.id,
        reason: 'هدية عيد الميلاد المبارك 🎂',
        points: 25,
        date: new Date().toISOString(),
        addedBy: userData?.id || 'admin',
        monthKey: currentMonthKey,
        groupId: effectiveGroupId,
      });
      fireConfetti(60, 3500);
      setCongratsSent((prev) => ({ ...prev, [deacon.id]: true }));
    } catch (e: any) {
      console.error('Birthday greeting failed', e);
      setDashboardError(`تعذّر إرسال التهنئة لـ ${deacon.fullName}: ${e?.message || e}`);
    } finally {
      setCongratsLoading(null);
    }
  };

  // ---------------------------------------------------------------------
  // RENDER
  // ---------------------------------------------------------------------
  const tabs: Array<{ id: TabId; label: string; icon: IconType; badge?: number }> = [
    { id: 'overview', label: 'نظرة عامة', icon: Activity },
    { id: 'accounts', label: 'حسابات المجموعة', icon: ShieldCheck },
    { id: 'activity', label: 'آخر النشاطات', icon: Zap },
    { id: 'alerts', label: 'تنبيهات', icon: AlertTriangle, badge: alerts.length || undefined },
    { id: 'leaderboard', label: 'المتصدرون', icon: Crown },
  ];

  const lastUpdatedStr = lastUpdated.toLocaleTimeString('ar-EG', {
    hour: '2-digit', minute: '2-digit', second: '2-digit',
  });

  return (
    <div className="space-y-6 p-4 md:p-6 animate-fade-in">
      {/* ===== Error banner ===== */}
      {dashboardError && (
        <div className="flex items-start gap-3 p-4 rounded-2xl bg-rose-500/15 border border-rose-500/40 text-rose-100 backdrop-blur-md animate-fade-in-up">
          <AlertCircle className="w-5 h-5 text-rose-300 shrink-0 mt-0.5" />
          <div className="flex-1 text-sm font-medium leading-relaxed">{dashboardError}</div>
          <button
            onClick={() => setDashboardError(null)}
            className="text-rose-300 hover:text-rose-100 text-xs font-bold shrink-0"
          >
            ✕
          </button>
        </div>
      )}

      {/* ===== Hero Header ===== */}
      <header className="card-premium p-6 md:p-8 animate-fade-in-up">
        <div className="flex flex-col lg:flex-row lg:items-start justify-between gap-6">
          <div className="space-y-3 flex-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span
                className="inline-flex items-center gap-2 px-3 py-1.5 rounded-full text-xs font-bold border backdrop-blur-md"
                style={{
                  borderColor: `${activeGroupColor}66`,
                  color: activeGroupColor,
                  background: `${activeGroupColor}1a`,
                }}
              >
                <span className="text-base leading-none">{activeGroupIcon}</span>
                {activeGroupName}
              </span>
              <span className="badge-glow inline-flex items-center gap-1.5">
                <Sparkles className="w-3 h-3" />
                لوحة الإدارة
              </span>
            </div>

            <h1 className="text-3xl md:text-4xl font-black text-gradient-gold leading-tight">
              لوحة تحكم الإدارة
            </h1>

            <p className="text-sm text-slate-300/80">
              مرحباً {userData?.fullName || 'بك'} — يمكنك إدارة كل أقسام الخدمة من مكان واحد.
            </p>

            <div className="flex items-center gap-3 text-xs text-slate-400">
              <Clock className="w-3.5 h-3.5" />
              <span>آخر تحديث: {lastUpdatedStr}</span>
              <button
                onClick={handleRefresh}
                disabled={refreshing}
                className="btn-glow px-3 py-1 text-xs inline-flex items-center gap-1.5 disabled:opacity-60"
              >
                <RotateCcw className={clsx('w-3 h-3', refreshing && 'animate-spin')} />
                تحديث
              </button>
            </div>
          </div>

          {/* Stat cards */}
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 lg:max-w-2xl w-full">
            <StatCard icon={Users} label="إجمالي الحسابات" value={stats.totalAccounts} gradient="from-blue-500 to-indigo-600" delay={0} />
            <StatCard icon={UserCheck} label="شمامسة نشطون" value={stats.activeDeacons} gradient="from-emerald-500 to-teal-600" delay={0.05} />
            <StatCard icon={CreditCard} label="اشتراكات مدفوعة" value={stats.paidSubsThisMonth} gradient="from-amber-500 to-yellow-600" delay={0.1} />
            <StatCard icon={Clock} label="طلبات بانتظار المراجعة" value={stats.pendingReqCount} gradient="from-rose-500 to-pink-600" delay={0.15} />
          </div>
        </div>
      </header>

      {/* ===== Quick Actions Panel ===== */}
      <section className="card-premium p-5 animate-fade-in-up stagger-1">
        <div className="flex items-center gap-2 mb-4">
          <div className="p-2 rounded-xl bg-gradient-to-br from-amber-500/30 to-yellow-600/20 text-amber-300 border border-amber-500/30">
            <Zap className="w-4 h-4" />
          </div>
          <h2 className="text-base font-extrabold text-slate-100">إجراءات سريعة</h2>
        </div>
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-3">
          <QuickAction icon={Users} label="إضافة شماس" gradient="from-blue-600 to-cyan-600" onClick={() => navigate('/admin/users?add=1')} />
          <QuickAction icon={UserCheck} label="تسجيل حضور" gradient="from-emerald-600 to-teal-600" onClick={() => navigate('/admin/attendance')} />
          <QuickAction icon={Bell} label="إرسال إشعار" gradient="from-purple-600 to-fuchsia-600" onClick={() => navigate('/admin/notifications')} />
          <QuickAction icon={Star} label="إضافة نقاط" gradient="from-amber-500 to-orange-600" onClick={() => navigate('/admin/points')} />
          <QuickAction icon={FileQuestion} label="إنشاء اختبار" gradient="from-rose-500 to-pink-600" onClick={() => navigate('/quizzes/create')} />
          <QuickAction icon={Layers} label="إدارة الخورس" gradient="from-indigo-600 to-purple-600" onClick={() => navigate('/admin/chorus')} />
        </div>
      </section>

      {/* ===== Tab Navigation ===== */}
      <nav className="card-premium p-2 animate-fade-in-up stagger-2">
        <div className="flex items-center gap-1 overflow-x-auto no-scrollbar">
          {tabs.map((tab) => {
            const isActive = activeTab === tab.id;
            const Icon = tab.icon;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={clsx(
                  'flex items-center gap-2 px-4 py-2.5 rounded-xl text-sm font-bold transition-all whitespace-nowrap',
                  isActive
                    ? 'bg-gradient-to-br from-purple-600 to-indigo-600 text-white shadow-[0_0_15px_rgba(139,92,246,0.4)]'
                    : 'text-slate-300 hover:text-white hover:bg-white/5',
                )}
              >
                <Icon className="w-4 h-4" />
                {tab.label}
                {tab.badge ? (
                  <span
                    className={clsx(
                      'px-1.5 py-0.5 rounded-full text-[10px] font-black',
                      isActive ? 'bg-white/25 text-white' : 'bg-rose-500 text-white animate-pulse',
                    )}
                  >
                    {tab.badge}
                  </span>
                ) : null}
              </button>
            );
          })}
        </div>
      </nav>

      {/* ===== Tab Content ===== */}
      {activeTab === 'overview' && (
        <OverviewTab
          stats={stats}
          birthdays={birthdays}
          congratsSent={congratsSent}
          congratsLoading={congratsLoading}
          onSendCongrats={handleSendBirthdayGreeting}
          quickLinks={quickLinks}
          navigate={navigate}
          activeGroupName={activeGroupName}
        />
      )}

      {activeTab === 'accounts' && (
        <AccountsTab
          accounts={filteredAccounts}
          totalCount={allUsers.length}
          activeGroupName={activeGroupName}
          activeGroupColor={activeGroupColor}
          activeGroupIcon={activeGroupIcon}
          search={accountsSearch}
          setSearch={setAccountsSearch}
          roleFilter={roleFilter}
          setRoleFilter={setRoleFilter}
          showPasswordMap={showPasswordMap}
          setShowPasswordMap={setShowPasswordMap}
          copiedId={copiedId}
          resettingId={resettingId}
          onCopy={handleCopyUsername}
          onCopyPassword={handleCopyPassword}
          onReset={handleResetPassword}
          onShowAll={() => navigate('/admin/users')}
        />
      )}

      {activeTab === 'activity' && (
        <ActivityTab items={recentActivityFeed} activeGroupName={activeGroupName} />
      )}

      {activeTab === 'alerts' && (
        <AlertsTab alerts={alerts} navigate={navigate} />
      )}

      {activeTab === 'leaderboard' && (
        <LeaderboardTab
          leaderboard={leaderboard}
          navigate={navigate}
          activeGroupName={activeGroupName}
          currentMonthNameAr={currentMonthNameAr}
        />
      )}
    </div>
  );
};

// =========================================================================
// OVERVIEW TAB
// =========================================================================
const OverviewTab: React.FC<{
  stats: {
    totalAccounts: number;
    activeDeacons: number;
    paidSubsThisMonth: number;
    pendingReqCount: number;
    unpaidSubsCount: number;
  };
  birthdays: { today: UserData[]; upcoming: UserData[] };
  congratsSent: Record<string, boolean>;
  congratsLoading: string | null;
  onSendCongrats: (deacon: UserData) => void;
  quickLinks: QuickLink[];
  navigate: ReturnType<typeof useNavigate>;
  activeGroupName: string;
}> = ({ stats, birthdays, congratsSent, congratsLoading, onSendCongrats, quickLinks, navigate, activeGroupName }) => {
  return (
    <div className="space-y-6 animate-fade-in">
      {/* Repeated stat cards (animated) */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <StatCard icon={Users} label="إجمالي الحسابات" value={stats.totalAccounts} gradient="from-blue-500 to-indigo-600" delay={0} />
        <StatCard icon={UserCheck} label="شمامسة نشطون" value={stats.activeDeacons} gradient="from-emerald-500 to-teal-600" delay={0.05} />
        <StatCard icon={CreditCard} label="اشتراكات مدفوعة" value={stats.paidSubsThisMonth} gradient="from-amber-500 to-yellow-600" delay={0.1} />
        <StatCard icon={Clock} label="طلبات بانتظار المراجعة" value={stats.pendingReqCount} gradient="from-rose-500 to-pink-600" delay={0.15} />
      </div>

      {/* Birthday cards */}
      <section className="card-premium p-5 md:p-6 animate-fade-in-up stagger-1">
        <div className="flex items-center justify-between gap-3 mb-4">
          <div className="flex items-center gap-3">
            <div className="p-3 rounded-2xl bg-gradient-to-br from-amber-500 to-pink-600 text-white shadow-lg animate-pulse-glow">
              <Cake className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-extrabold text-slate-100 text-base flex items-center gap-2">
                متابعة أعياد الميلاد
                {birthdays.today.length > 0 && (
                  <span className="px-2.5 py-0.5 bg-rose-500 text-white rounded-full text-xs font-black animate-bounce-soft">
                    {birthdays.today.length} اليوم!
                  </span>
                )}
              </h3>
              <p className="text-xs text-slate-400 mt-0.5">
                إرسال التهنئة وإضافة 25 نقطة لكل شماس
              </p>
            </div>
          </div>
        </div>

        {birthdays.today.length > 0 ? (
          <div className="space-y-3">
            <h4 className="text-xs font-bold text-amber-300 flex items-center gap-1.5">
              <Sparkles className="w-4 h-4" />
              أعياد ميلاد اليوم المباركة:
            </h4>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {birthdays.today.map((d) => (
                <BirthdayCard
                  key={d.id}
                  deacon={d}
                  congratsSent={!!congratsSent[d.id]}
                  loading={congratsLoading === d.id}
                  onCongrats={() => onSendCongrats(d)}
                />
              ))}
            </div>
          </div>
        ) : (
          <div className="glass-soft p-4 rounded-2xl border border-white/5 text-xs text-slate-400 flex items-center justify-between">
            <span className="flex items-center gap-2">
              <Cake className="w-4 h-4 text-amber-400" />
              لا يوجد أعياد ميلاد شمامسة اليوم.
            </span>
            {birthdays.upcoming.length > 0 && (
              <span className="font-bold text-amber-300">
                {birthdays.upcoming.length} شماس يحتفلون هذا الأسبوع.
              </span>
            )}
          </div>
        )}

        {birthdays.upcoming.length > 0 && (
          <div className="pt-3">
            <p className="text-[11px] font-bold text-slate-400 mb-2">أعياد الميلاد القادمة هذا الأسبوع:</p>
            <div className="flex flex-wrap gap-2">
              {birthdays.upcoming.map((d) => (
                <div
                  key={d.id}
                  className="glass-soft px-3 py-1.5 rounded-xl border border-white/5 text-xs text-slate-200 flex items-center gap-2 font-medium hover:border-amber-500/30 transition-colors"
                >
                  <span>🎂 {d.fullName}</span>
                  <span className="text-[10px] text-amber-300 bg-amber-500/10 px-2 py-0.5 rounded-md">
                    ({d.birthDate})
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}
      </section>

      {/* Quick links grid */}
      <section className="animate-fade-in-up stagger-2">
        <div className="flex items-center gap-2 mb-4">
          <div className="p-2 rounded-xl bg-gradient-to-br from-purple-500/30 to-indigo-600/20 text-purple-300 border border-purple-500/30">
            <Layers className="w-4 h-4" />
          </div>
          <h2 className="text-base font-extrabold text-slate-100">روابط سريعة لكل الأقسام</h2>
          <span className="text-xs text-slate-500 font-bold mr-auto">{activeGroupName}</span>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-3">
          {quickLinks.map((link, idx) => {
            const Icon = link.icon;
            return (
              <button
                key={idx}
                onClick={() => navigate(link.path)}
                className="card-premium p-4 text-right group hover:scale-[1.02] transition-transform animate-fade-in-up"
                style={{ animationDelay: `${idx * 0.03}s` }}
              >
                <div className="flex items-start gap-3">
                  <div className={clsx('w-11 h-11 rounded-xl bg-gradient-to-br flex items-center justify-center shrink-0 shadow-lg group-hover:scale-110 transition-transform', link.color)}>
                    <Icon className="w-5 h-5 text-white" />
                  </div>
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-2 flex-wrap">
                      <h3 className="font-bold text-slate-100 text-sm">{link.title}</h3>
                      {link.badge && (
                        <span className="badge-glow px-2 py-0.5 text-[10px] font-black">{link.badge}</span>
                      )}
                    </div>
                    <p className="text-[11px] text-slate-400 mt-1 leading-relaxed line-clamp-2">{link.desc}</p>
                  </div>
                  <ChevronLeft className="w-4 h-4 text-slate-500 group-hover:text-purple-400 transition-colors shrink-0" />
                </div>
              </button>
            );
          })}
        </div>
      </section>
    </div>
  );
};

// =========================================================================
// BirthdayCard — single birthday row with congratulate button
// =========================================================================
const BirthdayCard: React.FC<{
  deacon: UserData;
  congratsSent: boolean;
  loading: boolean;
  onCongrats: () => void;
}> = ({ deacon, congratsSent, loading, onCongrats }) => (
  <div className="glass-soft p-3.5 rounded-2xl border border-amber-500/20 flex items-center justify-between gap-3 hover:border-amber-500/40 transition-colors">
    <div className="flex items-center gap-3 min-w-0">
      {deacon.photoUrl ? (
        <img src={deacon.photoUrl} alt="" className="w-11 h-11 rounded-full object-cover border-2 border-amber-400/50 shrink-0" />
      ) : (
        <div className="w-11 h-11 rounded-full bg-gradient-to-br from-amber-500/30 to-pink-600/20 text-amber-300 flex items-center justify-center text-lg shrink-0 border border-amber-500/30">
          🎂
        </div>
      )}
      <div className="min-w-0">
        <p className="font-bold text-slate-100 text-sm truncate">{deacon.fullName}</p>
        <p className="text-xs text-amber-300/80 font-medium">{deacon.birthDate}</p>
      </div>
    </div>
    <button
      onClick={onCongrats}
      disabled={congratsSent || loading}
      className={clsx(
        'px-3 py-2 rounded-xl text-xs font-bold flex items-center gap-1.5 transition-all shrink-0',
        congratsSent
          ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30'
          : 'btn-gold px-4',
      )}
    >
      {loading ? (
        <span className="animate-spin text-xs">⏳</span>
      ) : congratsSent ? (
        <>
          <CheckCircle2 className="w-3.5 h-3.5" />
          تم الإرسال
        </>
      ) : (
        <>
          <Send className="w-3.5 h-3.5" />
          تهنئة +25 نقطة
        </>
      )}
    </button>
  </div>
);

// =========================================================================
// ACCOUNTS TAB — CRITICAL: username + password display (preserved & prominent)
// =========================================================================
const AccountsTab: React.FC<{
  accounts: UserData[];
  totalCount: number;
  activeGroupName: string;
  activeGroupColor: string;
  activeGroupIcon: string;
  search: string;
  setSearch: (v: string) => void;
  roleFilter: 'all' | UserData['role'];
  setRoleFilter: (v: 'all' | UserData['role']) => void;
  showPasswordMap: Record<string, boolean>;
  setShowPasswordMap: React.Dispatch<React.SetStateAction<Record<string, boolean>>>;
  copiedId: string | null;
  resettingId: string | null;
  onCopy: (account: UserData) => void;
  onCopyPassword: (account: UserData) => void;
  onReset: (account: UserData) => void;
  onShowAll: () => void;
}> = ({
  accounts, totalCount, activeGroupName, activeGroupColor, activeGroupIcon,
  search, setSearch, roleFilter, setRoleFilter,
  showPasswordMap, setShowPasswordMap, copiedId, resettingId,
  onCopy, onCopyPassword, onReset, onShowAll,
}) => {
  const visibleAccounts = accounts.slice(0, 50);
  const hasMore = accounts.length > 50;

  const roleLabel = (role: UserData['role']): string =>
    role === 'admin' ? 'مدير'
    : role === 'assistant' ? 'مساعد'
    : role === 'chorus_admin' ? 'أدمن خورس'
    : role === 'parent' ? 'ولي أمر'
    : 'شماس';

  const roleBadgeClass = (role: UserData['role']): string =>
    role === 'admin' ? 'badge-rose'
    : role === 'assistant' ? 'badge-glow'
    : role === 'chorus_admin' ? 'badge-gold'
    : role === 'parent' ? 'badge-sky'
    : 'badge-emerald';

  return (
    <div className="card-premium overflow-hidden animate-fade-in">
      {/* Header */}
      <div className="p-5 border-b border-white/5 bg-gradient-to-l from-purple-600/10 to-transparent flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="p-2.5 rounded-2xl bg-gradient-to-br from-indigo-600 to-purple-700 text-white shadow-lg">
            <ShieldCheck className="w-5 h-5" />
          </div>
          <div>
            <h3 className="text-base font-extrabold text-slate-100">
              حسابات المجموعة — {activeGroupName}
            </h3>
            <p className="text-xs text-slate-400 mt-0.5">
              عرض اسم المستخدم وكلمة المرور لكل حساب — يمكنك النسخ أو إعادة التعيين.
            </p>
          </div>
        </div>
        <span className="badge-glow px-3 py-1 text-xs font-bold self-start md:self-auto">
          {totalCount} حساب
        </span>
      </div>

      {/* Search + filter */}
      <div className="p-4 flex flex-col md:flex-row gap-3 border-b border-white/5">
        <div className="relative flex-1">
          <Search className="w-4 h-4 text-slate-400 absolute right-3.5 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="ابحث بالاسم أو اسم المستخدم..."
            className="input-premium pr-10"
          />
          {search && (
            <button
              onClick={() => setSearch('')}
              className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-200 text-xs font-bold"
            >
              ✕
            </button>
          )}
        </div>
        <select
          value={roleFilter}
          onChange={(e) => setRoleFilter(e.target.value as 'all' | UserData['role'])}
          className="input-premium md:w-48"
        >
          <option value="all">جميع الأدوار</option>
          <option value="admin">المدير</option>
          <option value="assistant">مساعد</option>
          <option value="chorus_admin">أدمن خورس</option>
          <option value="deacon">شماس</option>
          <option value="parent">ولي أمر</option>
        </select>
      </div>

      {/* Table */}
      <div className="max-h-96 overflow-y-auto">
        <table className="w-full text-right text-xs">
          <thead className="glass sticky top-0 z-10 text-slate-300 font-extrabold">
            <tr>
              <th className="py-3 px-4">الاسم / الدور</th>
              <th className="py-3 px-4">اسم المستخدم</th>
              <th className="py-3 px-4">كلمة المرور</th>
              <th className="py-3 px-4">المجموعة</th>
              <th className="py-3 px-4 text-center">إجراءات</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-white/5 font-medium text-slate-200">
            {visibleAccounts.length === 0 && (
              <tr>
                <td colSpan={5} className="py-8 text-center text-slate-500 text-xs">
                  لا توجد حسابات مطابقة في هذه المجموعة.
                </td>
              </tr>
            )}
            {visibleAccounts.map((account) => {
              const isVisible = !!showPasswordMap[account.id];
              return (
                <tr key={account.id} className="hover:bg-white/5 transition-colors">
                  {/* Avatar + name + role */}
                  <td className="py-3 px-4">
                    <div className="flex items-center gap-2.5">
                      {account.photoUrl ? (
                        <img
                          src={account.photoUrl}
                          alt=""
                          className="w-9 h-9 rounded-full object-cover border border-white/10 shrink-0"
                        />
                      ) : (
                        <div className="w-9 h-9 rounded-full bg-gradient-to-br from-purple-600/40 to-indigo-700/40 text-purple-200 font-black text-xs flex items-center justify-center shrink-0 border border-white/10">
                          {account.fullName?.[0] || '✝'}
                        </div>
                      )}
                      <div className="min-w-0">
                        <p className="font-bold text-slate-100 text-sm truncate">
                          {account.fullName || 'بدون اسم'}
                        </p>
                        <span className={clsx('inline-block mt-0.5 px-1.5 py-0.5 rounded-md text-[10px] font-bold', roleBadgeClass(account.role))}>
                          {roleLabel(account.role)}
                        </span>
                      </div>
                    </div>
                  </td>

                  {/* Username + copy */}
                  <td className="py-3 px-4">
                    <div className="flex items-center gap-1.5">
                      <code className="text-[11px] font-mono bg-white/5 px-2 py-1 rounded-md text-slate-200 border border-white/5" dir="ltr">
                        @{account.username || '—'}
                      </code>
                      <button
                        onClick={() => onCopy(account)}
                        className="p-1 text-slate-400 hover:text-emerald-400 transition-colors"
                        title="نسخ اسم المستخدم"
                      >
                        {copiedId === account.id
                          ? <Check className="w-3.5 h-3.5 text-emerald-400" />
                          : <Copy className="w-3.5 h-3.5" />}
                      </button>
                    </div>
                  </td>

                  {/* Password + reveal + copy + reset */}
                  <td className="py-3 px-4">
                    {account.tempPassword ? (
                      <div className="flex items-center gap-1.5">
                        <code
                          className={clsx(
                            'text-[11px] font-mono px-2 py-1 rounded-md transition-colors',
                            isVisible
                              ? 'bg-emerald-500/15 text-emerald-300 border border-emerald-500/30'
                              : 'bg-white/5 text-slate-400 border border-white/5',
                          )}
                          dir="ltr"
                        >
                          {isVisible ? account.tempPassword : '••••••••'}
                        </code>
                        <button
                          onClick={() =>
                            setShowPasswordMap((prev) => ({ ...prev, [account.id]: !prev[account.id] }))
                          }
                          className="p-1 text-slate-400 hover:text-amber-400 transition-colors"
                          title={isVisible ? 'إخفاء' : 'إظهار'}
                        >
                          {isVisible
                            ? <EyeOff className="w-3.5 h-3.5" />
                            : <Eye className="w-3.5 h-3.5" />}
                        </button>
                        <button
                          onClick={() => onCopyPassword(account)}
                          className="p-1 text-slate-400 hover:text-emerald-400 transition-colors"
                          title="نسخ كلمة المرور"
                        >
                          {copiedId === `${account.id}-pwd`
                            ? <Check className="w-3.5 h-3.5 text-emerald-400" />
                            : <Copy className="w-3.5 h-3.5" />}
                        </button>
                      </div>
                    ) : (
                      <span className="text-slate-500 text-[11px]">— غير محدد</span>
                    )}
                  </td>

                  {/* Group badge */}
                  <td className="py-3 px-4">
                    <span
                      className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[10px] font-bold border"
                      style={{
                        borderColor: `${activeGroupColor}55`,
                        color: activeGroupColor,
                        background: `${activeGroupColor}15`,
                      }}
                    >
                      <span className="text-xs leading-none">{activeGroupIcon}</span>
                      {activeGroupName}
                    </span>
                  </td>

                  {/* Actions */}
                  <td className="py-3 px-4 text-center">
                    <button
                      onClick={() => onReset(account)}
                      disabled={resettingId === account.id}
                      className="btn-glow px-2.5 py-1.5 text-[11px] inline-flex items-center gap-1 disabled:opacity-60"
                      title="توليد كلمة مرور جديدة وحفظها"
                    >
                      <RotateCcw className={clsx('w-3 h-3', resettingId === account.id && 'animate-spin')} />
                      {resettingId === account.id ? 'جارٍ...' : 'إعادة تعيين'}
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {/* Show all link */}
      {hasMore && (
        <div className="p-4 text-center border-t border-white/5">
          <button
            onClick={onShowAll}
            className="btn-gold px-5 py-2 text-xs font-bold inline-flex items-center gap-1.5"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            عرض الكل ({accounts.length} حساب) — إدارة المستخدمين
          </button>
        </div>
      )}
    </div>
  );
};

// =========================================================================
// ACTIVITY TAB — unified timeline (animate-slide-in-right)
// =========================================================================
const ActivityTab: React.FC<{
  items: ActivityItem[];
  activeGroupName: string;
}> = ({ items, activeGroupName }) => {
  if (items.length === 0) {
    return (
      <div className="card-premium p-8 text-center animate-fade-in">
        <Activity className="w-10 h-10 text-slate-500 mx-auto mb-3" />
        <p className="text-sm text-slate-400">لا توجد نشاطات حديثة في {activeGroupName} بعد.</p>
      </div>
    );
  }

  return (
    <div className="card-premium p-5 animate-fade-in">
      <div className="flex items-center gap-2 mb-4">
        <div className="p-2 rounded-xl bg-gradient-to-br from-indigo-500/30 to-purple-600/20 text-indigo-300 border border-indigo-500/30">
          <Activity className="w-4 h-4" />
        </div>
        <h2 className="text-base font-extrabold text-slate-100">آخر النشاطات</h2>
        <span className="text-xs text-slate-500 font-bold mr-auto">
          آخر {items.length} حدث في {activeGroupName}
        </span>
      </div>

      <ol className="relative space-y-3">
        {items.map((item, idx) => {
          const Icon = item.icon;
          return (
            <li
              key={item.id}
              className="flex items-start gap-3 animate-slide-in-right"
              style={{ animationDelay: `${idx * 0.04}s` }}
            >
              <div className="relative flex flex-col items-center shrink-0">
                <div
                  className={clsx(
                    'w-9 h-9 rounded-full flex items-center justify-center backdrop-blur-md',
                    item.color,
                    item.glow,
                  )}
                >
                  <Icon className="w-4 h-4" />
                </div>
                {idx < items.length - 1 && (
                  <span className="w-px flex-1 bg-white/10 mt-1 mb-1 min-h-[20px]" />
                )}
              </div>
              <div className="flex-1 min-w-0 pt-1.5 pb-2">
                <p className="text-xs font-bold text-slate-100 leading-snug truncate">
                  {item.title}
                </p>
                <p className="text-[11px] text-slate-400 truncate">{item.subtitle}</p>
                <div className="flex items-center gap-2 mt-0.5">
                  {item.actor && (
                    <span className="text-[10px] text-slate-500">بواسطة: {item.actor}</span>
                  )}
                  <span className="text-[10px] text-slate-500">
                    {relativeTime(item.timestamp)}
                  </span>
                </div>
              </div>
            </li>
          );
        })}
      </ol>
    </div>
  );
};

// =========================================================================
// ALERTS TAB — color-coded alert cards
// =========================================================================
const AlertsTab: React.FC<{
  alerts: AlertItem[];
  navigate: ReturnType<typeof useNavigate>;
}> = ({ alerts, navigate }) => {
  if (alerts.length === 0) {
    return (
      <div className="card-premium p-8 text-center animate-fade-in">
        <CheckCircle2 className="w-12 h-12 text-emerald-400 mx-auto mb-3 animate-pulse-glow" />
        <p className="text-sm text-slate-200 font-bold">لا توجد تنبيهات حالياً</p>
        <p className="text-xs text-slate-400 mt-1">كل شيء على ما يرام 🎉</p>
      </div>
    );
  }

  const severityStyles: Record<AlertItem['severity'], { card: string; iconBg: string; ring: string }> = {
    danger: {
      card: 'border-rose-500/40 bg-rose-500/10',
      iconBg: 'from-rose-600 to-pink-700',
      ring: 'shadow-[0_0_15px_rgba(244,63,94,0.25)]',
    },
    warning: {
      card: 'border-amber-500/40 bg-amber-500/10',
      iconBg: 'from-amber-600 to-yellow-700',
      ring: 'shadow-[0_0_15px_rgba(245,194,66,0.25)]',
    },
    info: {
      card: 'border-sky-500/40 bg-sky-500/10',
      iconBg: 'from-sky-600 to-blue-700',
      ring: 'shadow-[0_0_15px_rgba(14,165,233,0.25)]',
    },
  };

  return (
    <div className="grid grid-cols-1 md:grid-cols-2 gap-4 animate-fade-in">
      {alerts.map((alert, idx) => {
        const Icon = alert.icon;
        const style = severityStyles[alert.severity];
        return (
          <div
            key={alert.id}
            className={clsx(
              'card-premium p-5 flex flex-col gap-3 animate-fade-in-up',
              style.card,
              style.ring,
            )}
            style={{ animationDelay: `${idx * 0.05}s` }}
          >
            <div className="flex items-start gap-3">
              <div className={clsx('w-12 h-12 rounded-2xl bg-gradient-to-br flex items-center justify-center shadow-lg shrink-0', style.iconBg)}>
                <Icon className="w-6 h-6 text-white" />
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  <h3 className="font-extrabold text-slate-100 text-sm">{alert.title}</h3>
                  <span className={clsx('px-2 py-0.5 rounded-full text-xs font-black',
                    alert.severity === 'danger' ? 'bg-rose-500 text-white'
                    : alert.severity === 'warning' ? 'bg-amber-500 text-white'
                    : 'bg-sky-500 text-white'
                  )}>
                    {alert.count}
                  </span>
                </div>
                <p className="text-xs text-slate-300/80 mt-1 leading-relaxed line-clamp-3">
                  {alert.detail}
                </p>
              </div>
            </div>
            {alert.actionLabel && alert.actionPath && (
              <button
                onClick={() => navigate(alert.actionPath)}
                className="btn-glow self-end px-4 py-2 text-xs font-bold inline-flex items-center gap-1.5"
              >
                {alert.actionLabel}
                <ChevronLeft className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
};

// =========================================================================
// LEADERBOARD TAB — gamified top 10 by total XP
// =========================================================================
const LeaderboardTab: React.FC<{
  leaderboard: LeaderboardEntry[];
  navigate: ReturnType<typeof useNavigate>;
  activeGroupName: string;
  currentMonthNameAr: string;
}> = ({ leaderboard, navigate, activeGroupName, currentMonthNameAr }) => {
  if (leaderboard.length === 0 || leaderboard.every((e) => e.totalXP === 0)) {
    return (
      <div className="card-premium p-8 text-center animate-fade-in">
        <Trophy className="w-12 h-12 text-amber-400 mx-auto mb-3 animate-pulse-glow" />
        <p className="text-sm text-slate-200 font-bold">لا توجد نقاط مكتسبة بعد في {activeGroupName}</p>
        <p className="text-xs text-slate-400 mt-1">سيظهر المتصدرون هنا عند تسجيل النقاط.</p>
      </div>
    );
  }

  const podium = leaderboard.slice(0, 3);
  const rest = leaderboard.slice(3, 10);

  // Podium style configs
  const podiumStyles = [
    {
      // 1st — gold
      border: 'border-amber-400/60',
      bg: 'from-amber-500/20 via-yellow-500/10 to-transparent',
      badge: 'bg-gradient-to-br from-amber-400 to-yellow-600',
      icon: Crown,
      iconClass: 'text-amber-300',
      label: 'المركز الأول',
      medal: '🥇',
      ring: 'shadow-[0_0_30px_rgba(245,194,66,0.4)]',
      size: 'w-20 h-20',
    },
    {
      // 2nd — silver
      border: 'border-slate-300/50',
      bg: 'from-slate-300/20 via-slate-400/10 to-transparent',
      badge: 'bg-gradient-to-br from-slate-300 to-slate-500',
      icon: Medal,
      iconClass: 'text-slate-200',
      label: 'المركز الثاني',
      medal: '🥈',
      ring: 'shadow-[0_0_25px_rgba(203,213,225,0.3)]',
      size: 'w-16 h-16',
    },
    {
      // 3rd — bronze
      border: 'border-orange-400/50',
      bg: 'from-orange-500/20 via-amber-700/10 to-transparent',
      badge: 'bg-gradient-to-br from-orange-500 to-amber-700',
      icon: Award,
      iconClass: 'text-orange-300',
      label: 'المركز الثالث',
      medal: '🥉',
      ring: 'shadow-[0_0_25px_rgba(249,115,22,0.3)]',
      size: 'w-16 h-16',
    },
  ];

  return (
    <div className="space-y-6 animate-fade-in">
      {/* Header */}
      <div className="card-premium p-5 animate-fade-in-up">
        <div className="flex items-center gap-3">
          <div className="p-3 rounded-2xl bg-gradient-to-br from-amber-500 to-yellow-600 text-white shadow-lg animate-pulse-glow">
            <Trophy className="w-6 h-6" />
          </div>
          <div className="flex-1">
            <h2 className="text-lg font-black text-gradient-gold">
              متصدرو {activeGroupName}
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              ترتيب الشمامسة حسب إجمالي النقاط (XP) — آخر تحديث شهر {currentMonthNameAr}
            </p>
          </div>
          <button
            onClick={() => navigate('/admin/hall-of-fame')}
            className="btn-gold px-4 py-2 text-xs font-bold inline-flex items-center gap-1.5"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            عرض الكل
          </button>
        </div>
      </div>

      {/* Top 3 Podium */}
      {podium.length > 0 && (
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {podium.map((entry, idx) => {
            const style = podiumStyles[idx];
            const CrownIcon = style.icon;
            return (
              <div
                key={entry.deacon.id}
                className={clsx(
                  'card-premium p-5 flex flex-col items-center text-center relative overflow-hidden animate-bounce-soft',
                  style.border, style.ring,
                  idx === 0 && 'md:-translate-y-2',
                )}
                style={{ animationDelay: `${idx * 0.1}s` }}
              >
                {/* Gradient backdrop */}
                <div className={clsx('absolute inset-0 bg-gradient-to-b pointer-events-none', style.bg)} />

                {/* Crown badge */}
                <div className={clsx('relative z-10 px-3 py-1 rounded-full text-white text-[10px] font-black flex items-center gap-1 mb-3 shadow-lg', style.badge)}>
                  <CrownIcon className="w-3 h-3" />
                  {style.label}
                  <span>{style.medal}</span>
                </div>

                {/* Avatar */}
                <div className="relative z-10 mb-3">
                  {entry.deacon.photoUrl ? (
                    <img
                      src={entry.deacon.photoUrl}
                      alt=""
                      className={clsx('rounded-full object-cover border-4 shadow-xl', style.size)}
                      style={{ borderColor: entry.rankInfo.color }}
                    />
                  ) : (
                    <div
                      className={clsx('rounded-full flex items-center justify-center font-black text-xl border-4 shadow-xl', style.size)}
                      style={{ borderColor: entry.rankInfo.color, background: `${entry.rankInfo.color}30`, color: entry.rankInfo.color }}
                    >
                      {entry.deacon.fullName?.[0] || '✝'}
                    </div>
                  )}
                  <span
                    className="absolute -bottom-2 -right-2 text-white text-xs font-black w-7 h-7 rounded-full flex items-center justify-center border-2 border-white/20 shadow-lg"
                    style={{ background: entry.rankInfo.color }}
                  >
                    {idx + 1}
                  </span>
                </div>

                {/* Name + level */}
                <div className="relative z-10 space-y-1">
                  <p className="font-extrabold text-slate-100 text-sm truncate max-w-[180px]">
                    {entry.deacon.fullName}
                  </p>
                  <div className="flex items-center justify-center gap-1.5 flex-wrap">
                    <span
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-bold border"
                      style={{
                        borderColor: `${entry.levelInfo.level.color}66`,
                        color: entry.levelInfo.level.color,
                        background: `${entry.levelInfo.level.color}15`,
                      }}
                    >
                      <span>{entry.levelInfo.level.icon}</span>
                      مستوى {entry.levelInfo.level.level} — {entry.levelInfo.level.title}
                    </span>
                  </div>
                </div>

                {/* Total XP */}
                <div
                  className="relative z-10 mt-3 px-4 py-1.5 rounded-xl text-white font-black text-sm flex items-center gap-1.5 shadow-lg"
                  style={{ background: `linear-gradient(135deg, ${entry.rankInfo.color}, ${entry.levelInfo.level.color})` }}
                >
                  <Star className="w-3.5 h-3.5 fill-white" />
                  {entry.totalXP.toLocaleString('ar-EG')} XP
                </div>

                {/* Month points */}
                <p className="relative z-10 text-[10px] text-slate-400 mt-2">
                  شهر {currentMonthNameAr}: +{entry.monthPoints.toLocaleString('ar-EG')} نقطة
                </p>
              </div>
            );
          })}
        </div>
      )}

      {/* Ranks 4–10 */}
      {rest.length > 0 && (
        <div className="card-premium overflow-hidden animate-fade-in-up">
          <div className="p-4 border-b border-white/5">
            <h3 className="text-sm font-extrabold text-slate-100 flex items-center gap-2">
              <TrendingUp className="w-4 h-4 text-purple-400" />
              أصحاب المراكز (4 — {leaderboard.length})
            </h3>
          </div>
          <div className="divide-y divide-white/5">
            {rest.map((entry, idx) => {
              const rank = idx + 4;
              return (
                <div
                  key={entry.deacon.id}
                  className="flex items-center gap-3 p-4 hover:bg-white/5 transition-colors animate-slide-in-right"
                  style={{ animationDelay: `${idx * 0.05}s` }}
                >
                  {/* Rank */}
                  <div className="w-9 h-9 rounded-xl bg-white/5 border border-white/10 text-slate-300 font-black text-sm flex items-center justify-center shrink-0">
                    {rank}
                  </div>

                  {/* Avatar */}
                  {entry.deacon.photoUrl ? (
                    <img
                      src={entry.deacon.photoUrl}
                      alt=""
                      className="w-10 h-10 rounded-full object-cover border border-white/10 shrink-0"
                    />
                  ) : (
                    <div className="w-10 h-10 rounded-full bg-gradient-to-br from-purple-600/40 to-indigo-700/40 text-purple-200 font-black text-sm flex items-center justify-center shrink-0 border border-white/10">
                      {entry.deacon.fullName?.[0] || '✝'}
                    </div>
                  )}

                  {/* Name + level */}
                  <div className="flex-1 min-w-0">
                    <p className="font-bold text-slate-100 text-sm truncate">
                      {entry.deacon.fullName}
                    </p>
                    <span
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-bold border mt-0.5"
                      style={{
                        borderColor: `${entry.levelInfo.level.color}55`,
                        color: entry.levelInfo.level.color,
                        background: `${entry.levelInfo.level.color}10`,
                      }}
                    >
                      <span>{entry.levelInfo.level.icon}</span>
                      {entry.levelInfo.level.title}
                    </span>
                  </div>

                  {/* Month points */}
                  <div className="text-center shrink-0">
                    <p className="text-[10px] text-slate-500 font-bold">شهر {currentMonthNameAr}</p>
                    <p className="text-sm font-black text-emerald-300">+{entry.monthPoints.toLocaleString('ar-EG')}</p>
                  </div>

                  {/* Total XP */}
                  <div className="text-center shrink-0 min-w-[70px]">
                    <p className="text-[10px] text-slate-500 font-bold">إجمالي XP</p>
                    <p
                      className="text-sm font-black"
                      style={{ color: entry.rankInfo.color }}
                    >
                      {entry.totalXP.toLocaleString('ar-EG')}
                    </p>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Footer: link to HallOfFame */}
      <div className="text-center">
        <button
          onClick={() => navigate('/admin/hall-of-fame')}
          className="btn-glow px-6 py-3 text-sm font-bold inline-flex items-center gap-2"
        >
          <Trophy className="w-4 h-4" />
          عرض قاعة الشرف الكاملة
          <ChevronLeft className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
};
