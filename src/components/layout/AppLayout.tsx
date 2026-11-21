// ============================================================================
// AppLayout — Premium shell (v2.0)
// ----------------------------------------------------------------------------
// Desktop : fixed left sidebar (260px) + sticky top bar + animated Outlet
// Mobile  : sticky compact header + main content + bottom nav + slide-up sheet
// Theme   : dark cosmic design system (see src/index.css)
// ============================================================================

import { Outlet, useNavigate, useLocation } from 'react-router-dom';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import { GroupSwitcher } from '../GroupSwitcher';
import { PushNotificationBanner } from '../notifications/PushNotificationBanner';
import { useState, useEffect } from 'react';
import { collection, query, where, onSnapshot } from 'firebase/firestore';
import { db } from '../../lib/firebase';
import {
  Home, User, Bell, LogOut, Shield, UserCheck, Trophy, BookOpen, FileQuestion,
  Settings, Menu, X, ChevronDown, Sparkles, Layers, Crown, Users as UsersIcon,
  Search, type LucideIcon,
} from 'lucide-react';
import clsx from 'clsx';
import type { Role } from '../../types';

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------
interface NavItem {
  label: string;
  icon: LucideIcon;
  path: string;
  badge?: number;
}

interface AdminSubItem {
  label: string;
  icon: LucideIcon;
  path: string;
}

// ---------------------------------------------------------------------------
// Role presentation
// ---------------------------------------------------------------------------
const ROLE_LABELS: Record<Role, string> = {
  admin: 'مدير النظام',
  chorus_admin: 'أدمن الخورس',
  assistant: 'خادم',
  deacon: 'شماس',
  parent: 'ولي أمر',
};

const ROLE_BADGE_CLASS: Record<Role, string> = {
  admin: 'badge-glow badge-gold',
  chorus_admin: 'badge-glow',
  assistant: 'badge-glow badge-emerald',
  deacon: 'badge-glow badge-sky',
  parent: 'badge-glow badge-rose',
};

const ROLE_AVATAR_GRADIENT: Record<Role, string> = {
  admin: 'from-amber-400 to-yellow-600',
  chorus_admin: 'from-purple-500 to-violet-700',
  assistant: 'from-emerald-400 to-green-600',
  deacon: 'from-sky-400 to-blue-600',
  parent: 'from-rose-400 to-pink-600',
};

// ---------------------------------------------------------------------------
// Admin sub-section (collapsible)
// ---------------------------------------------------------------------------
const ADMIN_SUB_ITEMS: AdminSubItem[] = [
  { label: 'المجاميع', icon: Layers, path: '/admin/groups' },
  { label: 'المسابقات', icon: Trophy, path: '/admin/competitions' },
  { label: 'الشمامسة', icon: UsersIcon, path: '/admin/users' },
  { label: 'الفرق', icon: UsersIcon, path: '/admin/teams' },
  { label: 'المناطق', icon: Layers, path: '/admin/areas' },
  { label: 'الأنشطة', icon: Sparkles, path: '/admin/activities' },
  { label: 'المستويات', icon: Crown, path: '/admin/levels' },
  { label: 'النقاط', icon: Trophy, path: '/admin/points' },
  { label: 'الطلبات', icon: FileQuestion, path: '/admin/requests' },
  { label: 'الاشتراكات', icon: BookOpen, path: '/admin/subscriptions' },
  { label: 'الإشعارات', icon: Bell, path: '/admin/notifications' },
  { label: 'أفإقاد', icon: Settings, path: '/admin/afetqad' },
  { label: 'قاعة الشرف', icon: Crown, path: '/admin/hall-of-fame' },
  { label: 'التقارير', icon: FileQuestion, path: '/admin/reports' },
];

const ADMIN_TOP_PATHS = ['/admin/attendance', '/admin/chorus'];

