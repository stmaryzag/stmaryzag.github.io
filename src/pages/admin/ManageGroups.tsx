// ============================================================================
// ManageGroups — Admin page for the multi-group (multi-khors) subsystem.
//
// Premium dark-cosmic redesign. Lets the admin:
//   1. Create / edit / delete groups (خورس) from BOTH `groups` and
//      `chorus_groups` collections (merged into one visual list).
//      - "legacy" group → stored in `groups`
//      - "chorus_group" → stored in `chorus_groups` with code, order, color,
//        icon, adminIds, servantIds (oppo-style).
//   2. Premium card UI (.card-premium / .btn-glow .btn-gold / .input-premium /
//      .badge-glow variants) with staggered fade-in-up entrance animations.
//   3. See member counts per group (refreshable — queries users by groupId).
//   4. Trigger a legacy-data migration that backfills `groupId` on every
//      legacy collection for the chosen group via backfillGroupOnCollection.
//   5. Set any group as the active one (switchGroup from GroupContext) and
//      visually highlight the currently active group card.
//   6. Bootstrap the default choruses (الخورس 11 / 12 / 13) via
//      initDefaultChoruses() in one click.
//   7. Manage which groups each admin/assistant/chorus_admin can manage —
//      stored as `adminOfGroupIds: string[]` on the user doc.
// ============================================================================

