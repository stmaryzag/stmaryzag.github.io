// ============================================================================
// Gamification Engine — single source of truth for XP, levels, badges,
// streaks, and achievements. Pure functions, no side effects.
// ============================================================================

import { UserData, UserLevel, Badge, LevelProgression, PointLog } from '../types';

// ---------------------------------------------------------------------------
// Level Progression — 12 tiers inspired by church hymnology + gamification
// ---------------------------------------------------------------------------
export const LEVEL_PROGRESSION: LevelProgression[] = [
  { level: 1,  title: 'مبتدئ',         minXp: 0,      color: '#94A3B8', icon: '🌱', perks: ['دخول للوحة الشماس'] },
  { level: 2,  title: 'طالب',          minXp: 100,    color: '#10B981', icon: '📖', perks: ['شارة الطالب'] },
  { level: 3,  title: 'متعلم',         minXp: 300,    color: '#0EA5E9', icon: '✨', perks: ['شارة المتعلم'] },
  { level: 4,  title: 'خادم صغير',     minXp: 600,    color: '#06B6D4', icon: '🪶', perks: ['شارة الخادم الصغير'] },
  { level: 5,  title: 'مرتل',          minXp: 1000,   color: '#8B5CF6', icon: '🎵', perks: ['شارة المرتل'] },
  { level: 6,  title: 'قارئ',          minXp: 1500,   color: '#A855F7', icon: '📚', perks: ['شارة القارئ'] },
  { level: 7,  title: 'إبصلمس',        minXp: 2200,   color: '#D946EF', icon: '🎼', perks: ['شارة الإبصلمس'] },
  { level: 8,  title: 'أغنسطس',        minXp: 3000,   color: '#EC4899', icon: '🕯️', perks: ['شارة الأغنسطس'] },
  { level: 9,  title: 'إشمعن رشاهد',  minXp: 4000,   color: '#F43F5E', icon: '👑', perks: ['شارة الإشمعن'] },
  { level: 10, title: 'شماس',          minXp: 5500,   color: '#F59E0B', icon: '✝️', perks: ['شارة الشماس الكامل'] },
  { level: 11, title: 'شماس رئيسي',    minXp: 7500,   color: '#F5C242', icon: '⭐', perks: ['شارة الشماس الرئيسي', 'هالة ذهبية'] },
  { level: 12, title: 'كاهن فخري',     minXp: 10000,  color: '#FFD700', icon: '🌟', perks: ['شارة الكاهن الفخري', 'هالة ملكية'] },
];

// ---------------------------------------------------------------------------
// Badges / Achievements — unlocked by checkKey
// ---------------------------------------------------------------------------
export const BADGES: Badge[] = [
  { id: 'first_attendance', name: 'البداية المباركة', description: 'سجلت حضورك الأول', icon: '🎉', color: '#10B981', xpReward: 50, checkKey: 'first_attendance', requirement: 'سجل حضور قداس واحد على الأقل' },
  { id: 'streak_7', name: 'أسبوع الإلتزام', description: 'حضور 7 قداسات متتالية', icon: '🔥', color: '#F59E0B', xpReward: 100, checkKey: 'streak_7', requirement: '7 حضور متتالي' },
  { id: 'streak_30', name: 'شهر الوفاء', description: 'حضور 30 قداس متتالي', icon: '💎', color: '#06B6D4', xpReward: 300, checkKey: 'streak_30', requirement: '30 حضور متتالي' },
  { id: 'perfect_quiz', name: 'العقل المستنير', description: 'اجتياز اختبار بنسبة 100%', icon: '🧠', color: '#8B5CF6', xpReward: 150, checkKey: 'perfect_quiz', requirement: 'درجة كاملة في أي اختبار' },
  { id: 'quiz_master', name: 'فقيه الكنيسة', description: 'اجتياز 5 اختبارات', icon: '🎓', color: '#A855F7', xpReward: 250, checkKey: 'quiz_master', requirement: '5 اختبارات مجتازة' },
  { id: 'subscription_3m', name: 'المتشبع بالروح', description: 'دفع الاشتراك 3 أشهر متتالية', icon: '💝', color: '#EC4899', xpReward: 100, checkKey: 'subscription_3m', requirement: '3 اشتراكات شهرية متتالية' },
  { id: 'top_3_month', name: 'منصة الشرف', description: 'الوصول للمراكز الثلاثة الأولى شهرياً', icon: '🏆', color: '#F5C242', xpReward: 200, checkKey: 'top_3_month', requirement: 'مركز 1-3 في الشهر' },
  { id: 'help_others', name: 'الراعي الأمين', description: 'ساعدت 5 شمامسة في أفإقاد', icon: '🤝', color: '#0EA5E9', xpReward: 150, checkKey: 'help_others', requirement: '5 مهام أفإقاد مكتملة' },
  { id: 'hymns_master', name: 'مرنم الكنيسة', description: 'أتممت 20 حصة ألحان', icon: '🎵', color: '#D946EF', xpReward: 200, checkKey: 'hymns_master', requirement: '20 حصة ألحان' },
  { id: 'level_5', name: 'المرتل الصاعد', description: 'وصلت للمستوى 5', icon: '📈', color: '#8B5CF6', xpReward: 100, checkKey: 'level_5', requirement: 'المستوى 5' },
  { id: 'level_10', name: 'الشماس الكامل', description: 'وصلت للمستوى 10', icon: '✝️', color: '#F59E0B', xpReward: 500, checkKey: 'level_10', requirement: 'المستوى 10' },
  { id: 'birthday_greeted', name: 'القلب الدافئ', description: 'استقبلت تهنئة عيد ميلاد', icon: '🎂', color: '#F43F5E', xpReward: 25, checkKey: 'birthday_greeted', requirement: 'استقبل تهنئة بعيد ميلادك' },
];

