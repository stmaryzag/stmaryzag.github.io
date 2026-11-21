// ============================================================================
// ManageGroups — Admin page for the multi-group (multi-khors) subsystem.
//
// Lets the admin:
//   1. Create / edit / delete groups (خورس) — name, description, color,
//      icon emoji, active toggle, and per-group settings (subscription
//      amount, points, afetqad call points, inter-group competitions flag).
//   2. Browse all groups in cards (ManageTeams.tsx style).
//   3. See deacon count per group (refreshable).
//   4. Trigger a legacy-data migration that backfills `groupId` on every
//      legacy collection for the chosen group via backfillGroupOnCollection.
//   5. Set any group as the active one (switchGroup from GroupContext) and
//      visually highlight the currently active group card.
//   6. Manage which groups each admin/assistant can manage — stored as
//      `adminOfGroupIds: string[]` on the user doc.
// ============================================================================

import React, { useState, useEffect, useCallback } from 'react';
import {
  collection, onSnapshot, doc, updateDoc, deleteDoc,
  getDocs, query, where, addDoc,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import { backfillGroupOnCollection } from '../../lib/groups';
import { Group, UserData } from '../../types';
import {
  Layers, Plus, Trash2, Loader2, Edit3, Check, Users,
  Settings, Database, Shield, ChevronDown, Sparkles, X,
  RefreshCw, AlertCircle, CheckCircle2, Crown,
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
];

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

// ---------------------------------------------------------------------------

export const ManageGroups = () => {
  const { activeGroupId, switchGroup } = useGroup();

  // Live group list (every group, even inactive ones — admins need to see them)
  const [groups, setGroups] = useState<Group[]>([]);
  const [admins, setAdmins] = useState<UserData[]>([]);

  // Form state
  const [showForm, setShowForm] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [color, setColor] = useState('#4f46e5');
  const [icon, setIcon] = useState('🕊️');
  const [active, setActive] = useState(true);
  const [monthlySubscriptionAmount, setMonthlySubscriptionAmount] = useState('30');
  const [subscriptionPoints, setSubscriptionPoints] = useState('300');
  const [afteqadCallPoints, setAfteqadCallPoints] = useState('50');
  const [enableInterGroupCompetitions, setEnableInterGroupCompetitions] = useState(true);

  const [saving, setSaving] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  // Deacon counts per group (refreshable on demand)
  const [deaconCounts, setDeaconCounts] = useState<Record<string, number>>({});
  const [refreshingCounts, setRefreshingCounts] = useState(false);

  // Per-group migration state, keyed by groupId
  const [migrationState, setMigrationState] = useState<Record<string, MigrationState>>({});

  // Expanded card (for showing migration results / settings inline)
  const [expandedCardId, setExpandedCardId] = useState<string | null>(null);

  // -------------------------------------------------------------------
  // Live subscriptions
  // -------------------------------------------------------------------
  useEffect(() => {
    const unsub = onSnapshot(collection(db, 'groups'), (snap) => {
      const list: Group[] = snap.docs.map((d) => ({
        id: d.id,
        ...(d.data() as Omit<Group, 'id'>),
      }));
      list.sort((a, b) => (a.name || '').localeCompare(b.name || '', 'ar'));
      setGroups(list);
    });
    return () => unsub();
  }, []);

  useEffect(() => {
    // Listen for admins + assistants (so we can wire adminOfGroupIds)
    const q = query(
      collection(db, 'users'),
      where('role', 'in', ['admin', 'assistant']),
    );
    const unsub = onSnapshot(q, (snap) => {
      const list: UserData[] = snap.docs.map((d) => ({
        id: d.id,
        ...(d.data() as Omit<UserData, 'id'>),
      }));
      list.sort((a, b) => (a.fullName || '').localeCompare(b.fullName || '', 'ar'));
      setAdmins(list);
    });
    return () => unsub();
  }, []);

  // -------------------------------------------------------------------
  // Deacon counts (initial fetch + on-demand refresh)
  // -------------------------------------------------------------------
  const refreshDeaconCounts = useCallback(async () => {
    setRefreshingCounts(true);
    try {
      const q = query(collection(db, 'users'), where('role', '==', 'deacon'));
      const snap = await getDocs(q);
      const counts: Record<string, number> = {};
      snap.forEach((d) => {
        const data = d.data() as UserData;
        const gid = data.groupId || 'main';
        counts[gid] = (counts[gid] || 0) + 1;
      });
      setDeaconCounts(counts);
    } catch (err) {
      console.error('refreshDeaconCounts failed', err);
    } finally {
      setRefreshingCounts(false);
    }
  }, []);

  useEffect(() => {
    refreshDeaconCounts();
  }, [refreshDeaconCounts]);

  // -------------------------------------------------------------------
  // Helpers
  // -------------------------------------------------------------------
  const resetForm = () => {
    setEditingId(null);
    setName('');
    setDescription('');
    setColor('#4f46e5');
    setIcon('🕊️');
    setActive(true);
    setMonthlySubscriptionAmount('30');
    setSubscriptionPoints('300');
    setAfteqadCallPoints('50');
    setEnableInterGroupCompetitions(true);
    setShowForm(false);
  };

  const handleEdit = (g: Group) => {
    setEditingId(g.id);
    setName(g.name || '');
    setDescription(g.description || '');
    setColor(g.color || '#4f46e5');
    setIcon(g.icon || '🕊️');
    setActive(g.active !== false);
    setMonthlySubscriptionAmount(String(g.settings?.monthlySubscriptionAmount ?? 30));
    setSubscriptionPoints(String(g.settings?.subscriptionPoints ?? 300));
    setAfteqadCallPoints(String(g.settings?.afteqadCallPoints ?? 50));
    setEnableInterGroupCompetitions(g.settings?.enableInterGroupCompetitions !== false);
    setShowForm(true);
    window.scrollTo({ top: 0, behavior: 'smooth' });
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

      if (editingId) {
        // Update existing group — preserve createdAt / createdBy server-side.
        await updateDoc(doc(db, 'groups', editingId), {
          name: name.trim(),
          description: description.trim(),
          color,
          icon: icon.trim() || '🕊️',
          active,
          settings,
        });
        setSuccessMsg('تم تحديث بيانات المجموعة بنجاح ✅');
      } else {
        // Create a new group with an auto-generated id.
        await addDoc(collection(db, 'groups'), {
          name: name.trim(),
          description: description.trim(),
          color,
          icon: icon.trim() || '🕊️',
          active,
          createdAt: new Date().toISOString(),
          settings,
        });
        setSuccessMsg('تم إنشاء المجموعة بنجاح ✅');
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

  const handleDelete = async (g: Group) => {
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
      await deleteDoc(doc(db, 'groups', g.id));
      setSuccessMsg('تم حذف المجموعة بنجاح');
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر حذف المجموعة: ' + (err?.message || ''));
    }
  };

  const toggleActive = async (g: Group) => {
    try {
      await updateDoc(doc(db, 'groups', g.id), { active: g.active === false });
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر تحديث حالة المجموعة: ' + (err?.message || ''));
      setTimeout(() => setErrorMsg(''), 3000);
    }
  };

  // -------------------------------------------------------------------
  // Legacy data migration
  // -------------------------------------------------------------------
  const handleMigration = async (g: Group) => {
    if (
      !window.confirm(
        `سيتم فحص جميع السجلات القديمة في ${MIGRATION_COLLECTIONS.length} مجموعة بيانات (users, teams, areas, activity_types, ...) وتعيين \`groupId\` لهذه المجموعة ("${g.name}") فقط للسجلات التي لا تحتوي على groupId بالفعل.\n\nاستمرار؟`,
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
      [g.id]: { running: true, results: initialResults, expanded: true },
    }));
    setExpandedCardId(g.id);

    for (let i = 0; i < MIGRATION_COLLECTIONS.length; i++) {
      const c = MIGRATION_COLLECTIONS[i];

      setMigrationState((prev) => {
        const cur = prev[g.id];
        if (!cur) return prev;
        const nextResults = cur.results.map((r, idx) =>
          idx === i ? { ...r, status: 'running' as const } : r,
        );
        return { ...prev, [g.id]: { ...cur, results: nextResults } };
      });

      try {
        const count = await backfillGroupOnCollection(c, g.id);
        setMigrationState((prev) => {
          const cur = prev[g.id];
          if (!cur) return prev;
          const nextResults = cur.results.map((r, idx) =>
            idx === i ? { ...r, backfilled: count, status: 'done' as const } : r,
          );
          return { ...prev, [g.id]: { ...cur, results: nextResults } };
        });
      } catch (err) {
        console.error(`Migration failed for ${c}`, err);
        setMigrationState((prev) => {
          const cur = prev[g.id];
          if (!cur) return prev;
          const nextResults = cur.results.map((r, idx) =>
            idx === i ? { ...r, status: 'error' as const, backfilled: 0 } : r,
          );
          return { ...prev, [g.id]: { ...cur, results: nextResults } };
        });
      }
    }

    setMigrationState((prev) => {
      const cur = prev[g.id];
      if (!cur) return prev;
      return { ...prev, [g.id]: { ...cur, running: false } };
    });

    // Refresh deacon counts after a successful users backfill
    refreshDeaconCounts();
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

  // -------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------
  return (
    <div className="space-y-6 max-w-6xl mx-auto">
      {/* Header banner */}
      <div className="bg-gradient-to-r from-indigo-700 via-violet-700 to-purple-800 p-6 rounded-3xl shadow-md text-white">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/15 backdrop-blur-md rounded-2xl border border-white/20">
              <Layers className="w-7 h-7 text-indigo-100" />
            </div>
            <div>
              <span className="inline-block px-3 py-0.5 bg-indigo-500/30 text-indigo-100 text-xs font-bold rounded-full mb-1">
                نظام الخوارس المتعددة (Multi-Group)
              </span>
              <h2 className="text-xl md:text-2xl font-black">إدارة المجاميع والخوارس</h2>
              <p className="text-xs text-indigo-100/80 mt-0.5">
                إنشاء وتعديل كل خورس — مع إعداداته وقواعده الخاصة — وترحيل البيانات القديمة وإدارة الصلاحيات
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => {
                if (showForm) resetForm();
                else setShowForm(true);
              }}
              className="px-4 py-2.5 bg-white text-indigo-900 rounded-xl text-xs font-bold flex items-center gap-2 shadow-sm hover:bg-indigo-50 transition-all"
            >
              {showForm ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              {showForm ? 'إغلاق النموذج' : 'إضافة مجموعة جديدة'}
            </button>
          </div>
        </div>
      </div>

      {/* Success / Error notifications */}
      {successMsg && (
        <div className="p-4 bg-emerald-50 border border-emerald-200 text-emerald-800 rounded-2xl text-xs font-bold flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-600" />
          <span>{successMsg}</span>
        </div>
      )}
      {errorMsg && (
        <div className="p-4 bg-rose-50 border border-rose-200 text-rose-800 rounded-2xl text-xs font-bold flex items-center gap-2">
          <AlertCircle className="w-4 h-4 shrink-0 text-rose-600" />
          <span>{errorMsg}</span>
        </div>
      )}

      {/* Add / Edit Form */}
      {showForm && (
        <div className="bg-white p-6 rounded-3xl shadow-sm border-2 border-indigo-200 space-y-4">
          <div className="flex items-center justify-between border-b border-slate-100 pb-3">
            <h3 className="font-black text-slate-800 text-base flex items-center gap-2">
              <Edit3 className="w-5 h-5 text-indigo-600" />
              {editingId ? 'تعديل بيانات المجموعة' : 'إضافة مجموعة (خورس) جديدة'}
            </h3>
            <button onClick={resetForm} className="text-slate-400 hover:text-slate-600 p-1" type="button">
              <X className="w-5 h-5" />
            </button>
          </div>

          <form onSubmit={handleSave} className="space-y-4">
            {/* Row 1: name + icon + color */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="md:col-span-2">
                <label className="block text-xs font-bold text-slate-700 mb-1.5">
                  اسم المجموعة (الخورس) *
                </label>
                <input
                  type="text"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-sm font-bold text-slate-800 focus:outline-none focus:border-indigo-500"
                  placeholder="مثال: خورس الكاتدرائية"
                />
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-700 mb-1.5">
                  أيقونة (إيموجي)
                </label>
                <input
                  type="text"
                  value={icon}
                  onChange={(e) => setIcon(e.target.value)}
                  maxLength={4}
                  className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xl text-center focus:outline-none focus:border-indigo-500"
                  placeholder="🕊️"
                />
              </div>
            </div>

            {/* Row 2: description */}
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1.5">وصف مختصر</label>
              <textarea
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                rows={2}
                className="w-full px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-sm text-slate-700 focus:outline-none focus:border-indigo-500 resize-none"
                placeholder="مثال: خورس الكنيسة الرئيسية — يضم شمامسة القداس الأحد"
              />
            </div>

            {/* Row 3: color + active toggle */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-bold text-slate-700 mb-1.5">لون المجموعة (Hex)</label>
                <div className="flex items-center gap-2">
                  <input
                    type="color"
                    value={color}
                    onChange={(e) => setColor(e.target.value)}
                    className="w-12 h-11 rounded-lg border border-slate-200 bg-slate-50 cursor-pointer p-1"
                  />
                  <input
                    type="text"
                    value={color}
                    onChange={(e) => setColor(e.target.value)}
                    className="flex-1 px-3.5 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-sm font-mono text-slate-700 focus:outline-none focus:border-indigo-500"
                    placeholder="#4f46e5"
                  />
                </div>
              </div>

              <div>
                <label className="block text-xs font-bold text-slate-700 mb-1.5">حالة المجموعة</label>
                <div className="flex items-center justify-between bg-slate-50 p-3.5 rounded-xl border border-slate-200">
                  <div>
                    <p className="font-bold text-slate-800 text-xs">المجموعة نشطة؟</p>
                    <p className="text-[11px] text-slate-500">المجاميع غير النشطة لا تظهر في القائمة المنسدلة بالهيدر</p>
                  </div>
                  <label className="relative inline-flex items-center cursor-pointer">
                    <input
                      type="checkbox"
                      checked={active}
                      onChange={() => setActive(!active)}
                      className="sr-only peer"
                    />
                    <div className="w-11 h-6 bg-slate-200 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-indigo-500"></div>
                  </label>
                </div>
              </div>
            </div>

            {/* Settings section */}
            <div className="bg-slate-50 border border-slate-200 rounded-2xl p-4 space-y-3">
              <div className="flex items-center gap-2 text-slate-700">
                <Settings className="w-4 h-4 text-indigo-600" />
                <span className="text-xs font-black">إعدادات المجموعة</span>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
                <div>
                  <label className="block text-[11px] font-bold text-slate-700 mb-1">قيمة الاشتراك الشهري (ج.م)</label>
                  <input
                    type="number"
                    min="0"
                    value={monthlySubscriptionAmount}
                    onChange={(e) => setMonthlySubscriptionAmount(e.target.value)}
                    className="w-full px-3 py-2 bg-white border border-slate-200 rounded-xl text-sm font-mono text-slate-800 focus:outline-none focus:border-indigo-500"
                    placeholder="30"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-bold text-slate-700 mb-1">نقاط الاشتراك</label>
                  <input
                    type="number"
                    min="0"
                    value={subscriptionPoints}
                    onChange={(e) => setSubscriptionPoints(e.target.value)}
                    className="w-full px-3 py-2 bg-white border border-slate-200 rounded-xl text-sm font-mono text-slate-800 focus:outline-none focus:border-indigo-500"
                    placeholder="300"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-bold text-slate-700 mb-1">نقاط مكالمة الافتقاد</label>
                  <input
                    type="number"
                    min="0"
                    value={afteqadCallPoints}
                    onChange={(e) => setAfteqadCallPoints(e.target.value)}
                    className="w-full px-3 py-2 bg-white border border-slate-200 rounded-xl text-sm font-mono text-slate-800 focus:outline-none focus:border-indigo-500"
                    placeholder="50"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between bg-white p-3 rounded-xl border border-slate-200">
                <div>
                  <p className="font-bold text-slate-800 text-xs">تفعيل المسابقات بين المجاميع</p>
                  <p className="text-[11px] text-slate-500">السماح لهذه المجموعة بالمشاركة في مسابقات الخوارس المشتركة</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={enableInterGroupCompetitions}
                    onChange={() => setEnableInterGroupCompetitions(!enableInterGroupCompetitions)}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-slate-200 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
                </label>
              </div>
            </div>

            <div className="flex justify-end gap-3 pt-2">
              <button
                type="button"
                onClick={resetForm}
                className="px-5 py-2.5 rounded-xl border border-slate-200 text-slate-600 text-xs font-bold hover:bg-slate-50 transition-colors"
              >
                إلغاء
              </button>
              <button
                type="submit"
                disabled={saving || !name.trim()}
                className="px-6 py-2.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 text-white text-xs font-bold shadow-md shadow-indigo-600/20 flex items-center gap-2 transition-all disabled:opacity-50"
              >
                {saving ? <Loader2 className="w-4 h-4 animate-spin" /> : <Check className="w-4 h-4" />}
                {editingId ? 'حفظ التعديلات' : 'إضافة المجموعة'}
              </button>
            </div>
          </form>
        </div>
      )}

      {/* Groups list header + refresh button */}
      <div className="bg-white p-5 rounded-3xl shadow-sm border border-slate-100">
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-indigo-100 text-indigo-600 rounded-2xl">
              <Layers className="w-6 h-6" />
            </div>
            <div>
              <h3 className="font-black text-slate-800 text-base">
                المجاميع المسجلة ({groups.length})
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                اضغط على بطاقة المجموعة لعرض/إخفاء خيارات الترحيل والإعدادات التفصيلية
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={refreshDeaconCounts}
            disabled={refreshingCounts}
            className="px-3.5 py-2 bg-slate-100 hover:bg-slate-200 text-slate-700 rounded-xl text-xs font-bold flex items-center gap-2 transition-colors disabled:opacity-50"
            title="تحديث أعداد الشمامسة"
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
          <div className="col-span-full p-10 text-center text-slate-500 bg-white rounded-3xl border border-dashed border-slate-200">
            <Layers className="w-10 h-10 mx-auto text-slate-300 mb-2" />
            <p className="font-bold">لا توجد مجاميع مسجلة حتى الآن.</p>
            <p className="text-xs mt-1">اضغط على «إضافة مجموعة جديدة» لإنشاء أول خورس.</p>
          </div>
        )}

        {groups.map((g) => {
          const isActiveGroup = g.id === activeGroupId;
          const isExpanded = expandedCardId === g.id;
          const migration = migrationState[g.id];

          return (
            <div
              key={g.id}
              className={`bg-white rounded-3xl border-2 shadow-sm overflow-hidden transition-all ${
                isActiveGroup
                  ? 'border-indigo-500 ring-2 ring-indigo-100'
                  : g.active === false
                  ? 'border-slate-200 opacity-75'
                  : 'border-slate-100'
              }`}
            >
              {/* Card header */}
              <div className="p-5">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      className="w-12 h-12 rounded-2xl flex items-center justify-center text-2xl shrink-0 shadow-xs"
                      style={{ backgroundColor: (g.color || '#4f46e5') + '22' }}
                    >
                      <span>{g.icon || '🕊️'}</span>
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <h3 className="font-black text-slate-800 text-base truncate">{g.name}</h3>
                        {isActiveGroup && (
                          <span className="px-2 py-0.5 bg-indigo-100 text-indigo-700 text-[10px] font-black rounded-full flex items-center gap-1">
                            <Crown className="w-3 h-3" /> نشطة حالياً
                          </span>
                        )}
                        {g.id === 'main' && (
                          <span className="px-2 py-0.5 bg-amber-100 text-amber-700 text-[10px] font-black rounded-full">
                            افتراضية
                          </span>
                        )}
                        {g.active === false && (
                          <span className="px-2 py-0.5 bg-rose-100 text-rose-700 text-[10px] font-black rounded-full">
                            متوقفة
                          </span>
                        )}
                      </div>
                      {g.description ? (
                        <p className="text-xs text-slate-500 mt-1 line-clamp-2">{g.description}</p>
                      ) : (
                        <p className="text-xs text-slate-400 mt-1 italic">لا يوجد وصف</p>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      onClick={() => handleEdit(g)}
                      className="p-2 text-blue-600 hover:bg-blue-50 rounded-xl transition-colors"
                      title="تعديل"
                    >
                      <Edit3 className="w-4 h-4" />
                    </button>
                    <button
                      onClick={() => handleDelete(g)}
                      className="p-2 text-rose-600 hover:bg-rose-50 rounded-xl transition-colors"
                      title="حذف"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>

                {/* Quick stats row */}
                <div className="flex flex-wrap items-center gap-2 mt-4">
                  <span className="inline-flex items-center gap-1 px-2.5 py-1 bg-slate-100 text-slate-700 text-xs font-bold rounded-lg">
                    <Users className="w-3.5 h-3.5" />
                    {deaconCounts[g.id] || 0} شماس
                  </span>
                  {g.settings && (
                    <>
                      <span className="px-2.5 py-1 bg-emerald-50 text-emerald-700 text-xs font-bold rounded-lg border border-emerald-100">
                        {g.settings.monthlySubscriptionAmount ?? 30} ج اشتراك
                      </span>
                      <span className="px-2.5 py-1 bg-blue-50 text-blue-700 text-xs font-bold rounded-lg border border-blue-100">
                        +{g.settings.subscriptionPoints ?? 300} نقطة
                      </span>
                      {g.settings.enableInterGroupCompetitions !== false && (
                        <span className="px-2.5 py-1 bg-purple-50 text-purple-700 text-xs font-bold rounded-lg border border-purple-100">
                          مسابقات مشتركة
                        </span>
                      )}
                    </>
                  )}
                </div>

                {/* Action buttons row */}
                <div className="flex flex-wrap items-center gap-2 mt-4 pt-4 border-t border-slate-100">
                  {/* Set as active */}
                  <button
                    onClick={() => switchGroup(g.id)}
                    disabled={isActiveGroup}
                    className={`px-3.5 py-2 rounded-xl text-xs font-bold flex items-center gap-1.5 transition-colors disabled:opacity-50 disabled:cursor-not-allowed ${
                      isActiveGroup
                        ? 'bg-indigo-100 text-indigo-700'
                        : 'bg-indigo-600 hover:bg-indigo-700 text-white'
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
                        ? 'bg-emerald-50 text-emerald-700 border-emerald-200 hover:bg-emerald-100'
                        : 'bg-white text-slate-600 border-slate-200 hover:bg-slate-50'
                    }`}
                  >
                    {g.active === false ? 'تفعيل' : 'إيقاف مؤقت'}
                  </button>

                  {/* Expand migration / details */}
                  <button
                    onClick={() => setExpandedCardId(isExpanded ? null : g.id)}
                    className="px-3.5 py-2 rounded-xl text-xs font-bold bg-slate-100 text-slate-700 hover:bg-slate-200 transition-colors flex items-center gap-1.5"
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
                <div className="bg-slate-50 border-t border-slate-200 p-5 space-y-3">
                  <div className="flex items-center justify-between gap-2 flex-wrap">
                    <div className="flex items-center gap-2">
                      <Database className="w-4 h-4 text-indigo-600" />
                      <h4 className="font-black text-slate-800 text-xs">
                        ترحيل البيانات القديمة إلى هذه المجموعة
                      </h4>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleMigration(g)}
                      disabled={migration?.running}
                      className="px-3.5 py-2 bg-indigo-600 hover:bg-indigo-700 text-white rounded-xl text-xs font-bold flex items-center gap-1.5 disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
                    >
                      {migration?.running ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <Database className="w-3.5 h-3.5" />
                      )}
                      {migration?.running ? 'جاري الترحيل...' : 'بدء الترحيل'}
                    </button>
                  </div>

                  <p className="text-[11px] text-slate-500 leading-relaxed">
                    يقوم بفحص كل مجموعة بيانات وإضافة حقل <code className="px-1 bg-slate-200 rounded font-mono">groupId</code> بقيمة هذه المجموعة
                    ({g.id}) للسجلات القديمة التي لا تحتوي على الحقل فقط — لا يُعيد الكتابة على البيانات الموجودة.
                  </p>

                  {/* Migration results */}
                  {migration?.results && migration.results.length > 0 && (
                    <div className="bg-white rounded-2xl border border-slate-200 overflow-hidden">
                      <div className="grid grid-cols-1 divide-y divide-slate-100">
                        {migration.results.map((r) => (
                          <div
                            key={r.collectionName}
                            className="flex items-center justify-between px-3.5 py-2.5 text-xs"
                          >
                            <span className="font-mono font-bold text-slate-700">{r.collectionName}</span>
                            <div className="flex items-center gap-2">
                              {r.status === 'pending' && (
                                <span className="text-slate-400 text-[10px] font-bold">في الانتظار</span>
                              )}
                              {r.status === 'running' && (
                                <span className="text-amber-600 text-[10px] font-bold flex items-center gap-1">
                                  <Loader2 className="w-3 h-3 animate-spin" /> جاري...
                                </span>
                              )}
                              {r.status === 'done' && (
                                <span className="text-emerald-700 text-[10px] font-bold flex items-center gap-1">
                                  <Check className="w-3 h-3" /> {r.backfilled} تم ترحيلهم
                                </span>
                              )}
                              {r.status === 'error' && (
                                <span className="text-rose-600 text-[10px] font-bold flex items-center gap-1">
                                  <AlertCircle className="w-3 h-3" /> خطأ
                                </span>
                              )}
                            </div>
                          </div>
                        ))}
                      </div>
                      {!migration.running && (
                        <div className="px-3.5 py-2 bg-slate-50 border-t border-slate-100 text-[11px] font-bold text-slate-600">
                          إجمالي السجلات المُرحّلة:{' '}
                          {migration.results.reduce((sum, r) => sum + r.backfilled, 0)} سجل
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
      <div className="bg-white rounded-3xl shadow-sm border border-slate-100 overflow-hidden">
        <div className="p-5 border-b border-slate-100 flex items-center gap-3">
          <div className="p-3 bg-purple-100 text-purple-700 rounded-2xl">
            <Shield className="w-5 h-5" />
          </div>
          <div>
            <h3 className="font-black text-slate-800 text-base">إدارة صلاحيات المجموعات</h3>
            <p className="text-xs text-slate-500 mt-0.5">
              حدد لكل أدمن / خادم المجاميع التي يمكنه إدارتها (تُحفظ في حقل <code className="px-1 bg-slate-100 rounded font-mono">adminOfGroupIds</code> على ملف المستخدم)
            </p>
          </div>
        </div>

        {admins.length === 0 ? (
          <div className="p-8 text-center text-slate-500 text-sm">
            لا يوجد أدمن / خادم مسجل لعرض صلاحياته.
          </div>
        ) : (
          <div className="divide-y divide-slate-100">
            {admins.map((admin) => {
              const managedIds: string[] = Array.isArray(admin.adminOfGroupIds)
                ? admin.adminOfGroupIds
                : [];

              return (
                <div key={admin.id} className="p-4 md:p-5">
                  <div className="flex items-center justify-between gap-3 mb-3 flex-wrap">
                    <div className="flex items-center gap-3">
                      <div className="w-10 h-10 rounded-full bg-gradient-to-tr from-indigo-500 to-purple-500 text-white flex items-center justify-center font-bold text-sm">
                        {admin.fullName?.charAt(0) || '؟'}
                      </div>
                      <div>
                        <p className="font-bold text-slate-800 text-sm">{admin.fullName || admin.username}</p>
                        <p className="text-[11px] text-slate-500">
                          <span
                            className={`px-1.5 py-0.5 rounded-full text-[10px] font-bold ${
                              admin.role === 'admin'
                                ? 'bg-indigo-100 text-indigo-700'
                                : 'bg-purple-100 text-purple-700'
                            }`}
                          >
                            {admin.role === 'admin' ? 'أدمن' : 'خادم (مساعد)'}
                          </span>{' '}
                          <span dir="ltr" className="font-mono">@{admin.username}</span>
                        </p>
                      </div>
                    </div>
                    <span className="text-[11px] font-bold text-slate-500">
                      يدير {managedIds.length} مجموعة
                    </span>
                  </div>

                  {groups.length === 0 ? (
                    <p className="text-[11px] text-slate-400 italic">لا توجد مجاميع مسجلة.</p>
                  ) : (
                    <div className="grid grid-cols-2 md:grid-cols-3 gap-2">
                      {groups.map((g) => {
                        const checked = managedIds.includes(g.id);
                        return (
                          <label
                            key={g.id}
                            className={`flex items-center gap-2 p-2.5 rounded-xl border cursor-pointer transition-colors ${
                              checked
                                ? 'bg-indigo-50 border-indigo-200'
                                : 'bg-slate-50 border-slate-200 hover:bg-slate-100'
                            }`}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              onChange={() => toggleAdminGroup(admin, g.id)}
                              className="w-4 h-4 accent-indigo-600 cursor-pointer"
                            />
                            <span className="text-base">{g.icon || '🕊️'}</span>
                            <span className="text-xs font-bold text-slate-700 truncate">{g.name}</span>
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
