import React, { useState, useRef, useEffect } from 'react';
import { useSearchParams } from 'react-router-dom';
import { useAuth } from '../contexts/AuthContext';
import { User, Phone, Shield, Lock, CheckCircle, AlertCircle, RefreshCw, Camera, Upload, MapPin, Download, Layers, Info, Loader2 } from 'lucide-react';
import { updatePassword } from 'firebase/auth';
import { collection, doc, getDoc, getDocs, query, setDoc, where } from 'firebase/firestore';
import { db } from '../lib/firebase';
import { compressImage } from '../utils/image';
import { resolveEffectiveGroupId } from '../lib/groups';
import type { UserData } from '../types';

interface AdminGroupInfo {
  id: string;
  name: string;
  color?: string;
  icon?: string;
}

export const Profile = () => {
  const { currentUser, userData, reloadUserData } = useAuth();
  const [searchParams] = useSearchParams();
  const fileInputRef = useRef<HTMLInputElement>(null);

  // ---- Viewing another user's profile (e.g. ChorusAdminDashboard links to
  //      /profile?userId=...). Only admins / assistants / chorus_admins may
  //      view someone else's profile; everyone else sees their own. ----
  const userIdParam = (searchParams.get('userId') || '').trim();
  const canViewOthers =
    userData?.role === 'admin' ||
    userData?.role === 'assistant' ||
    userData?.role === 'chorus_admin';
  const viewingOther = !!(userIdParam && canViewOthers && userIdParam !== userData?.id);

  const [viewedUser, setViewedUser] = useState<UserData | null>(null);
  const [viewLoading, setViewLoading] = useState(false);
  const [viewError, setViewError] = useState('');

  // Fetch the requested user's doc (read-only view of their profile).
  useEffect(() => {
    if (!viewingOther) {
      setViewedUser(null);
      setViewError('');
      return;
    }
    let cancelled = false;
    setViewLoading(true);
    setViewError('');
    (async () => {
      try {
        const snap = await getDoc(doc(db, 'users', userIdParam));
        if (cancelled) return;
        if (!snap.exists()) {
          setViewedUser(null);
          setViewError('لم يتم العثور على بيانات هذا المستخدم.');
          return;
        }
        setViewedUser({ id: snap.id, ...(snap.data() as Omit<UserData, 'id'>) } as UserData);
      } catch (err) {
        console.error('Profile: failed to fetch viewed user:', err);
        if (!cancelled) {
          setViewedUser(null);
          setViewError('تعذر تحميل بيانات هذا المستخدم. حاول مرة أخرى.');
        }
      } finally {
        if (!cancelled) setViewLoading(false);
      }
    })();
    return () => { cancelled = true; };
  }, [viewingOther, userIdParam]);

  // The profile currently displayed — the viewed user's doc (read-only) or
  // the logged-in user's own data.
  const profileData = viewingOther ? viewedUser : userData;

  const [newPassword, setNewPassword] = useState('');
  const [phone, setPhone] = useState(userData?.ownPhone || '');
  const [address, setAddress] = useState(userData?.address || '');
  const [photoBase64, setPhotoBase64] = useState(userData?.photoUrl || '');
  const [loading, setLoading] = useState(false);
  const [compressing, setCompressing] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [msg, setMsg] = useState<{ type: 'success' | 'error'; text: string } | null>(null);

  // Resolved group info for display. The user's group is the "effective"
  // group (admins use the active group from the switcher; deacons/parents
  // use their own assigned groupId).
  const [primaryGroupName, setPrimaryGroupName] = useState<string>('');
  const [adminGroups, setAdminGroups] = useState<AdminGroupInfo[]>([]);

  // Refresh local form state whenever userData changes (e.g. after reload).
  useEffect(() => {
    setPhone(userData?.ownPhone || '');
    setAddress(userData?.address || '');
    setPhotoBase64(userData?.photoUrl || '');
  }, [userData?.id, userData?.ownPhone, userData?.address, userData?.photoUrl]);

  // Fetch the displayed user's primary group name — for the own profile the
  // effective group (admins use the switcher's active group; deacons/parents
  // their own groupId), for a viewed user their own group.
  useEffect(() => {
    let cancelled = false;
    const fetchPrimaryGroup = async () => {
      const target = viewingOther ? viewedUser : userData;
      if (!target) {
        setPrimaryGroupName('');
        return;
      }
      const gid = resolveEffectiveGroupId(target);
      if (!gid) return;
      try {
        const snap = await getDoc(doc(db, 'groups', gid));
        if (cancelled) return;
        if (snap.exists()) {
          const data = snap.data() as any;
          setPrimaryGroupName(data.name || 'الخورس الرئيسي');
        } else {
          setPrimaryGroupName(gid === 'main' ? 'الخورس الرئيسي' : gid);
        }
      } catch (err) {
        console.error('Profile: failed to fetch primary group:', err);
        if (!cancelled) setPrimaryGroupName('الخورس الرئيسي');
      }
    };
    fetchPrimaryGroup();
    return () => { cancelled = true; };
  }, [viewingOther, viewedUser, userData]);

  // For admins, list all groups they manage (from `adminOfGroupIds`).
  useEffect(() => {
    let cancelled = false;
    const fetchAdminGroups = async () => {
      if (!userData || userData.role !== 'admin') {
        setAdminGroups([]);
        return;
      }
      const ids = (userData as any).adminOfGroupIds as string[] | undefined;
      if (!Array.isArray(ids) || ids.length === 0) {
        setAdminGroups([]);
        return;
      }
      try {
        const results = await Promise.all(
          ids.map(async (gid) => {
            try {
              const snap = await getDoc(doc(db, 'groups', gid));
              if (snap.exists()) {
                const data = snap.data() as any;
                return { id: snap.id, name: data.name || gid, color: data.color, icon: data.icon };
              }
              return { id: gid, name: gid };
            } catch (e) {
              console.error(`Profile: failed to fetch admin group ${gid}:`, e);
              return { id: gid, name: gid };
            }
          })
        );
        if (!cancelled) setAdminGroups(results.filter(Boolean) as AdminGroupInfo[]);
      } catch (err) {
        console.error('Profile: failed to fetch admin groups:', err);
        if (!cancelled) setAdminGroups([]);
      }
    };
    fetchAdminGroups();
    return () => { cancelled = true; };
  }, [userData]);

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;

    setMsg(null);
    setCompressing(true);

    try {
      const compressed = await compressImage(file, 280, 280, 0.75);
      setPhotoBase64(compressed);
    } catch (err: any) {
      console.error('Image compression error:', err);
      setMsg({ type: 'error', text: err.message || 'تعذر معالجة الصورة المختارة' });
    } finally {
      setCompressing(false);
    }
  };

  const handleUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setMsg(null);

    try {
      // 1. Change password (if requested). Firebase Auth requires a recent
      // sign-in for this — if it fails with auth/requires-recent-login we
      // surface a friendly message instead of swallowing the error.
      if (newPassword) {
        if (newPassword.length < 6) {
          throw new Error('كلمة المرور يجب أن تكون 6 أحرف أو أرقام على الأقل');
        }
        if (!currentUser) {
          throw new Error('لا يمكن تغيير كلمة المرور تلقائياً — تواصل مع مسؤول النظام لإعادة تعيينها لك');
        }
        try {
          await updatePassword(currentUser, newPassword);
        } catch (authErr: any) {
          console.error('Profile: updatePassword failed:', authErr);
          if (authErr?.code === 'auth/requires-recent-login') {
            throw new Error('يجب إعادة تسجيل الدخول مؤخراً لتغيير كلمة المرور. سجّل خروج ثم دخول وحاول مرة أخرى، أو تواصل مع مسؤول النظام.');
          }
          throw authErr;
        }
      }

      // 2. Persist profile fields to Firestore (merge to preserve other fields).
      if (currentUser?.uid) {
        await setDoc(doc(db, 'users', currentUser.uid), {
          ownPhone: phone.trim(),
          address: address.trim(),
          photoUrl: photoBase64
        }, { merge: true });
      }

      // Some accounts have a separate users/{id} doc that differs from the
      // Auth uid (legacy migration). Keep both in sync when applicable.
      if (userData?.id && userData.id !== currentUser?.uid) {
        try {
          await setDoc(doc(db, 'users', userData.id), {
            ownPhone: phone.trim(),
            address: address.trim(),
            photoUrl: photoBase64
          }, { merge: true });
        } catch (e) {
          // Non-fatal — the primary write above already succeeded.
          console.warn('Profile: secondary user doc sync warning:', e);
        }
      }

      await reloadUserData();
      setMsg({ type: 'success', text: 'تم تحديث البيانات بنجاح' });
      setNewPassword('');
    } catch (err: any) {
      console.error('Profile: handleUpdate failed:', err);
      setMsg({ type: 'error', text: err?.message || 'حدث خطأ أثناء حفظ التعديلات' });
    } finally {
      setLoading(false);
    }
  };

  const handleDownloadMyData = async () => {
    if (!userData?.id) return;
    setDownloading(true);
    setMsg(null);
    try {
      // Build a JSON export of the user's own profile + their notifications inbox
      // + their points log. Each user is allowed to read these collections per
      // the firestore.rules. We deliberately do NOT export other users' data.
      const profileSnap = await getDoc(doc(db, 'users', userData.id));
      const profile = profileSnap.exists() ? profileSnap.data() : {};

      const inboxQ = query(collection(db, 'notifications_inbox'), where('userId', '==', userData.id));
      const inboxSnap = await getDocs(inboxQ);
      const inbox = inboxSnap.docs.map(d => ({ id: d.id, ...d.data() }));

      const pointsQ = query(collection(db, 'points_log'), where('deaconId', '==', userData.id));
      const pointsSnap = await getDocs(pointsQ);
      const points = pointsSnap.docs.map(d => ({ id: d.id, ...d.data() }));

      const exportPayload = {
        exportedAt: new Date().toISOString(),
        exportedBy: userData.fullName,
        profile: { id: userData.id, ...profile },
        notifications_inbox: inbox,
        points_log: points
      };

      const blob = new Blob([JSON.stringify(exportPayload, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      const safeName = (userData.username || userData.id || 'user').replace(/[^a-zA-Z0-9_-]/g, '_');
      link.href = url;
      link.download = `my-data_${safeName}_${new Date().toISOString().slice(0, 10)}.json`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);

      setMsg({ type: 'success', text: 'تم تنزيل بياناتك بنجاح' });
    } catch (err: any) {
      console.error('Profile: handleDownloadMyData failed:', err);
      setMsg({ type: 'error', text: err?.message || 'تعذر تنزيل البيانات. حاول مرة أخرى.' });
    } finally {
      setDownloading(false);
    }
  };

  const getRoleName = (r?: string) => {
    switch (r) {
      case 'admin': return 'أدمن (مدير النظام)';
      case 'assistant': return 'خادم (أمين خدمة)';
      case 'parent': return 'ولي أمر';
      default: return 'شماس';
    }
  };

  // Photo shown in the header card — the viewed user's photo or the
  // locally staged (compressed) photo of the logged-in user.
  const displayPhoto = viewingOther ? (profileData?.photoUrl || '') : photoBase64;

  if (viewingOther && viewLoading) {
    return (
      <div className="max-w-xl mx-auto py-20 text-center">
        <Loader2 className="w-8 h-8 animate-spin mx-auto text-blue-600" />
        <p className="text-sm text-slate-500 mt-3 font-bold">جاري تحميل بيانات المستخدم...</p>
      </div>
    );
  }

  return (
    <div className="max-w-xl mx-auto space-y-6">
      {/* Error while loading another user's profile */}
      {viewError && (
        <div className="p-4 rounded-2xl text-sm flex items-center gap-2 bg-red-50 text-red-700 border border-red-200">
          <AlertCircle className="w-5 h-5 shrink-0" />
          <span>{viewError}</span>
        </div>
      )}

      <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 text-center">
        <div
          onClick={() => { if (!viewingOther) fileInputRef.current?.click(); }}
          className={`w-24 h-24 mx-auto rounded-full bg-slate-100 flex items-center justify-center border-2 border-blue-500 overflow-hidden mb-3 relative group ${viewingOther ? '' : 'cursor-pointer'}`}
        >
          {!viewingOther && compressing ? (
            <RefreshCw className="w-8 h-8 text-blue-600 animate-spin" />
          ) : displayPhoto ? (
            <>
              <img src={displayPhoto} alt="profile" className="w-full h-full object-cover" />
              {!viewingOther && (
                <div className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                  <Upload className="w-6 h-6 text-white" />
                </div>
              )}
            </>
          ) : (
            <>
              <User className="w-10 h-10 text-slate-400" />
              {!viewingOther && (
                <div className="absolute inset-0 bg-black/40 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity">
                  <Camera className="w-6 h-6 text-white" />
                </div>
              )}
            </>
          )}
        </div>
        {!viewingOther && (
          <input
            type="file"
            ref={fileInputRef}
            onChange={handleFileChange}
            accept="image/*"
            className="hidden"
          />
        )}
        {!viewingOther && (
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="text-xs font-bold text-blue-600 hover:text-blue-700 mb-2 inline-block"
          >
            تغيير الصورة الشخصية
          </button>
        )}

        <h2 className="text-xl font-bold text-slate-800">{profileData?.fullName || 'مستخدم'}</h2>
        <p className="text-sm text-slate-500 mb-2">@{profileData?.username || (viewingOther ? '—' : currentUser?.email)}</p>

        <div className="flex items-center justify-center gap-2 flex-wrap">
          <span className="inline-flex items-center gap-1 px-3 py-1 bg-blue-50 text-blue-700 font-bold rounded-full text-xs">
            <Shield className="w-3.5 h-3.5" />
            {getRoleName(profileData?.role)}
          </span>
          {primaryGroupName && (
            <span className="inline-flex items-center gap-1 px-3 py-1 bg-indigo-50 text-indigo-700 font-bold rounded-full text-xs">
              <Layers className="w-3.5 h-3.5" />
              {primaryGroupName}
            </span>
          )}
        </div>

        {/* Admins: list all groups they manage (own profile only) */}
        {!viewingOther && userData?.role === 'admin' && adminGroups.length > 0 && (
          <div className="mt-3 pt-3 border-t border-slate-100">
            <p className="text-[11px] text-slate-500 font-bold mb-1.5">المجاميع التي تديرها ({adminGroups.length})</p>
            <div className="flex flex-wrap gap-1.5 justify-center">
              {adminGroups.map(g => (
                <span
                  key={g.id}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-bold border"
                  style={{
                    backgroundColor: g.color ? `${g.color}15` : '#f1f5f9',
                    color: g.color || '#475569',
                    borderColor: g.color ? `${g.color}30` : '#e2e8f0'
                  }}
                >
                  {g.icon && <span>{g.icon}</span>}
                  {g.name}
                </span>
              ))}
            </div>
          </div>
        )}
      </div>

      {msg && (
        <div className={`p-4 rounded-2xl text-sm flex items-center gap-2 ${msg.type === 'success' ? 'bg-green-50 text-green-700 border border-green-200' : 'bg-red-50 text-red-700 border border-red-200'}`}>
          {msg.type === 'success' ? <CheckCircle className="w-5 h-5 shrink-0" /> : <AlertCircle className="w-5 h-5 shrink-0" />}
          <span>{msg.text}</span>
        </div>
      )}

      {/* Read-only contact info for the viewed user */}
      {viewingOther && (
        <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 space-y-4">
          <h3 className="font-bold text-slate-800 flex items-center gap-2 text-base border-b pb-3">
            <User className="w-5 h-5 text-blue-600" /> بيانات التواصل
          </h3>
          <div className="flex items-center gap-3 text-sm text-slate-700">
            <Phone className="w-4 h-4 text-slate-400 shrink-0" />
            <span dir="ltr" className="font-bold">{profileData?.ownPhone || 'غير مسجل'}</span>
          </div>
          <div className="flex items-center gap-3 text-sm text-slate-700">
            <MapPin className="w-4 h-4 text-slate-400 shrink-0" />
            <span className="font-bold">{profileData?.address || 'غير مسجل'}</span>
          </div>
        </div>
      )}

      {!viewingOther && (
        <>
      <form onSubmit={handleUpdate} className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 space-y-4">
        <h3 className="font-bold text-slate-800 flex items-center gap-2 text-base border-b pb-3">
          <User className="w-5 h-5 text-blue-600" /> تعديل البيانات الشخصية
        </h3>

        <div>
          <label className="block text-xs font-medium text-slate-600 mb-1">رقم الهاتف</label>
          <div className="relative">
            <input
              type="tel"
              dir="ltr"
              value={phone}
              onChange={(e) => setPhone(e.target.value)}
              className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-left focus:outline-none focus:border-blue-500 text-sm"
              placeholder="01xxxxxxxxx"
            />
            <Phone className="w-4 h-4 text-slate-400 absolute left-3 top-3.5" />
          </div>
        </div>

        <div>
          <label className="block text-xs font-medium text-slate-600 mb-1">العنوان</label>
          <div className="relative">
            <input
              type="text"
              value={address}
              onChange={(e) => setAddress(e.target.value)}
              className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-right focus:outline-none focus:border-blue-500 text-sm"
              placeholder="العنوان (حي / شارع / مدينة)"
            />
            <MapPin className="w-4 h-4 text-slate-400 absolute left-3 top-3.5" />
          </div>
        </div>

        <div>
          <label className="block text-xs font-medium text-slate-600 mb-1">تغيير كلمة المرور (اتركه فارغاً إذا لم ترغب في التغيير)</label>
          <div className="relative">
            <input
              type="password"
              dir="ltr"
              value={newPassword}
              onChange={(e) => setNewPassword(e.target.value)}
              className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-left focus:outline-none focus:border-blue-500 text-sm"
              placeholder="••••••••"
            />
            <Lock className="w-4 h-4 text-slate-400 absolute left-3 top-3.5" />
          </div>
          {!currentUser && (
            <p className="text-[11px] text-amber-700 mt-1.5 flex items-center gap-1">
              <Info className="w-3 h-3" />
              لا يمكن تغيير كلمة المرور تلقائياً. يرجى التواصل مع مسؤول النظام لإعادة تعيينها لك.
            </p>
          )}
          {currentUser && (
            <p className="text-[11px] text-slate-400 mt-1.5">
              ملاحظة: قد يطلب منك Firebase إعادة تسجيل الدخول مؤخراً لتأكيد تغيير كلمة المرور.
            </p>
          )}
        </div>

        <button
          type="submit"
          disabled={loading || compressing}
          className="w-full py-3 bg-blue-600 hover:bg-blue-700 text-white rounded-xl font-bold flex items-center justify-center gap-2 transition-colors disabled:opacity-50 mt-4"
        >
          {loading ? <RefreshCw className="w-5 h-5 animate-spin" /> : 'حفظ التعديلات'}
        </button>
      </form>

      <div className="bg-white p-6 rounded-3xl shadow-sm border border-slate-100 space-y-3">
        <h3 className="font-bold text-slate-800 flex items-center gap-2 text-base border-b pb-3">
          <Download className="w-5 h-5 text-blue-600" /> تنزيل بياناتي
        </h3>
        <p className="text-xs text-slate-500 leading-relaxed">
          يمكنك تنزيل نسخة JSON من بياناتك الشخصية الكاملة (ملفك الشخصي + سجل الإشعارات + سجل النقاط).
          يتم تخزين الملف على جهازك فقط — لا يتم إرساله لأي جهة أخرى.
        </p>
        <button
          type="button"
          onClick={handleDownloadMyData}
          disabled={downloading || !userData?.id}
          className="w-full py-3 bg-slate-800 hover:bg-slate-900 text-white rounded-xl font-bold flex items-center justify-center gap-2 transition-colors disabled:opacity-50"
        >
          {downloading ? <RefreshCw className="w-5 h-5 animate-spin" /> : <Download className="w-5 h-5" />}
          تنزيل بياناتي (JSON)
        </button>
      </div>
        </>
      )}
    </div>
  );
};