// ---------------------------------------------------------------------------
// XP <-> Points — XP is permanent, points_log is the audit log.
// XP = sum of all positive points_log entries.
// ---------------------------------------------------------------------------
export const computeTotalXP = (pointsLog: PointLog[]): number => {
  return pointsLog.reduce((sum, log) => sum + (log.points > 0 ? log.points : 0), 0);
};

export const computeMonthPoints = (pointsLog: PointLog[], monthKey: string): number => {
  return pointsLog
    .filter(l => l.monthKey === monthKey)
    .reduce((sum, log) => sum + (log.points > 0 ? log.points : 0), 0);
};

// ---------------------------------------------------------------------------
// Level computation
// ---------------------------------------------------------------------------
export interface ComputedLevel {
  level: LevelProgression;
  nextLevel: LevelProgression | null;
  currentXP: number;
  xpIntoLevel: number;
  xpForNextLevel: number;
  progressPercent: number;  // 0-100
  rank: 'bronze' | 'silver' | 'gold' | 'platinum' | 'diamond';
}

export const computeLevel = (totalXP: number): ComputedLevel => {
  let currentLevel = LEVEL_PROGRESSION[0];
  let nextLevel: LevelProgression | null = null;
  for (let i = 0; i < LEVEL_PROGRESSION.length; i++) {
    if (totalXP >= LEVEL_PROGRESSION[i].minXp) {
      currentLevel = LEVEL_PROGRESSION[i];
      nextLevel = LEVEL_PROGRESSION[i + 1] || null;
    } else break;
  }

  const xpIntoLevel = totalXP - currentLevel.minXp;
  const xpForNextLevel = nextLevel ? (nextLevel.minXp - currentLevel.minXp) : 0;
  const progressPercent = nextLevel ? Math.min(100, (xpIntoLevel / xpForNextLevel) * 100) : 100;

  const rank: ComputedLevel['rank'] = currentLevel.level <= 3 ? 'bronze'
    : currentLevel.level <= 5 ? 'silver'
    : currentLevel.level <= 7 ? 'gold'
    : currentLevel.level <= 9 ? 'platinum'
    : 'diamond';

  return {
    level: currentLevel,
    nextLevel,
    currentXP: totalXP,
    xpIntoLevel,
    xpForNextLevel,
    progressPercent,
    rank,
  };
};

// Backwards-compat alias (older code calls calculateDeaconLevel)
export const calculateDeaconLevel = (totalXP: number): ComputedLevel => computeLevel(totalXP);

// ---------------------------------------------------------------------------
// Streaks — based on attendance_records dates
// ---------------------------------------------------------------------------
export const computeStreak = (attendanceDates: string[]): { current: number; longest: number } => {
  if (!attendanceDates.length) return { current: 0, longest: 0 };

  const sorted = [...new Set(attendanceDates)].sort();
  // For "current streak" we look at consecutive Sundays (liturgical attendance).
  // Use a 14-day tolerance window since liturgical attendance is weekly.
  const TOLERANCE_DAYS = 14;

  // Current streak (going backwards from the most recent attendance)
  let current = 1;
  for (let i = sorted.length - 1; i > 0; i--) {
    const curr = new Date(sorted[i]).getTime();
    const prev = new Date(sorted[i - 1]).getTime();
    const diffDays = (curr - prev) / (1000 * 60 * 60 * 24);
    if (diffDays <= TOLERANCE_DAYS) current++;
    else break;
  }

  // Longest streak
  let longest = 1;
  let run = 1;
  for (let i = 1; i < sorted.length; i++) {
    const curr = new Date(sorted[i]).getTime();
    const prev = new Date(sorted[i - 1]).getTime();
    const diffDays = (curr - prev) / (1000 * 60 * 60 * 24);
    if (diffDays <= TOLERANCE_DAYS) {
      run++;
      longest = Math.max(longest, run);
    } else {
      run = 1;
    }
  }

  // If the most recent attendance is older than TOLERANCE_DAYS, current streak resets to 0
  const lastAttendance = new Date(sorted[sorted.length - 1]).getTime();
  const now = Date.now();
  const daysSinceLast = (now - lastAttendance) / (1000 * 60 * 60 * 24);
  if (daysSinceLast > TOLERANCE_DAYS) current = 0;

  return { current, longest: Math.max(longest, current) };
};