import React, { useState, useEffect, useCallback, useMemo, useRef } from 'react';
import {
  collection, onSnapshot, doc, updateDoc, deleteDoc,
  getDocs, query, where, setDoc,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import { backfillGroupOnCollection } from '../../lib/groups';
import { initDefaultChoruses, DEFAULT_CHORUS_GROUPS } from '../../lib/chorusHelper';
import { ChorusGroup, UserData } from '../../types';
import {
  Layers, Plus, Trash2, Loader2, Edit3, Check, Users,
  Settings, Database, Shield, ChevronDown, Sparkles, X,
  RefreshCw, AlertCircle, CheckCircle2, Crown, Music2, Wand2,
} from 'lucide-react';

// Collections that should be backfilled with `groupId` for legacy records.
const MIGRATION_COLLECTIONS: string[] = [
  'users',
  'teams',
  'areas',
  'activity_types',
  'levels',
  'subscriptions',
  'attendance_records',
  'points_log',
  'recurring_notifications',
  'afetqad_assignments',
  'study_materials',
  'quizzes',
];

// A group augmented with the Firestore collection it lives in.
type GroupWithCollection = ChorusGroup & { __collection: 'groups' | 'chorus_groups' };

interface MigrationResult {
  collectionName: string;
  backfilled: number;
  status: 'pending' | 'running' | 'done' | 'error';
}

interface MigrationState {
  running: boolean;
  results: MigrationResult[];
  expanded: boolean;
}

// Default hex palette offered in the color picker.
const COLOR_PALETTE: string[] = [
  '#3B82F6', '#8B5CF6', '#EC4899', '#F59E0B',
  '#10B981', '#06B6D4', '#F43F5E', '#6366F1',
  '#F5C242', '#84CC16',
];

// Quick emoji set for chorus icons.
const ICON_CHOICES: string[] = [
  '🕊️', '⛪', '🎵', '🕯️', '📖', '✨',
  '🎼', '🎺', '🪶', '🌟', '🛐', '🙏',
];

// ---------------------------------------------------------------------------

export const ManageGroups = () => {
  const { activeGroupId, switchGroup } = useGroup();

  // Merged list (groups + chorus_groups), each tagged with its source collection.
  const [groups, setGroups] = useState<GroupWithCollection[]>([]);
  // All admins / assistants / chorus_admins (for permission management).
  const [admins, setAdmins] = useState<UserData[]>([]);
  // Chorus admins (role === chorus_admin) for the multi-select in form.
  const [chorusAdmins, setChorusAdmins] = useState<UserData[]>([]);
  // Servants (role === assistant) for the multi-select in form.
  const [servants, setServants] = useState<UserData[]>([]);

  // Form state
  const [showForm, setShowForm] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingCollection, setEditingCollection] = useState<'groups' | 'chorus_groups' | null>(null);
  const [formType, setFormType] = useState<'group' | 'chorus_group'>('chorus_group');

  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [color, setColor] = useState('#8B5CF6');
  const [icon, setIcon] = useState('🕊️');
  const [active, setActive] = useState(true);
  const [code, setCode] = useState('');
  const [order, setOrder] = useState<number | ''>('');
  const [adminIds, setAdminIds] = useState<string[]>([]);
  const [servantIds, setServantIds] = useState<string[]>([]);
  const [monthlySubscriptionAmount, setMonthlySubscriptionAmount] = useState('30');
  const [subscriptionPoints, setSubscriptionPoints] = useState('300');
  const [afteqadCallPoints, setAfteqadCallPoints] = useState('50');
  const [enableInterGroupCompetitions, setEnableInterGroupCompetitions] = useState(true);

  const [saving, setSaving] = useState(false);
  const [bootstrapping, setBootstrapping] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  // Member counts per group (refreshable on demand)
  const [memberCounts, setMemberCounts] = useState<Record<string, number>>({});
  const [refreshingCounts, setRefreshingCounts] = useState(false);

  // Per-group migration state, keyed by `${collection}:${groupId}`
  const [migrationState, setMigrationState] = useState<Record<string, MigrationState>>({});

  // Expanded card (for showing migration results / settings inline)
  const [expandedCardKey, setExpandedCardKey] = useState<string | null>(null);

  // -------------------------------------------------------------------
  // Live subscriptions — merge `groups` + `chorus_groups`
  // -------------------------------------------------------------------
  useEffect(() => {
    const unsub1 = onSnapshot(collection(db, 'groups'), (snap) => {
      const list: GroupWithCollection[] = snap.docs.map((d) => ({
        id: d.id,
        __collection: 'groups' as const,
        ...(d.data() as Omit<ChorusGroup, 'id'>),
      }));
      setGroups((prev) => mergeGroups(keepChorus(prev), list));
    });
    const unsub2 = onSnapshot(collection(db, 'chorus_groups'), (snap) => {
      const list: GroupWithCollection[] = snap.docs.map((d) => ({
        id: d.id,
        __collection: 'chorus_groups' as const,
        ...(d.data() as Omit<ChorusGroup, 'id'>),
      }));
      setGroups((prev) => mergeGroups(keepLegacy(prev), list));
    });
    return () => {
      unsub1();
      unsub2();
    };
  }, []);

  // Merge helper: replace collection's slice, dedupe by id (the
  // chorus_groups copy wins — it is the richer definition and shares the
  // same id as its mirror in `groups`), then re-sort.
  const mergeGroups = (
    keep: GroupWithCollection[],
    incoming: GroupWithCollection[],
  ): GroupWithCollection[] => {
    let merged = [...keep, ...incoming];
    const chorusIds = new Set(merged.filter(g => g.__collection === 'chorus_groups').map(g => g.id));
    merged = merged.filter(g => g.__collection === 'chorus_groups' || !chorusIds.has(g.id));
    merged.sort((a, b) => {
      // chorus_groups first (by order), then legacy groups by name.
      if (a.__collection === 'chorus_groups' && b.__collection !== 'chorus_groups') return -1;
      if (a.__collection !== 'chorus_groups' && b.__collection === 'chorus_groups') return 1;
      if (a.__collection === 'chorus_groups' && b.__collection === 'chorus_groups') {
        return (a.order ?? 999) - (b.order ?? 999);
      }
      return (a.name || '').localeCompare(b.name || '', 'ar');
    });
    return merged;
  };
  const keepChorus = (list: GroupWithCollection[]): GroupWithCollection[] =>
    list.filter((g) => g.__collection === 'chorus_groups');
  const keepLegacy = (list: GroupWithCollection[]): GroupWithCollection[] =>
    list.filter((g) => g.__collection === 'groups');

  // -------------------------------------------------------------------
  // Admin / servant / chorus_admin subscriptions
  // -------------------------------------------------------------------
  useEffect(() => {
    const q = query(
      collection(db, 'users'),
      where('role', 'in', ['admin', 'assistant', 'chorus_admin']),
    );
    const unsub = onSnapshot(q, (snap) => {
      const list: UserData[] = snap.docs.map((d) => ({
        id: d.id,
        ...(d.data() as Omit<UserData, 'id'>),
      }));
      list.sort((a, b) => (a.fullName || '').localeCompare(b.fullName || '', 'ar'));
      setAdmins(list);
      setChorusAdmins(list.filter((u) => u.role === 'chorus_admin'));
      setServants(list.filter((u) => u.role === 'assistant'));
    });
    return () => unsub();
  }, []);

  // -------------------------------------------------------------------
  // Member counts (initial fetch + on-demand refresh).
  // Counts users where groupId === group.id (so admins can see how many
  // deacons are currently assigned to each chorus).
  // -------------------------------------------------------------------
  const refreshMemberCounts = useCallback(async () => {
    setRefreshingCounts(true);
    try {
      const snap = await getDocs(collection(db, 'users'));
      const counts: Record<string, number> = {};
      snap.forEach((d) => {
        const data = d.data() as UserData;
        const gid = data.groupId || 'main';
        counts[gid] = (counts[gid] || 0) + 1;
      });
      setMemberCounts(counts);
    } catch (err) {
      console.error('refreshMemberCounts failed', err);
    } finally {
      setRefreshingCounts(false);
    }
  }, []);

  useEffect(() => {
    refreshMemberCounts();
  }, [refreshMemberCounts]);

  // -------------------------------------------------------------------
  // Helpers
  // -------------------------------------------------------------------
  const nextChorusOrder = (): number => {
    const orders = groups
      .filter((g) => g.__collection === 'chorus_groups' && typeof g.order === 'number')
      .map((g) => g.order as number);
    const max = orders.length ? Math.max(...orders) : 8;
    return max + 1;
  };

  const suggestCode = (orderNum: number): string => `chorus_${orderNum}`;

  const resetForm = () => {
    setEditingId(null);
    setEditingCollection(null);
    setFormType('chorus_group');
    setName('');
    setDescription('');
    setColor('#8B5CF6');
    setIcon('🕊️');
    setActive(true);
    setCode('');
    setOrder('');
    setAdminIds([]);
    setServantIds([]);
    setMonthlySubscriptionAmount('30');
    setSubscriptionPoints('300');
    setAfteqadCallPoints('50');
    setEnableInterGroupCompetitions(true);
    setShowForm(false);
  };

  const handleEdit = (g: GroupWithCollection) => {
    setEditingId(g.id);
    setEditingCollection(g.__collection);
    setFormType(g.__collection === 'chorus_groups' ? 'chorus_group' : 'group');
    setName(g.name || '');
    setDescription(g.description || '');
    setColor(g.color || '#8B5CF6');
    setIcon(g.icon || '🕊️');
    setActive(g.active !== false);
    setCode(g.code || '');
    setOrder(typeof g.order === 'number' ? g.order : '');
    setAdminIds(Array.isArray(g.adminIds) ? g.adminIds : []);
    setServantIds(Array.isArray(g.servantIds) ? g.servantIds : []);
    setMonthlySubscriptionAmount(String(g.settings?.monthlySubscriptionAmount ?? 30));
    setSubscriptionPoints(String(g.settings?.subscriptionPoints ?? 300));
    setAfteqadCallPoints(String(g.settings?.afteqadCallPoints ?? 50));
    setEnableInterGroupCompetitions(g.settings?.enableInterGroupCompetitions !== false);
    setShowForm(true);
    window.scrollTo({ top: 0, behavior: 'smooth' });
  };

  const handleTypeChange = (t: 'group' | 'chorus_group') => {
    setFormType(t);
    if (t === 'chorus_group' && !editingId) {
      const nextOrder = nextChorusOrder();
      setOrder(nextOrder);
      setCode(suggestCode(nextOrder));
    }
  };

  const toggleIdInArray = (
    arr: string[],
    setArr: (v: string[]) => void,
    id: string,
  ) => {
    setArr(arr.includes(id) ? arr.filter((x) => x !== id) : [...arr, id]);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setErrorMsg('يرجى إدخال اسم المجموعة (الخورس)');
      return;
    }
    setSaving(true);
    setErrorMsg('');
    setSuccessMsg('');

    try {
      const settings = {
        monthlySubscriptionAmount: Number(monthlySubscriptionAmount) || 30,
        subscriptionPoints: Number(subscriptionPoints) || 300,
        afteqadCallPoints: Number(afteqadCallPoints) || 50,
        enableInterGroupCompetitions,
      };

      const targetCollection =
        formType === 'chorus_group' ? 'chorus_groups' : 'groups';
      const useId =
        editingId ||
        (formType === 'chorus_group' && code.trim()
          ? code.trim()
          : null);

      const payload: any = {
        name: name.trim(),
        description: description.trim(),
        color,
        icon: icon.trim() || '🕊️',
        active,
        settings,
      };

      if (formType === 'chorus_group') {
        payload.code = (code || '').trim() || suggestCode(Number(order) || nextChorusOrder());
        payload.order = typeof order === 'number' ? order : nextChorusOrder();
        payload.adminIds = adminIds;
        payload.servantIds = servantIds;
        payload.adminNames = chorusAdmins
          .filter((a) => adminIds.includes(a.id))
          .map((a) => a.fullName || a.username);
        payload.servantNames = servants
          .filter((s) => servantIds.includes(s.id))
          .map((s) => s.fullName || s.username);
      }

      if (editingId && useId) {
        await updateDoc(doc(db, targetCollection, useId), payload);
        setSuccessMsg('تم تحديث بيانات المجموعة بنجاح ✅');
      } else if (useId) {
        // Use the chosen id (chorus_11 etc.) for chorus_groups so the id
        // matches the code — easier to debug. For legacy groups we fall
        // back to setDoc with an auto-id-ish name.
        await setDoc(doc(db, targetCollection, useId), {
          ...payload,
          createdAt: new Date().toISOString(),
        });
        setSuccessMsg('تم إنشاء المجموعة بنجاح ✅');
      } else {
        // Legacy group with no explicit id — fall back to a slugified name.
        const slug = name.trim().replace(/\s+/g, '_').toLowerCase();
        await setDoc(doc(db, targetCollection, slug), {
          ...payload,
          createdAt: new Date().toISOString(),
        });
        setSuccessMsg('تم إنشاء المجموعة بنجاح ✅');
      }

      // Chorus mirror sync: a chorus_group is ALSO mirrored into the
      // `groups` collection (same id) so foundation pages (switcher,
      // ManageUsers, levels, activities…) resolve its name. Keep the
      // mirror in sync on every save/create.
      if (formType === 'chorus_group' && useId) {
        try {
          await setDoc(doc(db, 'groups', useId), { ...payload }, { merge: true });
        } catch (err) {
          console.warn('Chorus mirror sync (groups) failed:', err);
        }
      }

      setTimeout(() => setSuccessMsg(''), 3500);
      resetForm();
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر حفظ المجموعة: ' + (err?.message || 'خطأ غير معروف'));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (g: GroupWithCollection) => {
    if (g.id === 'main') {
      alert('لا يمكن حذف المجموعة الرئيسية الافتراضية (main). يمكن إيقافها بدلاً من ذلك.');
      return;
    }
    if (
      !window.confirm(
        `هل أنت متأكد من حذف مجموعة "${g.name}"؟\n\nملاحظة: سيتم حذف تعريف المجموعة فقط. بيانات الشمامسة والأنشطة المرتبطة بها ستبقى كما هي على Firestore ويمكنك ترحيلها لمجموعة أخرى لاحقاً.`,
      )
    ) {
      return;
    }
    try {
      await deleteDoc(doc(db, g.__collection, g.id));
      // Cascade: removing a chorus_group also removes its mirror in `groups`
      // (same id) so the switcher / foundation pages don't keep a stale copy.
      if (g.__collection === 'chorus_groups') {
        try { await deleteDoc(doc(db, 'groups', g.id)); } catch { /* missing or locked */ }
      }
      setSuccessMsg('تم حذف المجموعة بنجاح');
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر حذف المجموعة: ' + (err?.message || ''));
    }
  };

  const toggleActive = async (g: GroupWithCollection) => {
    try {
      await updateDoc(doc(db, g.__collection, g.id), { active: g.active === false });
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر تحديث حالة المجموعة: ' + (err?.message || ''));
      setTimeout(() => setErrorMsg(''), 3000);
    }
  };

  const handleBootstrapDefaults = async () => {
    if (
      !window.confirm(
        'سيتم إنشاء الخوارس الثلاثة (الحادي عشر، الثاني عشر، الثالث عشر) وتنظيف الخوارس الافتراضية القديمة غير المستخدمة. متابعة؟',
      )
    ) {
      return;
    }
    setBootstrapping(true);
    try {
      const seeded = await initDefaultChoruses();
      setSuccessMsg(
        seeded.length > 0
          ? `تمت تهيئة ${seeded.length} خورس افتراضي بنجاح ✅`
          : 'الخوارس الافتراضية موجودة بالفعل ✅',
      );
      setTimeout(() => setSuccessMsg(''), 3500);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذّر تهيئة الخوارس الافتراضية: ' + (err?.message || ''));
    } finally {
      setBootstrapping(false);
    }
  };

  // -------------------------------------------------------------------
  // Legacy data migration (per group)
  // -------------------------------------------------------------------
  const cardKey = (g: GroupWithCollection) => `${g.__collection}:${g.id}`;

  const handleMigration = async (g: GroupWithCollection) => {
    const key = cardKey(g);
    if (
      !window.confirm(
        `سيتم فحص جميع السجلات القديمة في ${MIGRATION_COLLECTIONS.length} مجموعة بيانات (users, teams, areas, activity_types, study_materials, quizzes, ...) وتعيين \`groupId\` لهذه المجموعة ("${g.name}") فقط للسجلات التي لا تحتوي على groupId بالفعل.\n\nاستمرار؟`,
      )
    ) {
      return;
    }

    const initialResults: MigrationResult[] = MIGRATION_COLLECTIONS.map((c) => ({
      collectionName: c,
      backfilled: 0,
      status: 'pending',
    }));

    setMigrationState((prev) => ({
      ...prev,
      [key]: { running: true, results: initialResults, expanded: true },
    }));
    setExpandedCardKey(key);

    for (let i = 0; i < MIGRATION_COLLECTIONS.length; i++) {
      const c = MIGRATION_COLLECTIONS[i];

      setMigrationState((prev) => {
        const cur = prev[key];
        if (!cur) return prev;
        const nextResults = cur.results.map((r, idx) =>
          idx === i ? { ...r, status: 'running' as const } : r,
        );
        return { ...prev, [key]: { ...cur, results: nextResults } };
      });

      try {
        const count = await backfillGroupOnCollection(c, g.id);
        setMigrationState((prev) => {
          const cur = prev[key];
          if (!cur) return prev;
          const nextResults = cur.results.map((r, idx) =>
            idx === i ? { ...r, backfilled: count, status: 'done' as const } : r,
          );
          return { ...prev, [key]: { ...cur, results: nextResults } };
        });
      } catch (err) {
        console.error(`Migration failed for ${c}`, err);
        setMigrationState((prev) => {
          const cur = prev[key];
          if (!cur) return prev;
          const nextResults = cur.results.map((r, idx) =>
            idx === i ? { ...r, status: 'error' as const, backfilled: 0 } : r,
          );
          return { ...prev, [key]: { ...cur, results: nextResults } };
        });
      }
    }

    setMigrationState((prev) => {
      const cur = prev[key];
      if (!cur) return prev;
      return { ...prev, [key]: { ...cur, running: false } };
    });

    // Refresh counts after a successful users backfill.
    refreshMemberCounts();
  };

  // -------------------------------------------------------------------
  // Admin permissions toggle (adminOfGroupIds)
  // -------------------------------------------------------------------
  const toggleAdminGroup = async (admin: UserData, groupId: string) => {
    const current: string[] = Array.isArray(admin.adminOfGroupIds) ? admin.adminOfGroupIds : [];
    const next = current.includes(groupId)
      ? current.filter((id) => id !== groupId)
      : [...current, groupId];
    try {
      await updateDoc(doc(db, 'users', admin.id), { adminOfGroupIds: next });
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر تحديث صلاحيات المجموعة: ' + (err?.message || ''));
      setTimeout(() => setErrorMsg(''), 3500);
    }
  };

  // Memoized staggered class list (capped at 6 for tailwind animations).
  const staggerClass = (idx: number) => {
    const n = (idx % 6) + 1;
    return `stagger-${n}`;
  };

  // -------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------
  return (
    <div className="space-y-6 max-w-6xl mx-auto">
      {/* Header banner — premium dark cosmic */}
      <div className="card-premium p-6 animate-fade-in-up">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/10 backdrop-blur-md rounded-2xl border border-white/15 animate-float">
              <Layers className="w-7 h-7 text-amber-300" />
            </div>
            <div>
              <span className="badge-glow mb-1">
                <Sparkles className="w-3 h-3" />
                نظام الخوارس المتعددة (Multi-Chorus)
              </span>
              <h2 className="text-xl md:text-2xl font-black text-white mt-1">
                إدارة المجاميع والخوارس
              </h2>
              <p className="text-xs text-slate-300/80 mt-0.5">
                إنشاء وتعديل كل خورس — مع إعداداته وقواعده الخاصة — وترحيل البيانات القديمة وإدارة الصلاحيات
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              type="button"
              onClick={handleBootstrapDefaults}
              disabled={bootstrapping}
              className="btn-glow btn-gold flex items-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed"
              title="تهيئة الخوارس الافتراضية (الحادي عشر / الثاني عشر / الثالث عشر)"
            >
              {bootstrapping ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Wand2 className="w-4 h-4" />
              )}
              تهيئة الخوارس الافتراضية
            </button>
            <button
              type="button"
              onClick={() => {
                if (showForm) resetForm();
                else {
                  // Pre-fill suggested code/order for new chorus_group.
                  const nextOrder = nextChorusOrder();
                  setOrder(nextOrder);
                  setCode(suggestCode(nextOrder));
                  setFormType('chorus_group');
                  setShowForm(true);
                }
              }}
              className="btn-glow flex items-center gap-2"
            >
              {showForm ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              {showForm ? 'إغلاق النموذج' : 'إضافة مجموعة جديدة'}
            </button>
          </div>
        </div>
      </div>

      {/* Success / Error notifications */}
      {successMsg && (
        <div className="card-premium p-4 animate-fade-in-up flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" />
          <span className="text-xs font-bold text-emerald-300">{successMsg}</span>
        </div>
      )}
      {errorMsg && (
        <div className="card-premium p-4 animate-fade-in-up flex items-center gap-2">
          <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
          <span className="text-xs font-bold text-rose-300">{errorMsg}</span>
        </div>
      )}

      {/* Add / Edit Form */}
      {showForm && (
        <div className="card-premium p-6 animate-fade-in-up space-y-4">
          <div className="flex items-center justify-between border-b border-white/10 pb-3">
            <h3 className="font-black text-white text-base flex items-center gap-2">
              <Edit3 className="w-5 h-5 text-amber-300" />
              {editingId ? 'تعديل بيانات المجموعة' : 'إضافة مجموعة (خورس) جديدة'}
            </h3>
            <button onClick={resetForm} className="text-slate-400 hover:text-white p-1" type="button">
              <X className="w-5 h-5" />
            </button>
          </div>

          <form onSubmit={handleSave} className="space-y-4">
            {/* Type selector (only when creating new) */}
            {!editingId && (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <button
                  type="button"
                  onClick={() => handleTypeChange('chorus_group')}
                  className={`p-3 rounded-xl border text-right transition-all flex items-center gap-3 ${
                    formType === 'chorus_group'
                      ? 'bg-amber-500/15 border-amber-400/50 shadow-[0_0_20px_rgba(245,194,66,0.2)]'
                      : 'bg-white/5 border-white/10 hover:bg-white/10'
                  }`}
                >
                  <Music2 className="w-5 h-5 text-amber-300" />
                  <div>
                    <p className="text-xs font-black text-white">خورس (Chorus Group)</p>
                    <p className="text-[10px] text-slate-400">مع كود وترتيب ولون وأيقونة</p>
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => handleTypeChange('group')}
                  className={`p-3 rounded-xl border text-right transition-all flex items-center gap-3 ${
                    formType === 'group'
                      ? 'bg-purple-500/15 border-purple-400/50 shadow-[0_0_20px_rgba(139,92,246,0.2)]'
                      : 'bg-white/5 border-white/10 hover:bg-white/10'
                  }`}
                >
                  <Layers className="w-5 h-5 text-purple-300" />
                  <div>
                    <p className="text-xs font-black text-white">مجموعة تقليدية (Legacy)</p>
                    <p className="text-[10px] text-slate-400">النوع القديم بدون كود أو ترتيب</p>
                  </div>
                </button>
              </div>
            )}

            {/* Row 1: name + icon */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs font-bold text-slate-200 mb-1.5">
                  اسم المجموعة (الخورس) *
                </label>
                <input
                  type="text"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="input-premium"
                  placeholder="مثال: الخورس الحادي عشر"
                />
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-200 mb-1.5">
                  أيقونة (إيموجي)
                </label>
                <input
                  type="text"
                  value={icon}
                  onChange={(e) => setIcon(e.target.value)}
                  maxLength={4}
                  className="input-premium text-xl text-center"
                  placeholder="🕊️"
                />
                <div className="flex flex-wrap gap-1 mt-2">
                  {ICON_CHOICES.map((ic) => (
                    <button
                      key={ic}
                      type="button"
                      onClick={() => setIcon(ic)}
                      className={`w-7 h-7 rounded-lg text-sm flex items-center justify-center transition-all ${
                        icon === ic
                          ? 'bg-amber-400/30 ring-2 ring-amber-400/50'
                          : 'bg-white/5 hover:bg-white/10'
                      }`}
                    >
                      {ic}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {/* Chorus-specific fields */}
            {formType === 'chorus_group' && (
              <div className="rounded-xl border border-amber-400/20 bg-amber-500/5 p-4 space-y-3 animate-fade-in">
                <div className="flex items-center gap-2 text-amber-200">
                  <Music2 className="w-4 h-4" />
                  <span className="text-xs font-black">حقول الخورس (Chorus)</span>
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  <div>
                    <label className="block text-[11px] font-bold text-slate-300 mb-1">
                      الكود (Code) — يُستخدم كـ ID
                    </label>
                    <input
                      type="text"
                      value={code}
                      onChange={(e) => setCode(e.target.value)}
                      className="input-premium font-mono"
                      placeholder="chorus_15"
                      dir="ltr"
                    />
                  </div>
                  <div>
                    <label className="block text-[11px] font-bold text-slate-300 mb-1">
                      الترتيب (Order)
                    </label>
                    <input
                      type="number"
                      min="1"
                      value={order}
                      onChange={(e) =>
                        setOrder(e.target.value === '' ? '' : Number(e.target.value))
                      }
                      className="input-premium"
                      placeholder="15"
                    />
                  </div>
                </div>

                {/* Color picker */}
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1.5">
                    لون الخورس
                  </label>
                  <div className="flex items-center gap-2 flex-wrap">
                    <input
                      type="color"
                      value={color}
                      onChange={(e) => setColor(e.target.value)}
                      className="w-12 h-11 rounded-lg border border-white/10 bg-transparent cursor-pointer p-1"
                    />
                    <input
                      type="text"
                      value={color}
                      onChange={(e) => setColor(e.target.value)}
                      className="input-premium font-mono flex-1 min-w-[120px]"
                      placeholder="#8B5CF6"
                      dir="ltr"
                    />
                    <div className="flex flex-wrap gap-1">
                      {COLOR_PALETTE.map((c) => (
                        <button
                          key={c}
                          type="button"
                          onClick={() => setColor(c)}
                          className={`w-7 h-7 rounded-lg transition-all ${
                            color.toLowerCase() === c.toLowerCase()
                              ? 'ring-2 ring-white scale-110'
                              : 'hover:scale-110'
                          }`}
                          style={{ backgroundColor: c }}
                          title={c}
                        />
                      ))}
                    </div>
                  </div>
                </div>

                {/* Multi-select: chorus admins */}
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1.5">
                    أدمن الخورس (Chorus Admins)
                  </label>
                  {chorusAdmins.length === 0 ? (
                    <p className="text-[11px] text-slate-500 italic">
                      لا يوجد مستخدمون بدور chorus_admin. أنشئهم من إدارة المستخدمين.
                    </p>
                  ) : (
                    <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
                      {chorusAdmins.map((u) => {
                        const checked = adminIds.includes(u.id);
                        return (
                          <label
                            key={u.id}
                            className={`flex items-center gap-2 p-2 rounded-lg border cursor-pointer transition-colors ${
                              checked
                                ? 'bg-amber-500/15 border-amber-400/40'
                                : 'bg-white/5 border-white/10 hover:bg-white/10'
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() => toggleIdInArray(adminIds, setAdminIds, u.id)}
                              className="w-3.5 h-3.5 accent-amber-500 cursor-pointer"
                            />
                            <span className="text-[11px] font-bold text-slate-200 truncate">
                              {u.fullName || u.username}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  )}
                </div>

                {/* Multi-select: servants (assistants) */}
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1.5">
                    الخدّام (Servants — Assistants)
                  </label>
                  {servants.length === 0 ? (
                    <p className="text-[11px] text-slate-500 italic">
                      لا يوجد مستخدمون بدور assistant. أنشئهم من إدارة المستخدمين.
                    </p>
                  ) : (
                    <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
                      {servants.map((u) => {
                        const checked = servantIds.includes(u.id);
                        return (
                          <label
                            key={u.id}
                            className={`flex items-center gap-2 p-2 rounded-lg border cursor-pointer transition-colors ${
                              checked
                                ? 'bg-emerald-500/15 border-emerald-400/40'
                                : 'bg-white/5 border-white/10 hover:bg-white/10'
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() => toggleIdInArray(servantIds, setServantIds, u.id)}
                              className="w-3.5 h-3.5 accent-emerald-500 cursor-pointer"
                            />
                            <span className="text-[11px] font-bold text-slate-200 truncate">
                              {u.fullName || u.username}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  )}
                </div>
              </div>
            )}

            {/* Row 2: description */}
            <div>
              <label className="block text-xs font-bold text-slate-200 mb-1.5">وصف مختصر</label>
              <textarea
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                rows={2}
                className="input-premium resize-none"
                placeholder="مثال: خورس الكنيسة الرئيسية — يضم شمامسة القداس الأحد"
              />
            </div>

            {/* Row 3: color (for legacy groups) + active toggle */}
            {formType !== 'chorus_group' && (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <div>
                  <label className="block text-xs font-bold text-slate-200 mb-1.5">لون المجموعة (Hex)</label>
                  <div className="flex items-center gap-2">
                    <input
                      type="color"
                      value={color}
                      onChange={(e) => setColor(e.target.value)}
                      className="w-12 h-11 rounded-lg border border-white/10 bg-transparent cursor-pointer p-1"
                    />
                    <input
                      type="text"
                      value={color}
                      onChange={(e) => setColor(e.target.value)}
                      className="input-premium font-mono"
                      placeholder="#4f46e5"
                      dir="ltr"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-xs font-bold text-slate-200 mb-1.5">حالة المجموعة</label>
                  <div className="flex items-center justify-between bg-white/5 p-3.5 rounded-xl border border-white/10">
                    <div>
                      <p className="font-bold text-white text-xs">المجموعة نشطة؟</p>
                      <p className="text-[11px] text-slate-400">المجاميع غير النشطة لا تظهر في القائمة المنسدلة بالهيدر</p>
                    </div>
                    <label className="relative inline-flex items-center cursor-pointer">
                      <input
                        type="checkbox"
                        checked={active}
                        onChange={() => setActive(!active)}
                        className="sr-only peer"
                      />
                      <div className="w-11 h-6 bg-slate-700 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border after:border-slate-300 after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-amber-500"></div>
                    </label>
                  </div>
                </div>
              </div>
            )}

            {/* Active toggle (visible for chorus_groups too) */}
            {formType === 'chorus_group' && (
              <div className="flex items-center justify-between bg-white/5 p-3.5 rounded-xl border border-white/10">
                <div>
                  <p className="font-bold text-white text-xs">المجموعة نشطة؟</p>
                  <p className="text-[11px] text-slate-400">المجاميع غير النشطة لا تظهر في القائمة المنسدلة بالهيدر</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={active}
                    onChange={() => setActive(!active)}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-slate-700 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border after:border-slate-300 after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
                </label>
              </div>
            )}

            {/* Settings section */}
            <div className="bg-white/5 border border-white/10 rounded-2xl p-4 space-y-3">
              <div className="flex items-center gap-2 text-slate-200">
                <Settings className="w-4 h-4 text-amber-300" />
                <span className="text-xs font-black">إعدادات المجموعة</span>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1">قيمة الاشتراك الشهري (ج.م)</label>
                  <input
                    type="number"
                    min="0"
                    value={monthlySubscriptionAmount}
                    onChange={(e) => setMonthlySubscriptionAmount(e.target.value)}
                    className="input-premium"
                    placeholder="30"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1">نقاط الاشتراك</label>
                  <input
                    type="number"
                    min="0"
                    value={subscriptionPoints}
                    onChange={(e) => setSubscriptionPoints(e.target.value)}
                    className="input-premium"
                    placeholder="300"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1">نقاط مكالمة الافتقاد</label>
                  <input
                    type="number"
                    min="0"
                    value={afteqadCallPoints}
                    onChange={(e) => setAfteqadCallPoints(e.target.value)}
                    className="input-premium"
                    placeholder="50"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between bg-white/5 p-3 rounded-xl border border-white/10">
                <div>
                  <p className="font-bold text-white text-xs">تفعيل المسابقات بين المجاميع</p>
                  <p className="text-[11px] text-slate-400">السماح لهذه المجموعة بالمشاركة في مسابقات الخوارس المشتركة</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={enableInterGroupCompetitions}
                    onChange={() => setEnableInterGroupCompetitions(!enableInterGroupCompetitions)}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-slate-700 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border after:border-slate-300 after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
                </label>
              </div>
            </div>

            <div className="flex justify-end gap-3 pt-2">
              <button
                type="button"
                onClick={resetForm}
                className="px-5 py-2.5 rounded-xl border border-white/10 text-slate-300 text-xs font-bold hover:bg-white/5 transition-colors"
              >
                إلغاء
              </button>
              <button
                type="submit"
                disabled={saving || !name.trim()}
                className="btn-glow btn-gold flex items-center gap-2"
              >
                {saving ? <Loader2 className="w-4 h-4 animate-spin" /> : <Check className="w-4 h-4" />}
                {editingId ? 'حفظ التعديلات' : 'إضافة المجموعة'}
              </button>
            </div>
          </form>
        </div>
      )}

      {/* Groups list header + refresh button */}
      <div className="card-premium p-5 animate-fade-in-up">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/10 text-amber-300 rounded-2xl">
              <Layers className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-black text-white text-base">
                المجاميع المسجلة ({groups.length})
              </h3>
              <p className="text-xs text-slate-400 mt-0.5">
                اضغط على بطاقة المجموعة لعرض/إخفاء خيارات الترحيل والإعدادات التفصيلية
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={refreshMemberCounts}
            disabled={refreshingCounts}
            className="px-3.5 py-2 bg-white/5 hover:bg-white/10 text-slate-200 rounded-xl text-xs font-bold flex items-center gap-2 transition-colors disabled:opacity-50"
            title="تحديث أعداد الأعضاء"
          >
            {refreshingCounts ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
            ) : (
              <RefreshCw className="w-3.5 h-3.5" />
            )}
            تحديث الأعداد
          </button>
        </div>
      </div>

      {/* Groups grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {groups.length === 0 && (
          <div className="col-span-full card-premium p-10 text-center">
            <Layers className="w-10 h-10 mx-auto text-slate-500 mb-2" />
            <p className="font-bold text-slate-300">لا توجد مجاميع مسجلة حتى الآن.</p>
            <p className="text-xs mt-1 text-slate-500">اضغط على «إضافة مجموعة جديدة» أو «تهيئة الخوارس الافتراضية» لإنشاء أول خورس.</p>
          </div>
        )}

        {groups.map((g, idx) => {
          const isActiveGroup = g.id === activeGroupId;
          const key = cardKey(g);
          const isExpanded = expandedCardKey === key;
          const migration = migrationState[key];
          const isChorus = g.__collection === 'chorus_groups';

          return (
            <div
              key={key}
              className={`card-premium overflow-hidden animate-fade-in-up ${staggerClass(idx)} ${
                isActiveGroup ? 'ring-2 ring-amber-400/60' : ''
              }`}
              style={{
                borderColor: isActiveGroup
                  ? undefined
                  : `${g.color || '#8B5CF6'}40`,
              }}
            >
              {/* Color accent bar */}
              <div
                className="h-1.5 w-full"
                style={{
                  background: `linear-gradient(90deg, ${g.color || '#8B5CF6'}, transparent)`,
                }}
              />

              {/* Card header */}
              <div className="p-5">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      className="w-12 h-12 rounded-2xl flex items-center justify-center text-2xl shrink-0"
                      style={{
                        backgroundColor: `${g.color || '#8B5CF6'}22`,
                        boxShadow: `0 0 16px ${g.color || '#8B5CF6'}30`,
                      }}
                    >
                      <span>{g.icon || '🕊️'}</span>
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <h3 className="font-black text-white text-base truncate">{g.name}</h3>
                        {isActiveGroup && (
                          <span className="badge-gold">
                            <Crown className="w-3 h-3" /> نشطة حالياً
                          </span>
                        )}
                        {isChorus ? (
                          <span className="badge-glow">
                            <Music2 className="w-3 h-3" /> خورس
                          </span>
                        ) : (
                          <span className="badge-sky">تقليدية</span>
                        )}
                        {g.id === 'main' && (
                          <span className="badge-gold">افتراضية</span>
                        )}
                        {g.active === false && (
                          <span className="badge-rose">متوقفة</span>
                        )}
                      </div>
                      {isChorus && g.code && (
                        <p className="text-[11px] text-slate-400 mt-1 font-mono" dir="ltr">
                          {g.code}
                          {typeof g.order === 'number' ? ` · #${g.order}` : ''}
                        </p>
                      )}
                      {g.description ? (
                        <p className="text-xs text-slate-400 mt-1 line-clamp-2">{g.description}</p>
                      ) : (
                        <p className="text-xs text-slate-500 mt-1 italic">لا يوجد وصف</p>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      onClick={() => handleEdit(g)}
                      className="p-2 text-sky-400 hover:bg-sky-500/10 rounded-xl transition-colors"
                      title="تعديل"
                    >
                      <Edit3 className="w-4 h-4" />
                    </button>
                    <button
                      onClick={() => handleDelete(g)}
                      className="p-2 text-rose-400 hover:bg-rose-500/10 rounded-xl transition-colors"
                      title="حذف"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>

                {/* Quick stats row */}
                <div className="flex flex-wrap items-center gap-2 mt-4">
                  <span className="badge-sky">
                    <Users className="w-3.5 h-3.5" />
                    {memberCounts[g.id] || 0} عضو
                  </span>
                  {g.settings && (
                    <>
                      <span className="badge-emerald">
                        {g.settings.monthlySubscriptionAmount ?? 30} ج اشتراك
                      </span>
                      <span className="badge-glow">
                        +{g.settings.subscriptionPoints ?? 300} نقطة
                      </span>
                      {g.settings.enableInterGroupCompetitions !== false && (
                        <span className="badge-gold">مسابقات مشتركة</span>
                      )}
                    </>
                  )}
                  {isChorus && Array.isArray(g.adminIds) && g.adminIds.length > 0 && (
                    <span className="badge-glow">
                      <Shield className="w-3 h-3" /> {g.adminIds.length} أدمن
                    </span>
                  )}
                  {isChorus && Array.isArray(g.servantIds) && g.servantIds.length > 0 && (
                    <span className="badge-emerald">
                      {g.servantIds.length} خادم
                    </span>
                  )}
                </div>

                {/* Action buttons row */}
                <div className="flex flex-wrap items-center gap-2 mt-4 pt-4 border-t border-white/10">
                  {/* Set as active */}
                  <button
                    onClick={() => switchGroup(g.id)}
                    disabled={isActiveGroup}
                    className={`px-3.5 py-2 rounded-xl text-xs font-bold flex items-center gap-1.5 transition-colors disabled:opacity-50 disabled:cursor-not-allowed ${
                      isActiveGroup
                        ? 'bg-amber-500/15 text-amber-300'
                        : 'btn-glow btn-gold'
                    }`}
                    title={isActiveGroup ? 'هذه هي المجموعة النشطة حالياً' : 'تعيين كمجموعة نشطة'}
                  >
                    {isActiveGroup ? <Check className="w-3.5 h-3.5" /> : <Sparkles className="w-3.5 h-3.5" />}
                    {isActiveGroup ? 'المجموعة النشطة' : 'تعيين كمجموعة نشطة'}
                  </button>

                  {/* Toggle active */}
                  <button
                    onClick={() => toggleActive(g)}
                    className={`px-3.5 py-2 rounded-xl text-xs font-bold border transition-colors ${
                      g.active === false
                        ? 'bg-emerald-500/15 text-emerald-300 border-emerald-400/30 hover:bg-emerald-500/25'
                        : 'bg-white/5 text-slate-300 border-white/10 hover:bg-white/10'
                    }`}
                  >
                    {g.active === false ? 'تفعيل' : 'إيقاف مؤقت'}
                  </button>

                  {/* Expand migration / details */}
                  <button
                    onClick={() => setExpandedCardKey(isExpanded ? null : key)}
                    className="px-3.5 py-2 rounded-xl text-xs font-bold bg-white/5 text-slate-300 hover:bg-white/10 transition-colors flex items-center gap-1.5 border border-white/10"
                    title="عرض خيارات الترحيل المتقدم"
                  >
                    <Database className="w-3.5 h-3.5" />
                    خيارات الترحيل
                    <ChevronDown
                      className={`w-3 h-3 transition-transform ${isExpanded ? 'rotate-180' : ''}`}
                    />
                  </button>
                </div>
              </div>

              {/* Expanded migration panel */}
              {isExpanded && (
                <div className="bg-black/20 border-t border-white/10 p-5 space-y-3 animate-fade-in">
                  <div className="flex items-center justify-between gap-2 flex-wrap">
                    <div className="flex items-center gap-2">
                      <Database className="w-4 h-4 text-amber-300" />
                      <h4 className="font-black text-white text-xs">
                        ترحيل البيانات القديمة إلى هذه المجموعة
                      </h4>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleMigration(g)}
                      disabled={migration?.running}
                      className="btn-glow btn-gold flex items-center gap-1.5 disabled:opacity-50 disabled:cursor-not-allowed"
                    >
                      {migration?.running ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <Database className="w-3.5 h-3.5" />
                      )}
                      {migration?.running ? 'جاري الترحيل...' : 'بدء الترحيل'}
                    </button>
                  </div>

                  <p className="text-[11px] text-slate-400 leading-relaxed">
                    يقوم بفحص كل مجموعة بيانات وإضافة حقل{' '}
                    <code className="px-1 bg-white/10 rounded font-mono text-amber-300">groupId</code>{' '}
                    بقيمة هذه المجموعة ({g.id}) للسجلات القديمة التي لا تحتوي على الحقل فقط — لا يُعيد الكتابة على البيانات الموجودة.
                  </p>

                  {/* Migration progress bar */}
                  {migration?.running && migration.results.length > 0 && (
                    <div className="progress-track">
                      <div
                        className="progress-fill progress-fill-gold"
                        style={{
                          width: `${(migration.results.filter((r) => r.status === 'done').length / migration.results.length) * 100}%`,
                        }}
                      />
                    </div>
                  )}

                  {/* Migration results */}
                  {migration?.results && migration.results.length > 0 && (
                    <div className="bg-white/5 rounded-2xl border border-white/10 overflow-hidden">
                      <div className="grid grid-cols-1 divide-y divide-white/5">
                        {migration.results.map((r) => (
                          <div
                            key={r.collectionName}
                            className="flex items-center justify-between px-3.5 py-2.5 text-xs"
                          >
                            <span className="font-mono font-bold text-slate-300">{r.collectionName}</span>
                            <div className="flex items-center gap-2">
                              {r.status === 'pending' && (
                                <span className="text-slate-500 text-[10px] font-bold">في الانتظار</span>
                              )}
                              {r.status === 'running' && (
                                <span className="text-amber-300 text-[10px] font-bold flex items-center gap-1">
                                  <Loader2 className="w-3 h-3 animate-spin" /> جاري...
                                </span>
                              )}
                              {r.status === 'done' && (
                                <span className="text-emerald-300 text-[10px] font-bold flex items-center gap-1">
                                  <Check className="w-3 h-3" /> {r.backfilled} تم ترحيلهم
                                </span>
                              )}
                              {r.status === 'error' && (
                                <span className="text-rose-400 text-[10px] font-bold flex items-center gap-1">
                                  <AlertCircle className="w-3 h-3" /> خطأ
                                </span>
                              )}
                            </div>
                          </div>
                        ))}
                      </div>
                      {!migration.running && (
                        <div className="px-3.5 py-2 bg-white/5 border-t border-white/10 text-[11px] font-bold text-slate-300">
                          إجمالي السجلات المُرحّلة:{' '}
                          <span className="text-amber-300">
                            {migration.results.reduce((sum, r) => sum + r.backfilled, 0)} سجل
                          </span>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>

      {/* ----------------------------------------------------------------- */}
      {/* Admin permissions section                                          */}
      {/* ----------------------------------------------------------------- */}
      <div className="card-premium overflow-hidden animate-fade-in-up">
        <div className="p-5 border-b border-white/10 flex items-center gap-3">
          <div className="p-3 bg-purple-500/15 text-purple-300 rounded-2xl">
            <Shield className="w-5 h-5" />
          </div>
          <div>
            <h3 className="font-black text-white text-base">إدارة صلاحيات المجموعات</h3>
            <p className="text-xs text-slate-400 mt-0.5">
              حدد لكل أدمن / خادم / أدمن خورس المجاميع التي يمكنه إدارتها (تُحفظ في حقل{' '}
              <code className="px-1 bg-white/10 rounded font-mono text-amber-300">adminOfGroupIds</code>{' '}
              على ملف المستخدم)
            </p>
          </div>
        </div>

        {admins.length === 0 ? (
          <div className="p-8 text-center text-slate-400 text-sm">
            لا يوجد أدمن / خادم / أدمن خورس مسجل لعرض صلاحياته.
          </div>
        ) : (
          <div className="divide-y divide-white/5">
            {admins.map((admin) => {
              const managedIds: string[] = Array.isArray(admin.adminOfGroupIds)
                ? admin.adminOfGroupIds
                : [];

              const roleBadge = () => {
                if (admin.role === 'admin') return <span className="badge-gold">أدمن</span>;
                if (admin.role === 'chorus_admin') return <span className="badge-glow">أدمن خورس</span>;
                return <span className="badge-emerald">خادم (مساعد)</span>;
              };

              return (
                <div key={admin.id} className="p-4 md:p-5">
                  <div className="flex items-center justify-between gap-3 mb-3 flex-wrap">
                    <div className="flex items-center gap-3">
                      <div className="w-10 h-10 rounded-full bg-gradient-to-tr from-purple-500 to-amber-400 text-white flex items-center justify-center font-bold text-sm">
                        {admin.fullName?.charAt(0) || '؟'}
                      </div>
                      <div>
                        <p className="font-bold text-white text-sm">{admin.fullName || admin.username}</p>
                        <p className="text-[11px] text-slate-400 flex items-center gap-1.5">
                          {roleBadge()}
                          <span dir="ltr" className="font-mono">@{admin.username}</span>
                        </p>
                      </div>
                    </div>
                    <span className="text-[11px] font-bold text-slate-400">
                      يدير <span className="text-amber-300">{managedIds.length}</span> مجموعة
                    </span>
                  </div>

                  {groups.length === 0 ? (
                    <p className="text-[11px] text-slate-500 italic">لا توجد مجاميع مسجلة.</p>
                  ) : (
                    <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
                      {groups.map((g) => {
                        const checked = managedIds.includes(g.id);
                        return (
                          <label
                            key={cardKey(g)}
                            className={`flex items-center gap-2 p-2.5 rounded-xl border cursor-pointer transition-colors ${
                              checked
                                ? 'bg-amber-500/15 border-amber-400/40'
                                : 'bg-white/5 border-white/10 hover:bg-white/10'
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() => toggleAdminGroup(admin, g.id)}
                              className="w-4 h-4 accent-amber-500 cursor-pointer"
                            />
                            <span className="text-base">{g.icon || '🕊️'}</span>
                            <span className="text-xs font-bold text-slate-200 truncate">{g.name}</span>
                          </label>
                        );
                      })}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};

export default ManageGroups;