// ---------------------------------------------------------------------------
// Route -> human title
// ---------------------------------------------------------------------------
const PAGE_TITLES: Record<string, string> = {
  '/': 'الرئيسية',
  '/notifications': 'الإشعارات',
  '/profile': 'حسابي',
  '/study': 'المواد الدراسية',
  '/quizzes': 'الاختبارات',
  '/admin/attendance': 'الحضور السريع',
  '/admin/chorus': 'إدارة الخورس',
  '/admin/groups': 'المجاميع',
  '/admin/competitions': 'المسابقات',
  '/admin/users': 'الشمامسة',
  '/admin/teams': 'الفرق',
  '/admin/areas': 'المناطق',
  '/admin/activities': 'الأنشطة',
  '/admin/levels': 'المستويات',
  '/admin/points': 'النقاط',
  '/admin/requests': 'الطلبات',
  '/admin/subscriptions': 'الاشتراكات',
  '/admin/notifications': 'الإشعارات',
  '/admin/afetqad': 'أفإقاد',
  '/admin/hall-of-fame': 'قاعة الشرف',
  '/admin/reports': 'التقارير',
  '/admin': 'لوحة الإدارة',
};

const SIDEBAR_WIDTH = 'md:ml-[260px]';

// ============================================================================
// Component
// ============================================================================
export const AppLayout = () => {
  const { userData, logout } = useAuth();
  const { activeGroup } = useGroup();
  const navigate = useNavigate();
  const location = useLocation();

  const [unreadCount, setUnreadCount] = useState(0);
  const [mobileSheetOpen, setMobileSheetOpen] = useState(false);
  const [adminSectionOpen, setAdminSectionOpen] = useState<boolean>(
    () => location.pathname.startsWith('/admin') &&
      !ADMIN_TOP_PATHS.includes(location.pathname),
  );

  // ----- Unread notifications counter (live) -----
  useEffect(() => {
    if (!userData?.id) return;
    const q = query(
      collection(db, 'notifications_inbox'),
      where('userId', '==', userData.id),
      where('read', '==', false),
    );
    const unsub = onSnapshot(q, (snapshot) => setUnreadCount(snapshot.size));
    return () => unsub();
  }, [userData?.id]);

  // ----- Close mobile sheet + sync admin section on route change -----
  useEffect(() => {
    setMobileSheetOpen(false);
    if (location.pathname.startsWith('/admin') && !ADMIN_TOP_PATHS.includes(location.pathname)) {
      setAdminSectionOpen(true);
    }
  }, [location.pathname]);

  const handleLogout = async () => {
    await logout();
    navigate('/login');
  };

  // ----- Role helpers -----
  const role: Role = userData?.role ?? 'deacon';
  const isAdminLike = role === 'admin' || role === 'chorus_admin' || role === 'assistant';
  const isDeaconLike = role === 'deacon' || role === 'parent';

  // ----- Main nav items (role-aware) -----
  const mainNavItems: NavItem[] = [
    { label: 'الرئيسية', icon: Home, path: '/' },
    ...(isDeaconLike
      ? [
          { label: 'المواد الدراسية', icon: BookOpen, path: '/study' } as NavItem,
          { label: 'الاختبارات', icon: FileQuestion, path: '/quizzes' } as NavItem,
        ]
      : []),
    ...(isAdminLike
      ? [
          { label: 'الحضور السريع', icon: UserCheck, path: '/admin/attendance' } as NavItem,
          { label: 'إدارة الخورس', icon: Shield, path: '/admin/chorus' } as NavItem,
        ]
      : []),
    { label: 'الإشعارات', icon: Bell, path: '/notifications', badge: unreadCount },
    { label: 'حسابي', icon: User, path: '/profile' },
  ];

  // ----- Active-state helpers -----
  const isItemActive = (item: NavItem) => {
    if (item.path === '/') return location.pathname === '/';
    if (ADMIN_TOP_PATHS.includes(item.path)) return location.pathname === item.path;
    return location.pathname === item.path;
  };

  const isAnyAdminSubActive = () =>
    ADMIN_SUB_ITEMS.some((s) => location.pathname === s.path);

  const pageTitle = PAGE_TITLES[location.pathname] ?? 'لوحة التحكم';

  // ----- Avatar (photo or initials) -----
  const renderAvatar = (sizeClass: string) => {
    if (userData?.photoUrl) {
      return (
        <img
          src={userData.photoUrl}
          alt={userData.fullName}
          className={clsx('rounded-full object-cover ring-2 ring-purple-400/30', sizeClass)}
        />
      );
    }
    return (
      <div
        className={clsx(
          'rounded-full flex items-center justify-center font-black text-white bg-gradient-to-br shadow-md',
          ROLE_AVATAR_GRADIENT[role],
          sizeClass,
        )}
      >
        {userData?.fullName?.charAt(0) || 'ش'}
      </div>
    );
  };

  // ----- Reusable nav button (sidebar + mobile sheet) -----
  const renderNavButton = (item: NavItem, idx: number) => {
    const isActive = isItemActive(item);
    const Icon = item.icon;
    const stagger = `stagger-${Math.min(idx + 1, 6)}`;
    return (
      <button
        key={item.path}
        type="button"
        onClick={() => navigate(item.path)}
        aria-current={isActive ? 'page' : undefined}
        className={clsx(
          'group relative w-full flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-sm font-bold transition-all select-none animate-fade-in-up',
          stagger,
          isActive
            ? 'text-white shadow-[0_4px_14px_rgba(139,92,246,0.35)]'
            : 'text-slate-300 hover:text-white hover:bg-white/5 hover:translate-x-1',
        )}
        style={isActive ? { background: 'var(--gradient-purple)' } : undefined}
      >
        {isActive && (
          <span
            className="absolute -start-3 top-1/2 -translate-y-1/2 w-1.5 h-8 rounded-e-full"
            style={{ background: 'var(--gradient-gold)' }}
          />
        )}
        <Icon className={clsx('w-5 h-5 shrink-0', isActive && 'animate-pulse-glow')} />
        <span className="truncate">{item.label}</span>
        {item.badge && item.badge > 0 ? (
          <span className="ms-auto bg-rose-500 text-white text-[10px] font-black px-1.5 py-0.5 rounded-full min-w-[20px] text-center shadow-sm">
            {item.badge > 9 ? '9+' : item.badge}
          </span>
        ) : null}
      </button>
    );
  };

  // ----- Admin collapsible section (sidebar + mobile sheet) -----
  const renderAdminSection = (staggerClass: string) => (
    <div className={clsx('pt-2', staggerClass)}>
      <button
        type="button"
        onClick={() => setAdminSectionOpen((o) => !o)}
        aria-expanded={adminSectionOpen}
        className={clsx(
          'w-full flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-sm font-bold transition-all',
          adminSectionOpen || isAnyAdminSubActive()
            ? 'text-amber-300 bg-amber-400/10'
            : 'text-slate-300 hover:text-white hover:bg-white/5',
        )}
      >
        <Shield className="w-5 h-5 shrink-0" />
        <span>لوحة الإدارة</span>
        <ChevronDown
          className={clsx('w-4 h-4 ms-auto transition-transform', adminSectionOpen && 'rotate-180')}
        />
      </button>
      {adminSectionOpen && (
        <div className="mt-1 space-y-0.5 animate-fade-in">
          {ADMIN_SUB_ITEMS.map((sub) => {
            const active = location.pathname === sub.path;
            const SubIcon = sub.icon;
            return (
              <button
                key={sub.path}
                type="button"
                onClick={() => navigate(sub.path)}
                aria-current={active ? 'page' : undefined}
                className={clsx(
                  'w-full flex items-center gap-2.5 ps-9 pe-3.5 py-2 rounded-lg text-xs font-bold transition-all select-none',
                  active
                    ? 'text-amber-300 bg-amber-400/10'
                    : 'text-slate-400 hover:text-white hover:bg-white/5',
                )}
              >
                <SubIcon className="w-4 h-4 shrink-0" />
                <span className="truncate">{sub.label}</span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );

  // ----- Mobile bottom-nav 5-item set -----
  const mobileBottomItems: NavItem[] = [
    { label: 'الرئيسية', icon: Home, path: '/' },
    { label: 'الإشعارات', icon: Bell, path: '/notifications', badge: unreadCount },
    ...(isDeaconLike
      ? [{ label: 'الاختبارات', icon: FileQuestion, path: '/quizzes' } as NavItem]
      : []),
    ...(isAdminLike
      ? [{ label: 'الحضور', icon: UserCheck, path: '/admin/attendance' } as NavItem]
      : []),
    { label: 'حسابي', icon: User, path: '/profile' },
  ];

  // ===========================================================================
  return (
    <div className="min-h-screen text-slate-100">
      {/* =====================================================================
          DESKTOP SIDEBAR (md+)
          ===================================================================== */}
      <aside className="hidden md:flex fixed inset-y-0 start-0 w-[260px] flex-col glass border-s border-white/10 z-40">
        {/* Brand */}
        <div className="px-5 pt-6 pb-4 flex items-center gap-3 animate-fade-in">
          <div
            className="relative w-11 h-11 rounded-full flex items-center justify-center text-xl shrink-0 animate-pulse-glow"
            style={{ background: 'var(--gradient-gold)' }}
          >
            <span aria-hidden>🕊️</span>
          </div>
          <div className="min-w-0">
            <h1 className="text-base font-black text-gradient-gold leading-tight truncate">
              تطبيق الشمامسة
            </h1>
            <p className="text-[10px] text-slate-400 font-medium">خدمة الكنيسة الرقمية</p>
          </div>
        </div>

        {/* Profile card */}
        <div className="mx-4 mb-3 glass-soft rounded-2xl p-3.5 animate-fade-in-up stagger-1">
          <div className="flex items-center gap-3">
            {renderAvatar('w-12 h-12 text-base')}
            <div className="min-w-0 flex-1">
              <p className="text-sm font-extrabold truncate">{userData?.fullName || 'مستخدم'}</p>
              <p className="text-[11px] text-slate-400 font-mono truncate" dir="ltr">
                @{userData?.username || 'user'}
              </p>
            </div>
          </div>
          <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
            <span className={clsx('badge-glow !text-[10px] !py-0.5', ROLE_BADGE_CLASS[role])}>
              {ROLE_LABELS[role]}
            </span>
            {activeGroup && (
              <span
                className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-bold text-white shadow-sm"
                style={{ backgroundColor: activeGroup.color || '#8B5CF6' }}
                title={`المجموعة: ${activeGroup.name}`}
              >
                <span className="w-1.5 h-1.5 rounded-full bg-white/80" />
                <span className="max-w-[80px] truncate">{activeGroup.name}</span>
              </span>
            )}
          </div>
        </div>

        {/* Group switcher (renders null for non-admin roles) */}
        <div className="mx-4 mb-3 animate-fade-in-up stagger-2">
          <GroupSwitcher />
        </div>

        {/* Navigation */}
        <nav className="flex-1 overflow-y-auto no-scrollbar px-3 py-1 space-y-1">
          {mainNavItems.map((item, idx) => renderNavButton(item, idx))}
          {isAdminLike && renderAdminSection('animate-fade-in-up stagger-5')}
        </nav>

        {/* Logout + version */}
        <div className="p-4 border-t border-white/5 animate-fade-in-up stagger-6">
          <button
            type="button"
            onClick={handleLogout}
            className="btn-glow w-full flex items-center justify-center gap-2 !py-2.5"
            style={{ background: 'var(--gradient-rose)' }}
          >
            <LogOut className="w-4 h-4" />
            <span className="text-sm">تسجيل الخروج</span>
          </button>
          <p className="text-center text-[10px] text-slate-500 mt-2.5 font-mono" dir="ltr">
            v2.0 · premium
          </p>
        </div>
      </aside>

      {/* =====================================================================
          MAIN WRAPPER (offset for desktop sidebar)
          ===================================================================== */}
      <div className={clsx('flex flex-col min-h-screen', SIDEBAR_WIDTH)}>
        {/* ------------------------- DESKTOP TOP BAR ------------------------- */}
        <header className="hidden md:flex sticky-blur sticky top-0 z-30 border-b border-white/5 px-5 py-3 items-center gap-4">
          <div className="min-w-0 flex-1">
            <h2 className="text-lg font-black text-gradient-gold leading-tight truncate">
              {pageTitle}
            </h2>
            <p className="text-[11px] text-slate-400 font-medium">
              أهلاً، {userData?.fullName?.split(' ')[0] || 'شماس'} 👋
            </p>
          </div>

          {/* Cosmetic search */}
          <div className="relative w-72 max-w-[40vw]">
            <Search className="w-4 h-4 text-slate-400 absolute top-1/2 -translate-y-1/2 start-3 pointer-events-none" />
            <input
              type="text"
              placeholder="ابحث في التطبيق..."
              className="input-premium !py-2 !ps-9 text-sm"
              aria-label="بحث"
            />
          </div>

          {/* Quick bell shortcut */}
          <button
            type="button"
            onClick={() => navigate('/notifications')}
            className="relative p-2.5 rounded-xl glass-soft text-slate-300 hover:text-white transition-all hover:scale-105"
            aria-label="الإشعارات"
          >
            <Bell className="w-5 h-5" />
            {unreadCount > 0 && (
              <span className="absolute -top-1 -end-1 bg-rose-500 text-white text-[10px] font-black px-1.5 py-0.5 rounded-full min-w-[18px] text-center shadow-sm">
                {unreadCount > 9 ? '9+' : unreadCount}
              </span>
            )}
          </button>
        </header>

        {/* ------------------------- MOBILE TOP BAR ------------------------- */}
        <header className="md:hidden sticky-blur sticky top-0 z-30 border-b border-white/5 safe-top">
          <div className="px-3 py-2.5 flex items-center gap-2">
            {renderAvatar('w-9 h-9 text-sm')}

            <div className="min-w-0 flex-1">
              <p className="text-xs font-extrabold truncate leading-tight">
                {userData?.fullName || 'مستخدم'}
              </p>
              <div className="flex items-center gap-1 mt-0.5">
                <span className={clsx('badge-glow !text-[9px] !py-0 !px-1.5', ROLE_BADGE_CLASS[role])}>
                  {ROLE_LABELS[role]}
                </span>
                {activeGroup && (
                  <span
                    className="inline-flex items-center text-[9px] font-bold text-white px-1.5 py-0 rounded-full max-w-[70px] truncate"
                    style={{ backgroundColor: activeGroup.color || '#8B5CF6' }}
                    title={`المجموعة: ${activeGroup.name}`}
                  >
                    {activeGroup.name}
                  </span>
                )}
              </div>
            </div>

            {/* Compact group switcher (admin / assistant) */}
            <GroupSwitcher />

            {/* Bell */}
            <button
              type="button"
              onClick={() => navigate('/notifications')}
              className="relative p-2 rounded-xl text-slate-300 hover:text-white hover:bg-white/5 transition-all"
              aria-label="الإشعارات"
            >
              <Bell className="w-5 h-5" />
              {unreadCount > 0 && (
                <span className="absolute -top-0.5 -end-0.5 bg-rose-500 text-white text-[9px] font-black px-1.5 py-0 rounded-full min-w-[16px] text-center shadow-sm">
                  {unreadCount > 9 ? '9+' : unreadCount}
                </span>
              )}
            </button>

            {/* Logout */}
            <button
              type="button"
              onClick={handleLogout}
              className="p-2 rounded-xl text-slate-300 hover:text-rose-300 hover:bg-rose-500/10 transition-all"
              aria-label="تسجيل الخروج"
            >
              <LogOut className="w-5 h-5" />
            </button>
          </div>
        </header>

        {/* ------------------------- MAIN CONTENT ------------------------- */}
        <main className="flex-1 p-4 sm:p-6 pb-28 md:pb-8 max-w-7xl w-full mx-auto">
          <PushNotificationBanner />
          <div key={location.pathname} className="animate-fade-in">
            <Outlet />
          </div>
        </main>
      </div>

      {/* =====================================================================
          MOBILE BOTTOM NAV (md:hidden)
          ===================================================================== */}
      <nav
        className="md:hidden fixed bottom-0 inset-x-0 z-40 glass border-t border-white/10 safe-bottom"
        aria-label="التنقل السفلي"
      >
        <div className="flex items-center justify-around px-1 py-1.5">
          {mobileBottomItems.map((item) => {
            const isActive = isItemActive(item);
            const Icon = item.icon;
            return (
              <button
                key={item.path}
                type="button"
                onClick={() => navigate(item.path)}
                aria-current={isActive ? 'page' : undefined}
                className={clsx(
                  'relative flex flex-col items-center justify-center min-w-[54px] py-1.5 px-1 rounded-2xl transition-all',
                  isActive ? 'text-purple-300' : 'text-slate-400 hover:text-white',
                )}
              >
                <div className="relative">
                  <Icon className={clsx('w-5 h-5 transition-transform', isActive && 'scale-110')} />
                  {isActive && (
                    <span
                      className="absolute -inset-1.5 rounded-full -z-10 animate-ring-pulse opacity-60"
                      aria-hidden
                    />
                  )}
                  {item.badge && item.badge > 0 ? (
                    <span className="absolute -top-1.5 -end-2 bg-rose-500 text-white text-[9px] font-black px-1.5 py-0 rounded-full min-w-[16px] text-center shadow-sm">
                      {item.badge > 9 ? '9+' : item.badge}
                    </span>
                  ) : null}
                </div>
                <span className="text-[10px] leading-none mt-1 font-bold">{item.label}</span>
              </button>
            );
          })}

          {/* المزيد (More) */}
          <button
            type="button"
            onClick={() => setMobileSheetOpen(true)}
            className="flex flex-col items-center justify-center min-w-[54px] py-1.5 px-1 rounded-2xl text-slate-400 hover:text-white transition-all"
            aria-label="المزيد"
          >
            <div className="relative">
              <Menu className="w-5 h-5" />
            </div>
            <span className="text-[10px] leading-none mt-1 font-bold">المزيد</span>
          </button>
        </div>
      </nav>

      {/* =====================================================================
          MOBILE MORE SHEET (slide-up)
          ===================================================================== */}
      <div
        className={clsx(
          'md:hidden fixed inset-0 z-50 transition-all duration-300',
          mobileSheetOpen ? 'opacity-100 pointer-events-auto' : 'opacity-0 pointer-events-none',
        )}
        aria-hidden={!mobileSheetOpen}
      >
        {/* Backdrop */}
        <div
          className="absolute inset-0 bg-black/60 backdrop-blur-sm"
          onClick={() => setMobileSheetOpen(false)}
        />

        {/* Sheet */}
        <div
          className={clsx(
            'absolute bottom-0 inset-x-0 glass rounded-t-3xl border-t border-white/10 p-4 pb-8 max-h-[80vh] overflow-y-auto no-scrollbar safe-bottom transition-transform duration-300',
            mobileSheetOpen ? 'translate-y-0' : 'translate-y-full',
          )}
        >
          {/* Drag handle */}
          <div className="mx-auto w-12 h-1.5 rounded-full bg-white/15 mb-4" />

          {/* Sheet header */}
          <div className="flex items-center justify-between mb-4">
            <div className="flex items-center gap-3">
              {renderAvatar('w-10 h-10 text-sm')}
              <div className="min-w-0">
                <p className="text-sm font-extrabold truncate">{userData?.fullName || 'مستخدم'}</p>
                <span className={clsx('badge-glow !text-[10px] !py-0.5', ROLE_BADGE_CLASS[role])}>
                  {ROLE_LABELS[role]}
                </span>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setMobileSheetOpen(false)}
              className="p-2 rounded-xl text-slate-300 hover:text-white hover:bg-white/5 transition-all"
              aria-label="إغلاق"
            >
              <X className="w-5 h-5" />
            </button>
          </div>

          {/* Full nav menu (same as sidebar) */}
          <nav className="space-y-1">
            {mainNavItems.map((item, idx) => renderNavButton(item, idx))}
            {isAdminLike && renderAdminSection('animate-fade-in-up stagger-5')}
          </nav>

          {/* Sheet logout */}
          <button
            type="button"
            onClick={handleLogout}
            className="btn-glow w-full flex items-center justify-center gap-2 !py-2.5 mt-5"
            style={{ background: 'var(--gradient-rose)' }}
          >
            <LogOut className="w-4 h-4" />
            <span className="text-sm">تسجيل الخروج</span>
          </button>
          <p className="text-center text-[10px] text-slate-500 mt-3 font-mono" dir="ltr">
            v2.0 · premium
          </p>
        </div>
      </div>
    </div>
  );
};