// ---------------------------------------------------------------------------
// Badges check — given user state, returns unlocked badges
// ---------------------------------------------------------------------------
export interface BadgeCheckContext {
  totalXP: number;
  attendanceCount: number;
  attendanceStreak: number;
  quizPassedCount: number;
  perfectQuizCount: number;
  subscriptionMonthsPaid: number;
  top3Ranks: number;
  afteqadCompleted: number;
  hymnsClasses: number;
  hasBirthdayGreeting: boolean;
}

export const checkUnlockedBadges = (ctx: BadgeCheckContext): Badge[] => {
  const unlocked: Badge[] = [];
  for (const badge of BADGES) {
    let isUnlocked = false;
    switch (badge.checkKey) {
      case 'first_attendance': isUnlocked = ctx.attendanceCount >= 1; break;
      case 'streak_7':        isUnlocked = ctx.attendanceStreak >= 7; break;
      case 'streak_30':       isUnlocked = ctx.attendanceStreak >= 30; break;
      case 'perfect_quiz':    isUnlocked = ctx.perfectQuizCount >= 1; break;
      case 'quiz_master':     isUnlocked = ctx.quizPassedCount >= 5; break;
      case 'subscription_3m': isUnlocked = ctx.subscriptionMonthsPaid >= 3; break;
      case 'top_3_month':      isUnlocked = ctx.top3Ranks >= 1; break;
      case 'help_others':     isUnlocked = ctx.afteqadCompleted >= 5; break;
      case 'hymns_master':    isUnlocked = ctx.hymnsClasses >= 20; break;
      case 'level_5':         isUnlocked = ctx.totalXP >= 1000; break;
      case 'level_10':        isUnlocked = ctx.totalXP >= 5500; break;
      case 'birthday_greeted': isUnlocked = ctx.hasBirthdayGreeting; break;
    }
    if (isUnlocked) unlocked.push(badge);
  }
  return unlocked;
};

// ---------------------------------------------------------------------------
// Rank title helpers
// ---------------------------------------------------------------------------
export const getRankInfo = (rank: ComputedLevel['rank']) => {
  switch (rank) {
    case 'bronze':   return { name: 'برونزي', color: '#CD7F32', glow: 'rgba(205, 127, 50, 0.4)' };
    case 'silver':   return { name: 'فضي',    color: '#C0C0C0', glow: 'rgba(192, 192, 192, 0.4)' };
    case 'gold':     return { name: 'ذهبي',   color: '#FFD700', glow: 'rgba(255, 215, 0, 0.4)' };
    case 'platinum': return { name: 'بلاتيني', color: '#E5E4E2', glow: 'rgba(229, 228, 226, 0.5)' };
    case 'diamond': return { name: 'ماسي',    color: '#B9F2FF', glow: 'rgba(185, 242, 255, 0.5)' };
  }
};

// ---------------------------------------------------------------------------
// Confetti utility — fires N confetti pieces for celebrations
// ---------------------------------------------------------------------------
export const fireConfetti = (count = 50, durationMs = 4000) => {
  if (typeof document === 'undefined') return;
  const colors = ['#F5C242', '#8B5CF6', '#10B981', '#F43F5E', '#0EA5E9', '#FFD700'];
  const container = document.body;
  for (let i = 0; i < count; i++) {
    const piece = document.createElement('div');
    piece.className = 'confetti-piece';
    piece.style.left = Math.random() * 100 + 'vw';
    piece.style.background = colors[Math.floor(Math.random() * colors.length)];
    piece.style.animationDuration = (durationMs / 1000 * (0.6 + Math.random() * 0.4)) + 's';
    piece.style.animationDelay = (Math.random() * 0.5) + 's';
    piece.style.transform = `rotate(${Math.random() * 360}deg)`;
    if (Math.random() > 0.5) piece.style.borderRadius = '50%';
    container.appendChild(piece);
    setTimeout(() => piece.remove(), durationMs + 600);
  }
};

// ---------------------------------------------------------------------------
// Animated counter helper — increment from `from` to `to` over `durationMs`
// ---------------------------------------------------------------------------
export const animateNumber = (
  from: number,
  to: number,
  durationMs: number,
  onUpdate: (value: number) => void
) => {
  const start = performance.now();
  const tick = (now: number) => {
    const elapsed = now - start;
    const t = Math.min(1, elapsed / durationMs);
    // ease-out cubic
    const eased = 1 - Math.pow(1 - t, 3);
    const value = Math.round(from + (to - from) * eased);
    onUpdate(value);
    if (t < 1) requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
};

// ---------------------------------------------------------------------------
// Backwards-compat: existing dashboards use DEFAULT_LEVELS + UserLevel[]
// ---------------------------------------------------------------------------
import { DEFAULT_LEVELS } from '../utils/levels';
export { DEFAULT_LEVELS };

// Re-export computeLevelInfo alias (some code references this name)
export const computeLevelInfo = computeLevel;

export interface ComputedLevelInfo {
  level: number;
  title: string;
  minXp: number;
  badgeColor: string;
  icon: string;
  description?: string;
  nextLevelXp?: number;
  progressPercent: number;
}
