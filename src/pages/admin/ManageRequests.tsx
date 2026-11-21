import React, { useState, useEffect, useMemo } from 'react';
import {
  collection, query, where, onSnapshot, doc, updateDoc, setDoc
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { useGroup } from '../../contexts/GroupContext';
import { createAuthUser } from '../../lib/adminAuth';
import {
  CheckCircle, XCircle, Clock, Loader2, Filter, MessageCircle,
  CheckSquare, Square, X, Phone, MapPin, Calendar, GraduationCap,
  FileText, AlertTriangle, Layers, User
} from 'lucide-react';
import clsx from 'clsx';
import { RegistrationRequest } from '../../types';

// ============================================================================
// ManageRequests — review registration requests submitted by prospective
// deacons via the public form. Admins can approve (which provisions a full
// Auth + Firestore user account inside the active group) or reject with an
// optional reason that can be sent through WhatsApp in one click. Supports
// bulk actions, status filtering and per-group isolation.
// ============================================================================

type StatusFilter = 'pending' | 'approved' | 'rejected' | 'all';
type GroupFilter = 'active' | 'all';

const formatRequestAge = (iso?: string): string => {
  if (!iso) return '';
  try {
    const then = new Date(iso).getTime();
    if (Number.isNaN(then)) return '';
    const diff = Math.max(0, Date.now() - then);
    const minutes = Math.floor(diff / 60000);
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);
    if (minutes < 1) return 'الآن';
    if (minutes < 60) return `منذ ${minutes} دقيقة`;
    if (hours < 24) return `منذ ${hours} ساعة`;
    if (days === 1) return 'منذ يوم';
    if (days === 2) return 'منذ يومين';
    if (days <= 10) return `منذ ${days} أيام`;
    return `منذ ${days} يوماً`;
  } catch {
    return '';
  }
};

const generateTempPassword = (): string => {
  // 6-digit numeric password — easy to communicate over WhatsApp.
  return String(Math.floor(100000 + Math.random() * 900000));
};

const sanitizeUsername = (fullName: string, phone: string): string => {
  const base = (fullName || '').trim();
  if (base) {
    const ascii = base.replace(/[^A-Za-z0-9]/g, '').toLowerCase();
    if (ascii) return ascii;
  }
  const digits = (phone || '').replace(/\D/g, '');
  if (digits) return `deacon${digits.slice(-6)}`;
  return `deacon${Date.now().toString().slice(-6)}`;
};

const STATUS_BADGE: Record<string, { label: string; cls: string }> = {
  pending: { label: 'قيد المراجعة', cls: 'bg-amber-100 text-amber-700 border-amber-200' },
  approved: { label: 'تمت الموافقة', cls: 'bg-emerald-100 text-emerald-700 border-emerald-200' },
  rejected: { label: 'مرفوض', cls: 'bg-rose-100 text-rose-700 border-rose-200' },
};

