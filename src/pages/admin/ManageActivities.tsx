import React, { useState, useEffect } from 'react';
import { collection, onSnapshot, addDoc, deleteDoc, doc, updateDoc, getDocs, query, where } from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { Activity, Plus, Trash2, Loader2, Check, X, Sparkles, Edit3, Copy, ArrowLeft, XCircle } from 'lucide-react';
import { STANDARD_CHURCH_ACTIVITIES } from '../../utils/defaultActivities';
import { useGroup } from '../../contexts/GroupContext';
import { Group } from '../../types';

export const ManageActivities = () => {
  const { activeGroupId, activeGroup } = useGroup();
  const [activities, setActivities] = useState<any[]>([]);
  const [loading, setLoading] = useState(false);
  const [seeding, setSeeding] = useState(false);
  const [seedSuccess, setSeedSuccess] = useState('');
  const [errorMsg, setErrorMsg] = useState('');
  
  const [name, setName] = useState('');
  const [points, setPoints] = useState('10');
  const [category, setCategory] = useState<'liturgy' | 'confession' | 'hymns' | 'service' | 'other'>('liturgy');
  const [requiresApproval, setRequiresApproval] = useState(false);

  // Inline-edit state for defaultPoints on each activity card.
  const [editingPointsId, setEditingPointsId] = useState<string | null>(null);
  const [editingPointsValue, setEditingPointsValue] = useState('');

  // "Copy activities from another group" modal state.
  const [showCopyModal, setShowCopyModal] = useState(false);
  const [otherGroups, setOtherGroups] = useState<Group[]>([]);
  const [copyTargetId, setCopyTargetId] = useState<string | null>(null);
  const [copying, setCopying] = useState(false);

  const CATEGORIES: { key: 'liturgy' | 'confession' | 'hymns' | 'service' | 'other'; label: string; icon: string }[] = [
    { key: 'liturgy', label: 'قداسات', icon: '⛪' },
    { key: 'hymns', label: 'ألحان', icon: '🎵' },
    { key: 'confession', label: 'اعتراف', icon: '🕊️' },
    { key: 'service', label: 'خدمة', icon: '🤝' },
    { key: 'other', label: 'أخرى', icon: '📋' },
  ];

  useEffect(() => {
    if (!activeGroupId) return;
    const unsub = onSnapshot(
      query(collection(db, 'activity_types'), where('groupId', '==', activeGroupId)),
      (snapshot) => {
        const data = snapshot.docs.map(doc => ({ id: doc.id, ...doc.data() }));
        setActivities(data);
      }
    );
    return () => unsub();
  }, [activeGroupId]);

  // Load the list of OTHER groups (excluding the active one) when the
  // copy-from-group modal is opened, so the admin can pick a source group.
  useEffect(() => {
    if (!showCopyModal) return;
    const unsub = onSnapshot(collection(db, 'groups'), (snap) => {
      const list = snap.docs
        .map(d => ({ id: d.id, ...(d.data() as Omit<Group, 'id'>) }))
        .filter(g => g.id !== activeGroupId && g.active !== false);
      list.sort((a, b) => (a.name || '').localeCompare(b.name || '', 'ar'));
      setOtherGroups(list);
    });
    return () => unsub();
  }, [showCopyModal, activeGroupId]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setLoading(true);
    setErrorMsg('');
    try {
      await addDoc(collection(db, 'activity_types'), { 
        name: name.trim(),
        defaultPoints: parseInt(points) || 0,
        category,
        active: true,
        requiresApproval,
        groupId: activeGroupId
      });
      setName('');
      setPoints('10');
      setCategory('liturgy');
      setRequiresApproval(false);
    } catch (error: any) {
      console.error(error);
      setErrorMsg('تعذر إضافة النشاط: ' + (error?.message || 'خطأ غير معروف'));
    } finally {
      setLoading(false);
    }
  };

  const handleSeedDefaults = async () => {
    if (!window.confirm('هل تريد إضافة حزمة الأنشطة والقداسات الكنسية الثابتة (قداس الجمعة، قداس الأحد، قداسات وسط الأسبوع، حصص الألحان، والاعتراف)؟')) return;
    setSeeding(true);
    setErrorMsg('');
    try {
      // Only check for duplicates WITHIN the current group — activities with
      // the same name in OTHER groups must not block seeding here.
      const snap = await getDocs(query(collection(db, 'activity_types'), where('groupId', '==', activeGroupId)));
      const existingNames = new Set(snap.docs.map(d => d.data().name?.trim()));

      let addedCount = 0;
      for (const act of STANDARD_CHURCH_ACTIVITIES) {
        if (!existingNames.has(act.name.trim())) {
          await addDoc(collection(db, 'activity_types'), { ...act, groupId: activeGroupId });
          addedCount++;
        }
      }

      setSeedSuccess(`تمت إضافة ${addedCount} نشاط بنجاح!`);
      setTimeout(() => setSeedSuccess(''), 3500);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('حدث خطأ أثناء إضافة الأنشطة: ' + (err?.message || 'خطأ غير معروف'));
    } finally {
      setSeeding(false);
    }
  };

  // Inline-edit `defaultPoints` — invoked on Enter / blur.
  const handleUpdatePoints = async (id: string) => {
    const newPoints = parseInt(editingPointsValue);
    if (isNaN(newPoints) || newPoints < 0) {
      setErrorMsg('قيمة النقاط غير صالحة');
      return;
    }
    try {
      await updateDoc(doc(db, 'activity_types', id), { defaultPoints: newPoints });
      setEditingPointsId(null);
      setErrorMsg('');
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر تحديث النقاط: ' + (err?.message || 'خطأ غير معروف'));
    }
  };

  // Copy every activity from a source group into the current one. Activities
  // whose name already exists in the current group are skipped (no duplicates).
  const handleCopyFromGroup = async () => {
    if (!copyTargetId) return;
    setCopying(true);
    setErrorMsg('');
    try {
      const snap = await getDocs(query(collection(db, 'activity_types'), where('groupId', '==', copyTargetId)));
      if (snap.empty) {
        setErrorMsg('لا توجد أنشطة في المجموعة المختارة.');
        return;
      }
      const currentSnap = await getDocs(query(collection(db, 'activity_types'), where('groupId', '==', activeGroupId)));
      const existingNames = new Set(currentSnap.docs.map(d => d.data().name?.trim()));

      let added = 0;
      for (const d of snap.docs) {
        const data = d.data() as any;
        if (existingNames.has(data.name?.trim())) continue;
        await addDoc(collection(db, 'activity_types'), {
          name: data.name,
          defaultPoints: data.defaultPoints ?? 0,
          category: data.category ?? 'other',
          active: data.active ?? true,
          requiresApproval: data.requiresApproval ?? false,
          groupId: activeGroupId,
        });
        added++;
      }
      setSeedSuccess(`تم نسخ ${added} نشاط من المجموعة المختارة!`);
      setTimeout(() => setSeedSuccess(''), 3500);
      setShowCopyModal(false);
      setCopyTargetId(null);
    } catch (err: any) {
      console.error(err);
      setErrorMsg('تعذر نسخ الأنشطة: ' + (err?.message || 'خطأ غير معروف'));
    } finally {
      setCopying(false);
    }
  };

  const handleDelete = async (id: string) => {
    if (confirm('هل أنت متأكد من حذف هذا النشاط؟')) {
      setErrorMsg('');
      try {
        await deleteDoc(doc(db, 'activity_types', id));
      } catch (error: any) {
        console.error(error);
        setErrorMsg('تعذر حذف النشاط: ' + (error?.message || 'خطأ غير معروف'));
      }
    }
  };

  const toggleActive = async (id: string, current: boolean) => {
    setErrorMsg('');
    try {
      await updateDoc(doc(db, 'activity_types', id), { active: !current });
    } catch (error: any) {
      console.error(error);
      setErrorMsg('تعذر تحديث حالة النشاط: ' + (error?.message || 'خطأ غير معروف'));
    }
  };

  return (
    <div className="space-y-6">
      <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 mb-6">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-green-100 text-green-600 rounded-2xl">
              <Activity className="w-6 h-6" />
            </div>
            <div>
              <h2 className="text-xl font-bold text-slate-800">إدارة أنواع الأنشطة والقداسات</h2>
              <p className="text-xs text-slate-500 mt-0.5">
                تحديد القداسات الأسبوعية، قداسات وسط الأسبوع، وحصص الألحان والاعترافات
                {activeGroup && <span className="text-indigo-600 font-bold"> · مجموعة: {activeGroup.name}</span>}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setShowCopyModal(true)}
              className="px-4 py-2.5 bg-purple-50 hover:bg-purple-100 text-purple-700 border border-purple-200 rounded-2xl text-xs font-bold flex items-center gap-2 transition-colors shadow-xs"
              title="نسخ جميع الأنشطة من مجموعة (خورس) أخرى — مفيد عند بدء خورس جديد"
            >
              <Copy className="w-4 h-4 text-purple-600" />
              نسخ الأنشطة من مجموعة أخرى
            </button>
            <button
              type="button"
              onClick={handleSeedDefaults}
              disabled={seeding}
              className="px-4 py-2.5 bg-indigo-50 hover:bg-indigo-100 text-indigo-700 border border-indigo-200 rounded-2xl text-xs font-bold flex items-center gap-2 transition-colors disabled:opacity-50 shadow-xs"
            >
              {seeding ? <Loader2 className="w-4 h-4 animate-spin text-indigo-600" /> : <Sparkles className="w-4 h-4 text-indigo-600" />}
              إضافة حزمة القداسات والأنشطة الافتراضية
            </button>
          </div>
        </div>

        {seedSuccess && (
          <div className="mb-4 p-3 bg-emerald-50 text-emerald-800 rounded-2xl border border-emerald-200 text-xs font-bold text-center">
            {seedSuccess}
          </div>
        )}

        {errorMsg && (
          <div className="mb-4 p-3 bg-rose-50 text-rose-800 rounded-2xl border border-rose-200 text-xs font-bold flex items-center gap-2">
            <XCircle className="w-4 h-4 shrink-0" />
            <span>{errorMsg}</span>
          </div>
        )}

        <form onSubmit={handleAdd} className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">اسم النشاط أو القداس</label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="مثال: قداس وسط الأسبوع (الأربعاء)..."
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-green-500"
              />
            </div>

            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">النقاط الافتراضية</label>
              <input
                type="number"
                value={points}
                onChange={(e) => setPoints(e.target.value)}
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-green-500"
              />
            </div>

            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">تصنيف النشاط</label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value as any)}
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-700 focus:outline-none focus:border-green-500"
              >
                <option value="liturgy">قداس إلهي (جمعة / أحد / وسط أسبوع)</option>
                <option value="hymns">حصة ألحان وطقس</option>
                <option value="confession">جلسة سر اعتراف</option>
                <option value="service">خدمة أو نشاط خورس</option>
                <option value="other">نشاط آخر</option>
              </select>
            </div>
          </div>

          <div className="flex items-center justify-between bg-slate-50 p-4 rounded-2xl border border-slate-100">
            <div>
              <p className="font-bold text-slate-800 text-xs">يطلب موافقة الأدمن / الخادم؟</p>
              <p className="text-[11px] text-slate-500">متاح لطلب الشماس بنفسه من لوحته ويحتاج تأكيد الخادم لاحتساب النقاط (مثل قداسات وسط الأسبوع وجلسات الاعتراف)</p>
            </div>
            <label className="relative inline-flex items-center cursor-pointer">
              <input type="checkbox" checked={requiresApproval} onChange={() => setRequiresApproval(!requiresApproval)} className="sr-only peer" />
              <div className="w-11 h-6 bg-slate-200 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-green-500"></div>
            </label>
          </div>
          
          <button
            type="submit"
            disabled={loading || !name.trim()}
            className="w-full bg-green-600 hover:bg-green-700 text-white px-6 py-3 rounded-2xl font-bold text-xs flex items-center justify-center gap-2 disabled:opacity-50 transition-colors shadow-sm"
          >
            {loading ? <Loader2 className="w-4 h-4 animate-spin" /> : <Plus className="w-4 h-4" />}
            إضافة النشاط
          </button>
        </form>
      </div>

      {activities.length === 0 && (
        <div className="bg-white p-10 rounded-3xl border border-dashed border-slate-300 text-center">
          <Activity className="w-10 h-10 mx-auto text-slate-400 mb-3" />
          <p className="text-sm font-bold text-slate-500">لا توجد أنشطة في هذه المجموعة بعد.</p>
          <p className="text-xs text-slate-400 mt-1">استخدم زر «إضافة حزمة القداسات الافتراضية» أو انسخ من مجموعة أخرى للبدء.</p>
        </div>
      )}

      {CATEGORIES.map(cat => {
        const items = activities.filter(a => (a.category || 'other') === cat.key);
        if (items.length === 0) return null;
        return (
          <div key={cat.key} className="space-y-3">
            <div className="flex items-center gap-2 px-1">
              <span className="text-lg">{cat.icon}</span>
              <h3 className="font-black text-slate-700 text-sm">{cat.label}</h3>
              <span className="text-xs text-slate-400 font-bold">({items.length})</span>
              <div className="flex-1 h-px bg-slate-200 mr-2" />
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {items.map(activity => (
                <div key={activity.id} className={`bg-white p-5 rounded-3xl border ${activity.active ? 'border-slate-100' : 'border-red-200 bg-slate-50 opacity-75'} shadow-sm flex flex-col justify-between gap-3 transition-colors`}>
                  <div className="flex items-start justify-between">
                    <div className="flex-1">
                      <h3 className="font-bold text-slate-800 text-base">{activity.name}</h3>
                      <div className="flex gap-2 mt-2 flex-wrap">
                        {editingPointsId === activity.id ? (
                          <input
                            autoFocus
                            type="number"
                            value={editingPointsValue}
                            onChange={(e) => setEditingPointsValue(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') handleUpdatePoints(activity.id);
                              if (e.key === 'Escape') setEditingPointsId(null);
                            }}
                            onBlur={() => handleUpdatePoints(activity.id)}
                            className="w-20 px-2 py-1 bg-white border-2 border-blue-400 rounded-lg text-xs font-bold text-slate-800 focus:outline-none"
                          />
                        ) : (
                          <button
                            type="button"
                            onClick={() => {
                              setEditingPointsId(activity.id);
                              setEditingPointsValue(String(activity.defaultPoints ?? 0));
                            }}
                            className="px-2.5 py-1 bg-blue-50 text-blue-700 text-xs font-bold rounded-lg border border-blue-100 hover:bg-blue-100 transition-colors inline-flex items-center gap-1"
                            title="اضغط لتعديل النقاط"
                          >
                            +{activity.defaultPoints} نقطة
                            <Edit3 className="w-3 h-3 opacity-60" />
                          </button>
                        )}
                        {activity.requiresApproval && (
                          <span className="px-2.5 py-1 bg-amber-50 text-amber-800 text-xs font-bold rounded-lg border border-amber-200">
                            طلب بموافقة الخادم
                          </span>
                        )}
                        {activity.category && (
                          <span className="px-2.5 py-1 bg-slate-100 text-slate-600 text-xs font-bold rounded-lg">
                            {activity.category === 'liturgy' ? 'قداس إلهي' :
                             activity.category === 'confession' ? 'سر اعتراف' :
                             activity.category === 'hymns' ? 'حصة ألحان' :
                             activity.category === 'service' ? 'خدمة خورس' : 'عام'}
                          </span>
                        )}
                      </div>
                    </div>
                    <button
                      onClick={() => handleDelete(activity.id)}
                      className="p-2 text-slate-400 hover:text-red-600 hover:bg-red-50 rounded-xl transition-colors"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>

                  <div className="pt-3 border-t border-slate-100 mt-1 flex items-center justify-between">
                    <button
                      onClick={() => toggleActive(activity.id, activity.active)}
                      className={`text-xs font-bold flex items-center gap-1.5 ${activity.active ? 'text-slate-500 hover:text-red-600' : 'text-green-600'}`}
                    >
                      {activity.active ? <><X className="w-3.5 h-3.5"/> إيقاف النشاط مؤقتاً</> : <><Check className="w-3.5 h-3.5"/> تفعيل النشاط</>}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        );
      })}

      {/* Copy-from-another-group modal */}
      {showCopyModal && (
        <div className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4" onClick={() => !copying && setShowCopyModal(false)}>
          <div className="bg-white rounded-3xl max-w-md w-full p-6 shadow-2xl" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between mb-4">
              <h3 className="font-black text-slate-800 text-base flex items-center gap-2">
                <Copy className="w-5 h-5 text-purple-600" />
                نسخ الأنشطة من مجموعة أخرى
              </h3>
              <button
                type="button"
                onClick={() => !copying && setShowCopyModal(false)}
                className="text-slate-400 hover:text-slate-600 p-1"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <p className="text-xs text-slate-500 mb-4">
              اختر المجموعة التي تريد نسخ أنشطتها إلى المجموعة الحالية (<span className="font-bold text-indigo-700">{activeGroup?.name || 'المجموعة الحالية'}</span>). سيتم تجاوز الأنشطة التي تحمل نفس الاسم لتجنب التكرار.
            </p>
            {otherGroups.length === 0 ? (
              <p className="text-xs text-slate-400 text-center py-6">لا توجد مجاميع أخرى متاحة.</p>
            ) : (
              <div className="space-y-2 max-h-64 overflow-y-auto">
                {otherGroups.map(g => (
                  <button
                    key={g.id}
                    type="button"
                    onClick={() => setCopyTargetId(g.id)}
                    className={`w-full text-right px-4 py-3 rounded-2xl border text-xs font-bold transition-colors flex items-center justify-between ${copyTargetId === g.id ? 'border-purple-400 bg-purple-50 text-purple-700' : 'border-slate-200 hover:bg-slate-50 text-slate-700'}`}
                  >
                    <span className="flex items-center gap-2">
                      {g.icon && <span className="text-base">{g.icon}</span>}
                      <span>{g.name}</span>
                    </span>
                    {copyTargetId === g.id && <Check className="w-4 h-4 text-purple-600" />}
                  </button>
                ))}
              </div>
            )}
            <div className="flex justify-end gap-3 mt-5">
              <button
                type="button"
                onClick={() => !copying && setShowCopyModal(false)}
                className="px-5 py-2.5 rounded-xl border border-slate-200 text-slate-600 text-xs font-bold hover:bg-slate-50 transition-colors"
              >
                إلغاء
              </button>
              <button
                type="button"
                onClick={handleCopyFromGroup}
                disabled={!copyTargetId || copying}
                className="px-5 py-2.5 rounded-xl bg-purple-600 hover:bg-purple-700 text-white text-xs font-bold shadow-md flex items-center gap-2 transition-colors disabled:opacity-50"
              >
                {copying ? <Loader2 className="w-4 h-4 animate-spin" /> : <ArrowLeft className="w-4 h-4" />}
                بدء النسخ
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

