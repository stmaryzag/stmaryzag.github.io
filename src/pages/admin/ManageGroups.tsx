// ============================================================================
// ManageGroups — Admin page for managing the church khoruses (الخوارس).
//
// SINGLE SOURCE OF TRUTH: the Firestore `groups` collection. (The old
// dual-collection mirror `chorus_groups` + `groups` was removed — partial
// writes used to fail silently under the security rules, which made group
// creation "complex and broken".)
//
// The church uses exactly three khoruses: الحادي عشر / الثاني عشر /
// الثالث عشر — one click on «تهيئة الخوارس الثلاثة» creates them, idempotent.
// Admins can also add / edit / delete / deactivate any khorus, set the
// active khorus, and see live member counts.
// ============================================================================

import React, { useState, useEffect, useMemo } from 'react';
import {
  collection, onSnapshot, doc, updateDoc, deleteDoc, setDoc, query, where,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import { initDefaultChoruses } from '../../lib/chorusHelper';
import { ChorusGroup, UserData } from '../../types';
import {
  Layers, Plus, Trash2, Loader2, Edit3, Check, Users,
  Settings, Sparkles, X, RefreshCw, AlertCircle, CheckCircle2, Wand2,
} from 'lucide-react';

// Quick emoji set for chorus icons.
const ICON_CHOICES: string[] = [
  '🕊️', '⛪', '🎵', '🕯️', '📖', '✨',
  '🎼', '🎺', '🪶', '🌟', '🛐', '🙏',
];

// Default hex palette offered in the color picker.
const COLOR_PALETTE: string[] = [
  '#3B82F6', '#8B5CF6', '#EC4899', '#F59E0B',
  '#10B981', '#06B6D4', '#F43F5E', '#6366F1',
];

export const ManageGroups = () => {
  const { activeGroupId, switchGroup } = useGroup();

  // -------------------------------------------------------------------
  // State
  // -------------------------------------------------------------------
  const [groups, setGroups] = useState<ChorusGroup[]>([]);
  const [chorusAdmins, setChorusAdmins] = useState<UserData[]>([]);
  const [servants, setServants] = useState<UserData[]>([]);
  const [loadError, setLoadError] = useState('');
  const [memberCounts, setMemberCounts] = useState<Record<string, number>>({});

  // Form state
  const [showForm, setShowForm] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);

  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [code, setCode] = useState('');
  const [order, setOrder] = useState<number | ''>('');
  const [color, setColor] = useState('#8B5CF6');
  const [icon, setIcon] = useState('🕊️');
  const [active, setActive] = useState(true);
  const [adminIds, setAdminIds] = useState<string[]>([]);
  const [servantIds, setServantIds] = useState<string[]>([]);
  const [monthlySubscriptionAmount, setMonthlySubscriptionAmount] = useState('30');
  const [subscriptionPoints, setSubscriptionPoints] = useState('300');
  const [afteqadCallPoints, setAfetqadCallPoints] = useState('50');
  const [enableInterGroupCompetitions, setEnableInterGroupCompetitions] = useState(true);

  const [saving, setSaving] = useState(false);
  const [bootstrapping, setBootstrapping] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  // -------------------------------------------------------------------
  // Live subscriptions — the single `groups` collection + staff users
  // -------------------------------------------------------------------
  useEffect(() => {
    const unsub = onSnapshot(
      collection(db, 'groups'),
      (snap) => {
        const list: ChorusGroup[] = snap.docs.map((d) => ({
          id: d.id,
          ...(d.data() as Omit<ChorusGroup, 'id'>),
        }));
        // khoruses (ordered) first, then any other group by name.
        list.sort((a, b) => {
          if (typeof a.order === 'number' && typeof b.order === 'number') return a.order - b.order;
          if (typeof a.order === 'number') return -1;
          if (typeof b.order === 'number') return 1;
          return (a.name || '').localeCompare(b.name || '', 'ar');
        });
        setGroups(list);
        setLoadError('');
      },
      (err) => setLoadError('تعذّر تحميل قائمة الخوارس: ' + (err?.message || '')),
    );
    return () => unsub();
  }, []);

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
      setChorusAdmins(list.filter((u) => u.role === 'chorus_admin'));
      setServants(list.filter((u) => u.role === 'assistant'));
    }, (err) => setLoadError('تعذّر تحميل المستخدمين: ' + (err?.message || '')));
    return () => unsub();
  }, []);

  // -------------------------------------------------------------------
  // Member counts — computed live from the users collection
  // -------------------------------------------------------------------
  useEffect(() => {
    const unsub = onSnapshot(collection(db, 'users'), (snap) => {
      const counts: Record<string, number> = {};
      snap.forEach((d) => {
        const data = d.data() as UserData;
        const gid = data.groupId || 'main';
        counts[gid] = (counts[gid] || 0) + 1;
      });
      setMemberCounts(counts);
    }, (err) => console.warn('users (counts) snapshot error', err));
    return () => unsub();
  }, []);

  // -------------------------------------------------------------------
  // Form helpers
  // -------------------------------------------------------------------
  const nextChorusOrder = (): number => {
    const orders = groups
      .filter((g) => typeof g.order === 'number')
      .map((g) => g.order as number);
    const max = orders.length ? Math.max(...orders) : 10;
    return max + 1;
  };

  const suggestCode = (orderNum: number): string => `chorus_${orderNum}`;

  const resetForm = () => {
    setEditingId(null);
    setName('');
    setDescription('');
    setCode('');
    setOrder('');
    setColor('#8B5CF6');
    setIcon('🕊️');
    setActive(true);
    setAdminIds([]);
    setServantIds([]);
    setMonthlySubscriptionAmount('30');
    setSubscriptionPoints('300');
    setAfetqadCallPoints('50');
    setEnableInterGroupCompetitions(true);
    setShowForm(false);
  };

  const openCreateForm = () => {
    resetForm();
    const nextOrder = nextChorusOrder();
    setOrder(nextOrder);
    setCode(suggestCode(nextOrder));
    setShowForm(true);
    window.scrollTo({ top: 0, behavior: 'smooth' });
  };

  const handleEdit = (g: ChorusGroup) => {
    setEditingId(g.id);
    setName(g.name || '');
    setDescription(g.description || '');
    setCode(g.code || g.id);
    setOrder(typeof g.order === 'number' ? g.order : '');
    setColor(g.color || '#8B5CF6');
    setIcon(g.icon || '🕊️');
    setActive(g.active !== false);
    setAdminIds(Array.isArray(g.adminIds) ? g.adminIds : []);
    setServantIds(Array.isArray(g.servantIds) ? g.servantIds : []);
    setMonthlySubscriptionAmount(String(g.settings?.monthlySubscriptionAmount ?? 30));
    setSubscriptionPoints(String(g.settings?.subscriptionPoints ?? 300));
    setAfetqadCallPoints(String(g.settings?.afteqadCallPoints ?? 50));
    setEnableInterGroupCompetitions(g.settings?.enableInterGroupCompetitions !== false);
    setShowForm(true);
    window.scrollTo({ top: 0, behavior: 'smooth' });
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
      setErrorMsg('يرجى إدخال اسم الخورس');
      return;
    }
    setSaving(true);
    setErrorMsg('');
    setSuccessMsg('');

    try {
      const docId = editingId || (code.trim() || '').trim() || name.trim().replace(/\s+/g, '_').toLowerCase();

      const payload: any = {
        name: name.trim(),
        description: description.trim(),
        code: docId,
        order: typeof order === 'number' ? order : nextChorusOrder(),
        color,
        icon: icon.trim() || '🕊️',
        active,
        adminIds,
        servantIds,
        adminNames: chorusAdmins.filter((a) => adminIds.includes(a.id)).map((a) => a.fullName || a.username),
        servantNames: servants.filter((s) => servantIds.includes(s.id)).map((s) => s.fullName || s.username),
        settings: {
          monthlySubscriptionAmount: Number(monthlySubscriptionAmount) || 30,
          subscriptionPoints: Number(subscriptionPoints) || 300,
          afteqadCallPoints: Number(afteqadCallPoints) || 50,
          enableInterGroupCompetitions,
        },
      };

      if (editingId) {
        await updateDoc(doc(db, 'groups', editingId), payload);
        setSuccessMsg('تم تحديث بيانات الخورس بنجاح ✅');
      } else {
        await setDoc(doc(db, 'groups', docId), {
          ...payload,
          createdAt: new Date().toISOString(),
        });
        setSuccessMsg('تم إنشاء الخورس بنجاح ✅');
      }

      setTimeout(() => setSuccessMsg(''), 3500);
      resetForm();
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر حفظ الخورس: ' + (err?.message || 'خطأ غير معروف'));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (g: ChorusGroup) => {
    if (g.id === 'main') {
      alert('لا يمكن حذف المجموعة الافتراضية (main) — يمكن إيقافها بدلاً من ذلك.');
      return;
    }
    if (
      !window.confirm(
        `هل أنت متأكد من حذف "${g.name}"؟\n\nملاحظة: سيتم حذف تعريف الخورس فقط. بيانات الشمامسة المرتبطة به ستبقى ويمكن نقلهم لخورس آخر من إدارة المستخدمين.`,
      )
    ) {
      return;
    }
    try {
      await deleteDoc(doc(db, 'groups', g.id));
      // Best-effort cleanup of the retired mirror copy (same id).
      try { await deleteDoc(doc(db, 'chorus_groups', g.id)); } catch { /* retired mirror — ignore */ }
      setSuccessMsg('تم حذف الخورس بنجاح');
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر حذف الخورس: ' + (err?.message || ''));
      setTimeout(() => setErrorMsg(''), 4000);
    }
  };

  const toggleActive = async (g: ChorusGroup) => {
    try {
      await updateDoc(doc(db, 'groups', g.id), { active: g.active === false });
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر تحديث حالة الخورس: ' + (err?.message || ''));
      setTimeout(() => setErrorMsg(''), 4000);
    }
  };

  const handleBootstrapDefaults = async () => {
    setBootstrapping(true);
    setErrorMsg('');
    try {
      await initDefaultChoruses();
      setSuccessMsg(
        `تمت تهيئة الخوارس الثلاثة (الحادي عشر / الثاني عشر / الثالث عشر) بنجاح ✅`,
      );
      setTimeout(() => setSuccessMsg(''), 3500);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذّر تهيئة الخوارس الافتراضية: ' + (err?.message || ''));
    } finally {
      setBootstrapping(false);
    }
  };

  const staggerClass = (idx: number) => `stagger-${(idx % 6) + 1}`;

  const visibleGroups = useMemo(() => groups, [groups]);

  // -------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------
  return (
    <div className="space-y-6 max-w-6xl mx-auto">
      {/* Header banner */}
      <div className="card-premium p-6 animate-fade-in-up">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/10 backdrop-blur-md rounded-2xl border border-white/15 animate-float">
              <Layers className="w-7 h-7 text-amber-300" />
            </div>
            <div>
              <span className="badge-glow mb-1">
                <Sparkles className="w-3 h-3" />
                نظام الخوارس
              </span>
              <h2 className="text-xl md:text-2xl font-black text-white mt-1">
                إدارة الخوارس
              </h2>
              <p className="text-xs text-slate-300/80 mt-0.5">
                الخوارس الثلاثة (الحادي عشر / الثاني عشر / الثالث عشر) — إنشاء وتعديل وإسناد الشمامسة
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              type="button"
              onClick={handleBootstrapDefaults}
              disabled={bootstrapping}
              className="btn-glow btn-gold flex items-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed"
              title="إنشاء الخوارس الثلاثة (الحادي عشر / الثاني عشر / الثالث عشر) — آمن للتكرار"
            >
              {bootstrapping ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Wand2 className="w-4 h-4" />
              )}
              تهيئة الخوارس الثلاثة
            </button>
            <button
              type="button"
              onClick={() => (showForm ? resetForm() : openCreateForm())}
              className="btn-glow flex items-center gap-2"
            >
              {showForm ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              {showForm ? 'إغلاق النموذج' : 'إضافة خورس جديد'}
            </button>
          </div>
        </div>
      </div>

      {/* Success / Error / Load notifications */}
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
      {loadError && (
        <div className="card-premium p-4 animate-fade-in-up flex items-center gap-2">
          <AlertCircle className="w-4 h-4 shrink-0 text-amber-400" />
          <span className="text-xs font-bold text-amber-300">{loadError}</span>
        </div>
      )}

      {/* Add / Edit Form */}
      {showForm && (
        <div className="card-premium p-6 animate-fade-in-up space-y-4">
          <div className="flex items-center justify-between border-b border-white/10 pb-3">
            <h3 className="font-black text-white text-base flex items-center gap-2">
              <Edit3 className="w-5 h-5 text-amber-300" />
              {editingId ? 'تعديل بيانات الخورس' : 'إضافة خورس جديد'}
            </h3>
            <button onClick={resetForm} className="text-slate-400 hover:text-white p-1" type="button">
              <X className="w-5 h-5" />
            </button>
          </div>

          <form onSubmit={handleSave} className="space-y-4">
            {/* Row 1: name + code + order */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="md:col-span-1">
                <label className="block text-xs font-bold text-slate-200 mb-1.5">
                  اسم الخورس *
                </label>
                <input
                  type="text"
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="input-premium"
                  placeholder="مثال: الخورس الرابع عشر"
                />
              </div>
              <div>
                <label className="block text-[11px] font-bold text-slate-300 mb-1">
                  الكود (يُستخدم كـ ID)
                </label>
                <input
                  type="text"
                  value={code}
                  onChange={(e) => setCode(e.target.value)}
                  disabled={!!editingId}
                  className="input-premium font-mono disabled:opacity-60"
                  placeholder="chorus_14"
                  dir="ltr"
                />
              </div>
              <div>
                <label className="block text-[11px] font-bold text-slate-300 mb-1">
                  الترتيب
                </label>
                <input
                  type="number"
                  min="1"
                  value={order}
                  onChange={(e) => setOrder(e.target.value === '' ? '' : Number(e.target.value))}
                  className="input-premium"
                  placeholder="14"
                />
              </div>
            </div>

            {/* Row 2: icon + color */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-bold text-slate-200 mb-1.5">أيقونة الخورس</label>
                <div className="flex flex-wrap gap-1.5">
                  {ICON_CHOICES.map((ic) => (
                    <button
                      key={ic}
                      type="button"
                      onClick={() => setIcon(ic)}
                      className={`w-9 h-9 rounded-lg text-lg flex items-center justify-center transition-all ${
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
              <div>
                <label className="block text-xs font-bold text-slate-200 mb-1.5">لون الخورس</label>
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
            </div>

            {/* Row 3: description */}
            <div>
              <label className="block text-xs font-bold text-slate-200 mb-1.5">وصف مختصر</label>
              <textarea
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                rows={2}
                className="input-premium resize-none"
                placeholder="مثال: خورس يضم شمامسة القداس الأحد"
              />
            </div>

            {/* Active toggle */}
            <div className="flex items-center justify-between bg-white/5 p-3.5 rounded-xl border border-white/10">
              <div>
                <p className="font-bold text-white text-xs">الخورس نشط؟</p>
                <p className="text-[11px] text-slate-400">الخوارس غير النشطة لا تظهر في قائمة التبديل بالهيدر</p>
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

            {/* Settings section */}
            <div className="bg-white/5 border border-white/10 rounded-2xl p-4 space-y-3">
              <div className="flex items-center gap-2 text-slate-200">
                <Settings className="w-4 h-4 text-amber-300" />
                <span className="text-xs font-black">إعدادات الخورس</span>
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
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1">نقاط سداد الاشتراك</label>
                  <input
                    type="number"
                    min="0"
                    value={subscriptionPoints}
                    onChange={(e) => setSubscriptionPoints(e.target.value)}
                    className="input-premium"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-bold text-slate-300 mb-1">نقاط مكالمة أفإقاد</label>
                  <input
                    type="number"
                    min="0"
                    value={afteqadCallPoints}
                    onChange={(e) => setAfetqadCallPoints(e.target.value)}
                    className="input-premium"
                  />
                </div>
              </div>

              <div className="flex items-center justify-between bg-white/5 p-3 rounded-xl border border-white/10">
                <div>
                  <p className="font-bold text-white text-xs">المسابقات الجماعية بين الخوارس؟</p>
                  <p className="text-[11px] text-slate-400">تمكين المنافسة على نقاط هذا الخورس</p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={enableInterGroupCompetitions}
                    onChange={() => setEnableInterGroupCompetitions(!enableInterGroupCompetitions)}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-slate-700 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border after:border-slate-300 after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-amber-500"></div>
                </label>
              </div>
            </div>

            {/* Chorus admins multi-select */}
            <div>
              <label className="block text-[11px] font-bold text-slate-300 mb-1.5">
                أدمن الخورس (مشرفو الخورس)
              </label>
              {chorusAdmins.length === 0 ? (
                <p className="text-[11px] text-slate-500 italic">
                  لا يوجد مستخدمون بدور أدمن خورس — يمكن إنشاؤهم من إدارة المستخدمين باختيار الدور «أدمن خورس».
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

            {/* Servants multi-select */}
            <div>
              <label className="block text-[11px] font-bold text-slate-300 mb-1.5">
                الخدّام (المساعدون)
              </label>
              {servants.length === 0 ? (
                <p className="text-[11px] text-slate-500 italic">
                  لا يوجد مستخدمون بدور مساعد — يمكن إنشاؤهم من إدارة المستخدمين.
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

            {/* Submit */}
            <button type="submit" disabled={saving} className="btn-glow btn-gold w-full flex items-center justify-center gap-2 !py-3 disabled:opacity-50 disabled:cursor-not-allowed">
              {saving ? (
                <>
                  <Loader2 className="w-5 h-5 animate-spin" />
                  <span>جاري الحفظ...</span>
                </>
              ) : (
                <>
                  <Check className="w-5 h-5" />
                  <span>{editingId ? 'حفظ التعديلات' : 'إنشاء الخورس'}</span>
                </>
              )}
            </button>
          </form>
        </div>
      )}

      {/* Khoruses grid */}
      {visibleGroups.length === 0 && !loadError ? (
        <div className="card-premium p-10 text-center animate-fade-in-up">
          <Layers className="w-14 h-14 mx-auto text-slate-600 mb-4" />
          <p className="text-sm font-bold text-slate-300 mb-2">لا توجد خوارس بعد</p>
          <p className="text-xs text-slate-400 mb-4">
            اضغط «تهيئة الخوارس الثلاثة» لإنشاء الخوارس الثلاثة (الحادي عشر / الثاني عشر / الثالث عشر) جاهزة فوراً.
          </p>
          <button
            type="button"
            onClick={handleBootstrapDefaults}
            disabled={bootstrapping}
            className="btn-glow btn-gold inline-flex items-center gap-2 disabled:opacity-50"
          >
            {bootstrapping ? <Loader2 className="w-4 h-4 animate-spin" /> : <Wand2 className="w-4 h-4" />}
            تهيئة الخوارس الثلاثة
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          {visibleGroups.map((g, idx) => {
            const count = memberCounts[g.id] || 0;
            const isActiveGroup = g.id === activeGroupId;
            const isMain = g.id === 'main';
            return (
              <div
                key={g.id}
                className={`card-premium p-5 animate-fade-in-up ${staggerClass(idx)} ${
                  isActiveGroup ? 'ring-2 ring-amber-400/60' : ''
                }`}
              >
                {/* Card header */}
                <div className="flex items-start justify-between gap-3 mb-3">
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      className="w-12 h-12 rounded-2xl flex items-center justify-center text-2xl shrink-0 border"
                      style={{
                        backgroundColor: `${g.color || '#8B5CF6'}22`,
                        borderColor: `${g.color || '#8B5CF6'}55`,
                      }}
                    >
                      {g.icon || '🕊️'}
                    </div>
                    <div className="min-w-0">
                      <h3 className="font-black text-white text-sm truncate">{g.name}</h3>
                      <p className="text-[11px] text-slate-400 font-mono truncate" dir="ltr">
                        {g.code || g.id}
                      </p>
                    </div>
                  </div>
                  <div className="flex flex-col items-end gap-1 shrink-0">
                    {isActiveGroup && (
                      <span className="badge-glow !py-0.5 !text-[10px]">
                        <Check className="w-3 h-3" />
                        النشط
                      </span>
                    )}
                    <span
                      className={`text-[10px] font-bold px-2 py-0.5 rounded-full ${
                        g.active === false
                          ? 'bg-slate-500/20 text-slate-300'
                          : 'bg-emerald-500/20 text-emerald-300'
                      }`}
                    >
                      {g.active === false ? 'موقوف' : 'نشط'}
                    </span>
                  </div>
                </div>

                {/* Description */}
                {g.description && (
                  <p className="text-[11px] text-slate-400 leading-relaxed line-clamp-2 mb-3">
                    {g.description}
                  </p>
                )}

                {/* Stats */}
                <div className="grid grid-cols-2 gap-2 mb-4">
                  <div className="bg-white/5 rounded-xl p-2.5 text-center border border-white/10">
                    <p className="text-lg font-black text-white">{count}</p>
                    <p className="text-[10px] text-slate-400 flex items-center justify-center gap-1">
                      <Users className="w-3 h-3" />
                      أعضاء
                    </p>
                  </div>
                  <div className="bg-white/5 rounded-xl p-2.5 text-center border border-white/10">
                    <p className="text-lg font-black text-white">{g.settings?.monthlySubscriptionAmount ?? 30}</p>
                    <p className="text-[10px] text-slate-400">اشتراك شهري (ج.م)</p>
                  </div>
                </div>

                {/* Actions */}
                <div className="flex items-center gap-1.5 flex-wrap">
                  {!isActiveGroup && (
                    <button
                      type="button"
                      onClick={() => switchGroup(g.id)}
                      className="btn-glow !py-1.5 !px-3 text-[11px] flex items-center gap-1.5"
                      title="تعيين كخورس نشط"
                    >
                      <Check className="w-3.5 h-3.5" />
                      تعيين كنشط
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => handleEdit(g)}
                    className="p-2 rounded-xl bg-white/5 hover:bg-white/10 border border-white/10 text-slate-300 hover:text-white transition-all"
                    title="تعديل"
                  >
                    <Edit3 className="w-4 h-4" />
                  </button>
                  <button
                    type="button"
                    onClick={() => toggleActive(g)}
                    className={`p-2 rounded-xl border transition-all ${
                      g.active === false
                        ? 'bg-emerald-500/15 border-emerald-400/30 text-emerald-300'
                        : 'bg-white/5 hover:bg-white/10 border-white/10 text-slate-300 hover:text-white'
                    }`}
                    title={g.active === false ? 'تفعيل' : 'إيقاف مؤقت'}
                  >
                    {g.active === false ? <RefreshCw className="w-4 h-4" /> : <X className="w-4 h-4" />}
                  </button>
                  {!isMain && (
                    <button
                      type="button"
                      onClick={() => handleDelete(g)}
                      className="p-2 rounded-xl bg-rose-500/10 hover:bg-rose-500/20 border border-rose-400/30 text-rose-300 transition-all"
                      title="حذف"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Info footer */}
      <div className="card-premium p-4 animate-fade-in-up">
        <p className="text-[11px] text-slate-400 leading-relaxed">
          <Sparkles className="w-3.5 h-3.5 inline-block text-amber-300 ml-1" />
          لإسناد شماس لخورس معين: <span className="text-slate-200 font-bold">إدارة المستخدمين ← تعديل الشماس ← حقل «الخورس»</span>.
          الخوارس الثلاثة جاهزة تلقائياً بعد الضغط على «تهيئة الخوارس الثلاثة»، والبيانات (حضور / نقاط / اشتراكات) معزولة تماماً لكل خورس.
        </p>
      </div>
    </div>
  );
};