export const ManageRequests = () => {
  const { userData } = useAuth();
  const { activeGroupId, activeGroup } = useGroup();

  const [requests, setRequests] = useState<RegistrationRequest[]>([]);
  const [processingIds, setProcessingIds] = useState<Set<string>>(new Set());
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('pending');
  const [groupFilter, setGroupFilter] = useState<GroupFilter>('active');
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [error, setError] = useState('');
  const [success, setSuccess] = useState('');

  // Reject-with-reason modal state
  const [rejectTarget, setRejectTarget] = useState<RegistrationRequest | null>(null);
  const [rejectReason, setRejectReason] = useState('');
  const [rejectOpenWhatsapp, setRejectOpenWhatsapp] = useState(true);

  // --------------------------------------------------------------
  // Live subscription. We always fetch the active group's requests,
  // OR — when "كل المجموعات" is selected — every request in the
  // system (including legacy records that have no groupId yet).
  // --------------------------------------------------------------
  useEffect(() => {
    setError('');
    const baseRef = groupFilter === 'all'
      ? collection(db, 'registration_requests')
      : query(
          collection(db, 'registration_requests'),
          where('groupId', '==', activeGroupId)
        );
    const unsub = onSnapshot(
      baseRef,
      (snap) => {
        const all = snap.docs.map(d => ({ id: d.id, ...(d.data() as any) } as RegistrationRequest));
        setRequests(all);
      },
      (err) => {
        console.error('ManageRequests: subscription error:', err);
        setError('تعذر تحميل الطلبات.');
      }
    );
    return () => unsub();
  }, [activeGroupId, groupFilter]);

  // Filter by status client-side (avoids needing composite indexes).
  const visibleRequests = useMemo(() => {
    let list = requests;
    if (statusFilter !== 'all') {
      list = list.filter(r => (r.status || 'pending') === statusFilter);
    }
    return [...list].sort((a, b) =>
      new Date(b.createdAt || 0).getTime() - new Date(a.createdAt || 0).getTime()
    );
  }, [requests, statusFilter]);

  const pendingCount = useMemo(() => requests.filter(r => (r.status || 'pending') === 'pending').length, [requests]);
  const approvedCount = useMemo(() => requests.filter(r => r.status === 'approved').length, [requests]);
  const rejectedCount = useMemo(() => requests.filter(r => r.status === 'rejected').length, [requests]);

  // --------------------------------------------------------------
  // Approve: create Auth + Firestore user doc, then mark the
  // request as approved (tagging it with the active groupId so it
  // shows up correctly next time).
  // --------------------------------------------------------------
  const handleApprove = async (req: RegistrationRequest): Promise<void> => {
    if (!req.id) return;
    setProcessingIds(prev => new Set(prev).add(req.id!));
    setError('');
    try {
      const username = sanitizeUsername(req.fullName || '', req.phone || '');
      const password = generateTempPassword();
      const email = `${username}@deacons-app.local`;

      const authUser = await createAuthUser(email, password);

      await setDoc(doc(db, 'users', authUser.uid), {
        username,
        role: 'deacon',
        fullName: (req.fullName || '').trim(),
        ownPhone: req.phone || '',
        parentPhone: req.phone || '',
        birthDate: req.birthDate || '',
        grade: req.grade || '',
        address: req.area || '',
        createdAt: new Date().toISOString(),
        isFirstLogin: true,
        photoUrl: '',
        tempPassword: password,
        groupId: activeGroupId,
      });

      await updateDoc(doc(db, 'registration_requests', req.id), {
        status: 'approved',
        reviewedBy: userData?.id || '',
        reviewedAt: new Date().toISOString(),
        groupId: activeGroupId,
        approvedUserId: authUser.uid,
      });

      setSuccess(`✅ تمت الموافقة على "${req.fullName}" — اسم المستخدم: ${username} | كلمة المرور: ${password}`);
      setTimeout(() => setSuccess(''), 10000);
    } catch (err: any) {
      console.error('ManageRequests: handleApprove error:', err);
      let msg = 'حدث خطأ أثناء الموافقة على الطلب.';
      if (err?.code === 'auth/email-already-in-use') {
        msg = 'اسم المستخدم المُشتق مسجل بالفعل. عدّل اسم المستخدم في بيانات الطلب وأعد المحاولة.';
      } else if (err?.code === 'auth/weak-password') {
        msg = 'كلمة المرور ضعيفة. حاول مجدداً.';
      } else if (err?.message) {
        msg = err.message;
      }
      setError(msg);
      throw err;
    } finally {
      setProcessingIds(prev => {
        const n = new Set(prev);
        n.delete(req.id!);
        return n;
      });
    }
  };

  // --------------------------------------------------------------
  // Reject: store optional reason in reviewNotes, tag with active
  // group, optionally open a WhatsApp deep-link with a polite
  // rejection message containing the reason.
  // --------------------------------------------------------------
  const handleReject = async (
    req: RegistrationRequest,
    reason: string,
    sendWhatsapp: boolean
  ): Promise<void> => {
    if (!req.id) return;
    setProcessingIds(prev => new Set(prev).add(req.id!));
    setError('');
    try {
      await updateDoc(doc(db, 'registration_requests', req.id), {
        status: 'rejected',
        reviewNotes: reason || '',
        reviewedBy: userData?.id || '',
        reviewedAt: new Date().toISOString(),
        groupId: activeGroupId,
      });

      setSuccess(`تم رفض طلب "${req.fullName}".`);
      setTimeout(() => setSuccess(''), 4000);

      if (sendWhatsapp && req.phone) {
        const digits = (req.phone || '').replace(/\D/g, '');
        const msg = reason
          ? `عزيزي ${req.fullName}،\nنشكر اهتمامك بالانضمام إلى ${activeGroup?.name || 'الخورس'}. تمت مراجعة طلبك ولسوء الحظ لم يُقبل هذه المرة.\nالسبب: ${reason}\nنتمنى لك كل التوفيق.`
          : `عزيزي ${req.fullName}،\nنشكر اهتمامك بالانضمام إلى ${activeGroup?.name || 'الخورس'}. تمت مراجعة طلبك ولسوء الحظ لم يُقبل هذه المرة. نتمنى لك كل التوفيق.`;
        window.open(`https://wa.me/${digits}?text=${encodeURIComponent(msg)}`, '_blank');
      }
    } catch (err: any) {
      console.error('ManageRequests: handleReject error:', err);
      setError('حدث خطأ أثناء رفض الطلب.');
      throw err;
    } finally {
      setProcessingIds(prev => {
        const n = new Set(prev);
        n.delete(req.id!);
        return n;
      });
    }
  };

  const handleApproveClick = async (req: RegistrationRequest) => {
    try { await handleApprove(req); } catch { /* surfaced via state */ }
  };

  const handleRejectClick = (req: RegistrationRequest) => {
    setRejectTarget(req);
    setRejectReason('');
    setRejectOpenWhatsapp(!!req.phone);
  };

  const handleConfirmReject = async () => {
    if (!rejectTarget) return;
    try {
      await handleReject(rejectTarget, rejectReason.trim(), rejectOpenWhatsapp);
      setRejectTarget(null);
      setRejectReason('');
    } catch { /* surfaced via state */ }
  };

  // --------------------------------------------------------------
  // Bulk selection
  // --------------------------------------------------------------
  const toggleSelect = (id: string) => {
    setSelectedIds(prev => {
      const n = new Set(prev);
      if (n.has(id)) n.delete(id); else n.add(id);
      return n;
    });
  };
  const toggleSelectAllVisible = () => {
    if (visibleRequests.length > 0 && selectedIds.size === visibleRequests.length) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(visibleRequests.map(r => r.id!).filter(Boolean) as string[]));
    }
  };

  const handleBulkApprove = async () => {
    if (selectedIds.size === 0) return;
    if (!window.confirm(`سيتم إنشاء حسابات لـ ${selectedIds.size} طلب. متابعة؟`)) return;
    setError('');
    const ids = Array.from(selectedIds);
    let ok = 0, fail = 0;
    for (const id of ids) {
      const req = requests.find(r => r.id === id);
      if (!req) continue;
      try { await handleApprove(req); ok++; } catch { fail++; }
    }
    setSuccess(`تمت الموافقة على ${ok} طلب${fail ? ` — فشل ${fail}` : ''}.`);
    setTimeout(() => setSuccess(''), 6000);
    setSelectedIds(new Set());
  };

  const handleBulkReject = async () => {
    if (selectedIds.size === 0) return;
    const reason = window.prompt(`سبب الرفض الجماعي (اختياري) لـ ${selectedIds.size} طلب:`) ?? '';
    if (!window.confirm(`سيتم رفض ${selectedIds.size} طلب. متابعة؟`)) return;
    setError('');
    const ids = Array.from(selectedIds);
    let ok = 0, fail = 0;
    for (const id of ids) {
      const req = requests.find(r => r.id === id);
      if (!req) continue;
      try { await handleReject(req, reason.trim(), false); ok++; } catch { fail++; }
    }
    setSuccess(`تم رفض ${ok} طلب${fail ? ` — فشل ${fail}` : ''}.`);
    setTimeout(() => setSuccess(''), 5000);
    setSelectedIds(new Set());
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100 flex items-center gap-3">
        <div className="p-3 bg-blue-100 text-blue-600 rounded-xl">
          <Clock className="w-6 h-6" />
        </div>
        <div>
          <h2 className="text-xl font-bold text-slate-800">طلبات التسجيل</h2>
          <p className="text-sm text-slate-500">مراجعة طلبات الشمامسة الجدد وإنشاء حساباتهم في المجموعة النشطة</p>
        </div>
      </div>

      {/* Status messages */}
      {success && (
        <div className="p-4 bg-green-50 text-green-700 rounded-xl border border-green-100 font-bold text-center whitespace-pre-wrap break-words">
          {success}
        </div>
      )}
      {error && (
        <div className="p-4 bg-red-50 text-red-700 rounded-xl border border-red-100 font-bold text-center flex items-center justify-center gap-2">
          <AlertTriangle className="w-5 h-5 shrink-0" />
          {error}
        </div>
      )}

      {/* Filters + Group toggle */}
      <div className="bg-white p-4 rounded-2xl border border-slate-100 shadow-sm flex flex-col md:flex-row md:items-center md:justify-between gap-3">
        <div className="flex items-center gap-2 flex-wrap">
          <Filter className="w-4 h-4 text-slate-500" />
          <span className="text-xs font-bold text-slate-600 ml-1">الحالة:</span>
          {([
            { key: 'pending', label: 'قيد المراجعة', count: pendingCount },
            { key: 'approved', label: 'مقبول', count: approvedCount },
            { key: 'rejected', label: 'مرفوض', count: rejectedCount },
            { key: 'all', label: 'الكل', count: requests.length },
          ] as const).map(s => (
            <button
              key={s.key}
              type="button"
              onClick={() => setStatusFilter(s.key)}
              className={clsx(
                'px-3 py-1.5 rounded-xl text-xs font-bold transition-all',
                statusFilter === s.key
                  ? 'bg-slate-900 text-white'
                  : 'bg-slate-100 text-slate-600 hover:bg-slate-200'
              )}
            >
              {s.label} ({s.count})
            </button>
          ))}
        </div>

        <div className="flex items-center gap-2">
          <Layers className="w-4 h-4 text-slate-500" />
          <span className="text-xs font-bold text-slate-600 ml-1">المجموعة:</span>
          <button
            type="button"
            onClick={() => setGroupFilter('active')}
            className={clsx(
              'px-3 py-1.5 rounded-xl text-xs font-bold transition-all',
              groupFilter === 'active'
                ? 'bg-indigo-600 text-white'
                : 'bg-indigo-50 text-indigo-700 hover:bg-indigo-100'
            )}
          >
            {activeGroup?.name || 'المجموعة النشطة'}
          </button>
          <button
            type="button"
            onClick={() => setGroupFilter('all')}
            className={clsx(
              'px-3 py-1.5 rounded-xl text-xs font-bold transition-all',
              groupFilter === 'all'
                ? 'bg-indigo-600 text-white'
                : 'bg-indigo-50 text-indigo-700 hover:bg-indigo-100'
            )}
            title="يشمل الطلبات القديمة بدون مجموعة"
          >
            كل المجموعات
          </button>
        </div>
      </div>

      {/* Bulk actions */}
      {selectedIds.size > 0 && (
        <div className="bg-amber-50 border border-amber-200 p-3 rounded-2xl flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm text-amber-900 font-bold">
            <CheckSquare className="w-4 h-4" />
            {selectedIds.size} طلب محدد
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleBulkApprove}
              className="px-3 py-2 bg-emerald-500 hover:bg-emerald-600 text-white rounded-xl text-xs font-bold flex items-center gap-1.5"
            >
              <CheckCircle className="w-4 h-4" />
              موافقة جماعية
            </button>
            <button
              type="button"
              onClick={handleBulkReject}
              className="px-3 py-2 bg-rose-500 hover:bg-rose-600 text-white rounded-xl text-xs font-bold flex items-center gap-1.5"
            >
              <XCircle className="w-4 h-4" />
              رفض جماعي
            </button>
            <button
              type="button"
              onClick={() => setSelectedIds(new Set())}
              className="px-3 py-2 bg-white text-slate-600 hover:bg-slate-100 rounded-xl text-xs font-bold border border-slate-200"
            >
              إلغاء التحديد
            </button>
          </div>
        </div>
      )}

      {/* Requests list */}
      <div className="space-y-4">
        {visibleRequests.length === 0 ? (
          <div className="text-center p-8 bg-slate-50 rounded-2xl border border-slate-100 border-dashed text-slate-500">
            لا توجد طلبات مطابقة لهذا التصنيف.
          </div>
        ) : (
          <>
            {/* Select-all row */}
            <button
              type="button"
              onClick={toggleSelectAllVisible}
              className="self-start flex items-center gap-2 text-xs font-bold text-slate-600 hover:text-indigo-700"
            >
              {visibleRequests.length > 0 && selectedIds.size === visibleRequests.length
                ? <CheckSquare className="w-4 h-4 text-indigo-600" />
                : <Square className="w-4 h-4" />
              }
              {visibleRequests.length > 0 && selectedIds.size === visibleRequests.length
                ? 'إلغاء تحديد الكل'
                : 'تحديد كل الطلبات الظاهرة'
              }
            </button>

            {visibleRequests.map(req => {
              const isProcessing = processingIds.has(req.id!);
              const isSelected = selectedIds.has(req.id!);
              const status = (req.status || 'pending') as StatusFilter;
              const badge = STATUS_BADGE[status];
              return (
                <div
                  key={req.id}
                  className={clsx(
                    'bg-white p-5 rounded-2xl border shadow-sm transition-colors',
                    isSelected ? 'border-indigo-300 bg-indigo-50/30' : 'border-slate-100'
                  )}
                >
                  <div className="flex items-start gap-3">
                    {/* Checkbox (only meaningful on pending) */}
                    <button
                      type="button"
                      onClick={() => toggleSelect(req.id!)}
                      className="mt-1 shrink-0 text-slate-400 hover:text-indigo-600"
                      title={isSelected ? 'إلغاء التحديد' : 'تحديد'}
                    >
                      {isSelected
                        ? <CheckSquare className="w-5 h-5 text-indigo-600" />
                        : <Square className="w-5 h-5" />
                      }
                    </button>

                    {/* Avatar */}
                    <div className="shrink-0 w-12 h-12 rounded-full bg-gradient-to-br from-blue-100 to-indigo-200 flex items-center justify-center text-indigo-700 font-bold text-lg">
                      {req.fullName?.charAt(0) || <User className="w-5 h-5" />}
                    </div>

                    {/* Main content */}
                    <div className="flex-1 min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <h3 className="font-bold text-slate-800 text-lg">{req.fullName || 'اسم غير معروف'}</h3>
                        {badge && (
                          <span className={clsx('text-[11px] font-bold px-2 py-0.5 rounded-lg border', badge.cls)}>
                            {badge.label}
                          </span>
                        )}
                        <span className="text-[11px] text-slate-500">
                          ⏳ {formatRequestAge(req.createdAt)}
                        </span>
                      </div>

                      <div className="mt-1.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-600">
                        {req.phone && (
                          <span className="flex items-center gap-1.5">
                            <Phone className="w-3.5 h-3.5 text-blue-500" />
                            <span dir="ltr">{req.phone}</span>
                            <a
                              href={`https://wa.me/${req.phone.replace(/\D/g, '')}`}
                              target="_blank"
                              rel="noreferrer"
                              className="text-emerald-600 hover:underline"
                              title="واتساب"
                            >
                              <MessageCircle className="w-3.5 h-3.5" />
                            </a>
                          </span>
                        )}
                        {req.grade && (
                          <span className="flex items-center gap-1.5">
                            <GraduationCap className="w-3.5 h-3.5 text-slate-400" />
                            {req.grade}
                          </span>
                        )}
                        {req.birthDate && (
                          <span className="flex items-center gap-1.5">
                            <Calendar className="w-3.5 h-3.5 text-slate-400" />
                            <span dir="ltr">{new Date(req.birthDate).toLocaleDateString('ar-EG')}</span>
                          </span>
                        )}
                        {req.area && (
                          <span className="flex items-center gap-1.5">
                            <MapPin className="w-3.5 h-3.5 text-slate-400" />
                            {req.area}
                          </span>
                        )}
                      </div>

                      {req.notes && (
                        <p className="mt-2 text-xs text-slate-600 bg-slate-50 border border-slate-100 rounded-lg px-2.5 py-1.5 font-medium flex items-start gap-1.5">
                          <FileText className="w-3.5 h-3.5 text-slate-400 mt-0.5 shrink-0" />
                          <span>{req.notes}</span>
                        </p>
                      )}

                      {status === 'rejected' && req.reviewNotes && (
                        <p className="mt-2 text-xs text-rose-700 bg-rose-50 border border-rose-100 rounded-lg px-2.5 py-1.5 font-medium">
                          سبب الرفض: {req.reviewNotes}
                        </p>
                      )}
                    </div>

                    {/* Actions */}
                    {status === 'pending' && (
                      <div className="flex items-center gap-2 shrink-0">
                        <button
                          type="button"
                          disabled={isProcessing}
                          onClick={() => handleRejectClick(req)}
                          className="flex items-center justify-center gap-1.5 px-3.5 py-2 bg-rose-50 text-rose-600 hover:bg-rose-100 rounded-xl font-bold text-xs transition-colors disabled:opacity-50"
                        >
                          <XCircle className="w-4 h-4" />
                          رفض
                        </button>
                        <button
                          type="button"
                          disabled={isProcessing}
                          onClick={() => handleApproveClick(req)}
                          className="flex items-center justify-center gap-1.5 px-3.5 py-2 bg-emerald-500 text-white hover:bg-emerald-600 rounded-xl font-bold text-xs transition-colors disabled:opacity-50"
                        >
                          {isProcessing ? <Loader2 className="w-4 h-4 animate-spin" /> : <CheckCircle className="w-4 h-4" />}
                          موافقة
                        </button>
                      </div>
                    )}
                    {status !== 'pending' && isProcessing && (
                      <Loader2 className="w-5 h-5 animate-spin text-slate-400 shrink-0" />
                    )}
                  </div>
                </div>
              );
            })}
          </>
        )}
      </div>

      {/* Reject-with-reason modal */}
      {rejectTarget && (
        <div className="fixed inset-0 bg-black/40 z-50 flex items-center justify-center p-4">
          <div className="bg-white rounded-2xl shadow-xl max-w-md w-full p-5 space-y-4">
            <div className="flex items-center justify-between">
              <h3 className="font-bold text-slate-800">رفض الطلب</h3>
              <button
                type="button"
                onClick={() => setRejectTarget(null)}
                className="p-1.5 rounded-lg hover:bg-slate-100 text-slate-500"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <p className="text-sm text-slate-600">
              سيتم رفض طلب <span className="font-bold">{rejectTarget.fullName}</span>.
              يمكنك إدخال سبب اختياري سيتم حفظه في سجل الطلب.
            </p>
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">سبب الرفض (اختياري)</label>
              <textarea
                rows={3}
                value={rejectReason}
                onChange={e => setRejectReason(e.target.value)}
                placeholder="مثال: العمر غير مناسب، المنطقة بعيدة..."
                className="w-full px-3 py-2 text-sm border border-slate-200 rounded-xl focus:outline-none focus:border-rose-500"
              />
            </div>
            {rejectTarget.phone && (
              <label className="flex items-center gap-2 text-xs font-bold text-slate-700 cursor-pointer">
                <input
                  type="checkbox"
                  checked={rejectOpenWhatsapp}
                  onChange={e => setRejectOpenWhatsapp(e.target.checked)}
                  className="w-4 h-4 accent-emerald-600"
                />
                فتح واتساب لإرسال رسالة الرفض إلى {rejectTarget.phone}
              </label>
            )}
            <div className="flex items-center gap-2 pt-2">
              <button
                type="button"
                onClick={() => setRejectTarget(null)}
                className="flex-1 px-3 py-2.5 bg-slate-100 text-slate-600 hover:bg-slate-200 rounded-xl font-bold text-xs"
              >
                إلغاء
              </button>
              <button
                type="button"
                onClick={handleConfirmReject}
                className="flex-1 px-3 py-2.5 bg-rose-500 text-white hover:bg-rose-600 rounded-xl font-bold text-xs flex items-center justify-center gap-1.5"
              >
                <XCircle className="w-4 h-4" />
                تأكيد الرفض
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
