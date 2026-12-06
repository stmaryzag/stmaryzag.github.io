import React, { useState, useEffect, useRef, useMemo } from 'react';
import {
  collection, onSnapshot, addDoc, deleteDoc, doc, updateDoc,
  query, where
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import {
  Trophy, Plus, Trash2, Loader2, Users,
  Edit3, Check, X, AlertCircle, CheckCircle2, Calendar
} from 'lucide-react';

interface TeamDoc {
  id: string;
  name: string;
  memberIds?: string[];
  teamMonthlyPoints?: number;
  groupId?: string;
  createdAt?: string;
}

// مستخدم في الخورس النشط — نحتاج فقط teamId لربط نقاط الشماس بفريقه.
interface GroupUserDoc {
  id: string;
  teamId?: string;
}

// سجل نقطة واحدة من points_log لشهر الفحص الحالي.
interface PointsLogDoc {
  id: string;
  deaconId?: string;
  points?: number;
  monthKey?: string;
}

export const ManageTeams = () => {
  const { activeGroupId } = useGroup();
  const [teams, setTeams] = useState<TeamDoc[]>([]);

  // مفتاح الشهر الحالي بنفس صيغة بقية التطبيق (YYYY-MM).
  const now = new Date();
  const currentMonthKey = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;

  // بيانات حية لحساب نقاط الشهر الحالي لكل فريق: مستندات مستخدمي الخورس
  // النشط (deaconId → teamId) + سجل نقاط الشهر الحالي (points_log).
  const [groupUsers, setGroupUsers] = useState<GroupUserDoc[]>([]);
  const [monthPoints, setMonthPoints] = useState<PointsLogDoc[]>([]);
  const [newTeamName, setNewTeamName] = useState('');
  const [loading, setLoading] = useState(false);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editingName, setEditingName] = useState('');
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');
  const [deleteTarget, setDeleteTarget] = useState<TeamDoc | null>(null);
  const [moveTargetId, setMoveTargetId] = useState<string>('');
  const [deleting, setDeleting] = useState(false);
  const nameInputRef = useRef<HTMLInputElement>(null);

  const showToast = (msg: string, type: 'success' | 'error') => {
    if (type === 'success') {
      setSuccessMsg(msg);
      setErrorMsg('');
      setTimeout(() => setSuccessMsg(''), 3500);
    } else {
      setErrorMsg(msg);
      setSuccessMsg('');
      setTimeout(() => setErrorMsg(''), 5000);
    }
  };

  useEffect(() => {
    if (!activeGroupId) return;
    const q = query(collection(db, 'teams'), where('groupId', '==', activeGroupId));
    const unsub = onSnapshot(q, (snapshot) => {
      const data = snapshot.docs.map(d => ({ id: d.id, ...d.data() } as TeamDoc));
      setTeams(data);
    }, (err) => {
      console.error(err);
      showToast('تعذر تحميل الفرق: ' + (err?.message || 'خطأ غير معروف'), 'error');
    });
    return () => unsub();
  }, [activeGroupId]);

  // مستخدمو الخورس النشط — نحتاج حقل teamId لربط نقاط كل شماس بفريقه.
  useEffect(() => {
    if (!activeGroupId) return;
    const q = query(collection(db, 'users'), where('groupId', '==', activeGroupId));
    const unsub = onSnapshot(q, (snapshot) => {
      setGroupUsers(snapshot.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as GroupUserDoc));
    }, (err) => {
      console.error('ManageTeams: users subscription error:', err);
      showToast('تعذر تحميل الشمامسة لحساب نقاط الفرق: ' + (err?.message || 'خطأ غير معروف'), 'error');
    });
    return () => unsub();
  }, [activeGroupId]);

  // سجل نقاط الشهر الحالي للخورس النشط — شرطا مساواة فقط (groupId + monthKey)
  // فلا حاجة لأي فهرس مركّب.
  useEffect(() => {
    if (!activeGroupId) return;
    const q = query(
      collection(db, 'points_log'),
      where('groupId', '==', activeGroupId),
      where('monthKey', '==', currentMonthKey)
    );
    const unsub = onSnapshot(q, (snapshot) => {
      setMonthPoints(snapshot.docs.map(d => ({ id: d.id, ...(d.data() as any) }) as PointsLogDoc));
    }, (err) => {
      console.error('ManageTeams: points_log subscription error:', err);
      showToast('تعذر تحميل نقاط الشهر الحالي للفرق: ' + (err?.message || 'خطأ غير معروف'), 'error');
    });
    return () => unsub();
  }, [activeGroupId, currentMonthKey]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTeamName.trim()) return;
    if (!activeGroupId) {
      showToast('لا توجد مجموعة نشطة لإنشاء الفريق فيها', 'error');
      return;
    }
    setLoading(true);
    try {
      await addDoc(collection(db, 'teams'), {
        name: newTeamName.trim(),
        memberIds: [],
        teamMonthlyPoints: 0,
        groupId: activeGroupId,
        createdAt: new Date().toISOString()
      });
      setNewTeamName('');
      showToast('تم إضافة الفريق بنجاح ✅', 'success');
    } catch (err: any) {
      console.error(err);
      showToast('تعذرت إضافة الفريق: ' + (err?.message || 'خطأ غير معروف'), 'error');
    } finally {
      setLoading(false);
    }
  };

  const startEdit = (team: TeamDoc) => {
    setEditingId(team.id);
    setEditingName(team.name);
  };

  const cancelEdit = () => {
    setEditingId(null);
    setEditingName('');
  };

  const saveEdit = async (teamId: string) => {
    const trimmed = editingName.trim();
    if (!trimmed) {
      cancelEdit();
      return;
    }
    try {
      await updateDoc(doc(db, 'teams', teamId), { name: trimmed });
      showToast('تم تحديث اسم الفريق ✅', 'success');
      cancelEdit();
    } catch (err: any) {
      console.error(err);
      showToast('تعذر تحديث الاسم: ' + (err?.message || 'خطأ'), 'error');
    }
  };

  const handleDelete = async () => {
    if (!deleteTarget) return;
    setDeleting(true);
    try {
      const memberIds = deleteTarget.memberIds || [];
      if (memberIds.length > 0) {
        if (moveTargetId === '__unassign__') {
          // Best-effort clear of teamId — resilient to stale UIDs.
          await Promise.allSettled(
            memberIds.map(uid => updateDoc(doc(db, 'users', uid), { teamId: '' }))
          );
        } else if (moveTargetId && moveTargetId !== deleteTarget.id) {
          const destTeam = teams.find(t => t.id === moveTargetId);
          const existingDest = destTeam?.memberIds || [];
          // Move each member's teamId — use allSettled so a single stale UID
          // doesn't abort the whole operation.
          const results = await Promise.allSettled(
            memberIds.map(uid => updateDoc(doc(db, 'users', uid), { teamId: moveTargetId }))
          );
          const movedUids: string[] = [];
          let failedCount = 0;
          results.forEach((r, i) => {
            if (r.status === 'fulfilled') movedUids.push(memberIds[i]);
            else failedCount++;
          });
          if (failedCount > 0) {
            console.warn(`Failed to move ${failedCount} member(s).`);
          }
          const destMemberIds = Array.from(new Set([...existingDest, ...movedUids]));
          await updateDoc(doc(db, 'teams', moveTargetId), { memberIds: destMemberIds });
        }
      }
      await deleteDoc(doc(db, 'teams', deleteTarget.id));
      showToast('تم حذف الفريق بنجاح', 'success');
      setDeleteTarget(null);
      setMoveTargetId('');
    } catch (err: any) {
      console.error(err);
      showToast('تعذر حذف الفريق: ' + (err?.message || 'خطأ'), 'error');
    } finally {
      setDeleting(false);
    }
  };

  const formatDate = (iso?: string): string | null => {
    if (!iso) return null;
    try {
      return new Date(iso).toLocaleDateString('ar-EG', {
        year: 'numeric', month: 'long', day: 'numeric'
      });
    } catch {
      return null;
    }
  };

  const focusNameInput = () => {
    nameInputRef.current?.focus();
    nameInputRef.current?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  };

  // تجميع نقاط الشهر الحالي لكل فريق: مجموع نقاط كل شماس (من points_log)
  // موزّعاً على فريقه المستخرج من مستند المستخدم (teamId). هذه القيمة
  // تُعرض بدل الحقل القديم teamMonthlyPoints الذي لم يكن يُحدّث أبداً.
  const teamPointsMap = useMemo(() => {
    const pointsByDeacon: Record<string, number> = {};
    monthPoints.forEach(log => {
      if (!log.deaconId) return;
      const pts = Number(log.points) || 0;
      pointsByDeacon[log.deaconId] = (pointsByDeacon[log.deaconId] || 0) + pts;
    });
    const byTeam: Record<string, number> = {};
    groupUsers.forEach(u => {
      if (!u.teamId) return;
      const pts = pointsByDeacon[u.id];
      if (pts === undefined) return;
      byTeam[u.teamId] = (byTeam[u.teamId] || 0) + pts;
    });
    return byTeam;
  }, [groupUsers, monthPoints]);

  const maxPoints = Math.max(1, ...teams.map(t => teamPointsMap[t.id] || 0));

  return (
    <div className="space-y-6">
      <div className="bg-white p-6 rounded-2xl shadow-sm border border-slate-100">
        <div className="flex items-center gap-3 mb-4">
          <div className="p-3 bg-purple-100 text-purple-600 rounded-xl">
            <Trophy className="w-6 h-6" />
          </div>
          <h2 className="text-xl font-bold text-slate-800">إدارة الفرق</h2>
        </div>

        <form onSubmit={handleAdd} className="flex gap-3 mt-6">
          <input
            ref={nameInputRef}
            type="text"
            value={newTeamName}
            onChange={(e) => setNewTeamName(e.target.value)}
            placeholder="اسم الفريق (مثال: فريق مارمرقس)"
            className="flex-1 px-4 py-3 border border-slate-200 rounded-xl focus:outline-none focus:border-purple-500"
          />
          <button
            type="submit"
            disabled={loading || !newTeamName.trim()}
            className="bg-purple-500 hover:bg-purple-600 text-white px-6 py-3 rounded-xl font-bold flex items-center justify-center disabled:opacity-50 transition-colors"
          >
            {loading ? <Loader2 className="w-5 h-5 animate-spin" /> : <Plus className="w-5 h-5" />}
          </button>
        </form>
      </div>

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

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {teams.map((team) => {
          const points = teamPointsMap[team.id] || 0;
          const pct = Math.max(0, Math.min(100, Math.round((points / maxPoints) * 100)));
          return (
            <div key={team.id} className="bg-white p-5 rounded-xl border border-slate-100 shadow-sm flex flex-col gap-3">
              <div className="flex items-center justify-between gap-2">
                {editingId === team.id ? (
                  <div className="flex items-center gap-2 flex-1">
                    <input
                      autoFocus
                      type="text"
                      value={editingName}
                      onChange={e => setEditingName(e.target.value)}
                      onKeyDown={e => {
                        if (e.key === 'Enter') saveEdit(team.id);
                        if (e.key === 'Escape') cancelEdit();
                      }}
                      className="flex-1 px-3 py-2 border border-purple-300 rounded-lg text-sm font-bold focus:outline-none focus:border-purple-500"
                    />
                    <button onClick={() => saveEdit(team.id)} className="p-1.5 text-emerald-600 hover:bg-emerald-50 rounded-lg transition-colors" title="حفظ">
                      <Check className="w-4 h-4" />
                    </button>
                    <button onClick={cancelEdit} className="p-1.5 text-slate-400 hover:bg-slate-100 rounded-lg transition-colors" title="إلغاء">
                      <X className="w-4 h-4" />
                    </button>
                  </div>
                ) : (
                  <>
                    <div className="flex flex-col">
                      <span className="font-bold text-slate-800 text-lg">{team.name}</span>
                      {team.createdAt && (
                        <span className="text-[11px] text-slate-400 flex items-center gap-1 mt-0.5">
                          <Calendar className="w-3 h-3" />
                          تم الإنشاء في {formatDate(team.createdAt)}
                        </span>
                      )}
                    </div>
                    <div className="flex items-center gap-1">
                      <button
                        onClick={() => startEdit(team)}
                        className="p-2 text-slate-400 hover:text-purple-600 hover:bg-purple-50 rounded-lg transition-colors"
                        title="تعديل الاسم"
                      >
                        <Edit3 className="w-4 h-4" />
                      </button>
                      <button
                        onClick={() => { setDeleteTarget(team); setMoveTargetId(''); }}
                        className="p-2 text-red-400 hover:text-red-600 hover:bg-red-50 rounded-lg transition-colors"
                        title="حذف الفريق"
                      >
                        <Trash2 className="w-5 h-5" />
                      </button>
                    </div>
                  </>
                )}
              </div>
              <div className="flex items-center gap-4 text-sm text-slate-500">
                <div className="flex items-center gap-1">
                  <Users className="w-4 h-4" />
                  <span>{team.memberIds?.length || 0} أعضاء</span>
                </div>
                <div className="flex items-center gap-1">
                  <Trophy className="w-4 h-4" />
                  <span>{points} نقطة (الشهر الحالي)</span>
                </div>
              </div>
              {points > 0 && (
                <div className="w-full bg-slate-100 rounded-full h-2 overflow-hidden">
                  <div
                    className="bg-gradient-to-r from-purple-400 to-purple-600 h-full rounded-full transition-all duration-500"
                    style={{ width: `${pct}%` }}
                  />
                </div>
              )}
            </div>
          );
        })}
        {teams.length === 0 && (
          <div className="col-span-full bg-white p-10 rounded-2xl border-2 border-dashed border-slate-200 text-center">
            <Trophy className="w-12 h-12 text-purple-400 mx-auto mb-3" />
            <h3 className="font-bold text-slate-700 text-lg mb-1">لا توجد فرق في هذه المجموعة بعد</h3>
            <p className="text-sm text-slate-500 mb-4">ابدأ بإنشاء أول فريق لتنظيم الشمامسة ومتابعة نقاطهم.</p>
            <button
              onClick={focusNameInput}
              className="bg-purple-500 hover:bg-purple-600 text-white px-6 py-2.5 rounded-xl font-bold inline-flex items-center gap-2 transition-colors"
            >
              <Plus className="w-5 h-5" />
              أضف أول فريق
            </button>
          </div>
        )}
      </div>

      {deleteTarget && (
        <div
          className="fixed inset-0 z-50 bg-black/40 flex items-center justify-center p-4"
          onClick={() => { if (!deleting) { setDeleteTarget(null); setMoveTargetId(''); } }}
        >
          <div className="bg-white rounded-2xl p-6 max-w-md w-full space-y-4" onClick={e => e.stopPropagation()}>
            <div className="flex items-center gap-3">
              <div className="p-2 bg-red-100 text-red-600 rounded-xl">
                <Trash2 className="w-5 h-5" />
              </div>
              <h3 className="font-bold text-slate-800 text-lg">حذف الفريق: {deleteTarget.name}</h3>
            </div>
            <p className="text-sm text-slate-600">
              لدى هذا الفريق <span className="font-bold text-purple-700">{deleteTarget.memberIds?.length || 0}</span> عضو. ماذا تريد أن تفعل بهم قبل الحذف؟ (نقل الأعضاء)
            </p>
            <div className="space-y-2">
              <label className="block text-xs font-bold text-slate-700">نقل الأعضاء قبل الحذف:</label>
              <select
                value={moveTargetId}
                onChange={e => setMoveTargetId(e.target.value)}
                disabled={deleting}
                className="w-full px-3 py-2.5 border border-slate-200 rounded-xl text-sm font-bold text-slate-800 focus:outline-none focus:border-purple-500"
              >
                <option value="">— احتفظ بهم كما هم (لا تُحدّث teamId) —</option>
                <option value="__unassign__">إلغاء تبعية الأعضاء (تعيين teamId = "")</option>
                {teams.filter(t => t.id !== deleteTarget.id).length > 0 && (
                  <optgroup label="نقل إلى فريق آخر:">
                    {teams.filter(t => t.id !== deleteTarget.id).map(t => (
                      <option key={t.id} value={t.id}>{t.name}</option>
                    ))}
                  </optgroup>
                )}
              </select>
              {teams.filter(t => t.id !== deleteTarget.id).length === 0 && (deleteTarget.memberIds?.length || 0) > 0 && (
                <p className="text-xs text-amber-600">لا توجد فرق أخرى في هذه المجموعة لنقل الأعضاء إليها — يمكنك فقط إلغاء تبعيتهم.</p>
              )}
            </div>
            <div className="flex gap-2 justify-end pt-2">
              <button
                onClick={() => { setDeleteTarget(null); setMoveTargetId(''); }}
                disabled={deleting}
                className="px-4 py-2 rounded-xl border border-slate-200 text-slate-600 text-xs font-bold hover:bg-slate-50 transition-colors disabled:opacity-50"
              >
                إلغاء
              </button>
              <button
                onClick={handleDelete}
                disabled={deleting}
                className="px-5 py-2 rounded-xl bg-red-500 hover:bg-red-600 text-white text-xs font-bold flex items-center gap-2 disabled:opacity-50 transition-colors"
              >
                {deleting ? <Loader2 className="w-4 h-4 animate-spin" /> : <Trash2 className="w-4 h-4" />}
                حذف الفريق
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
