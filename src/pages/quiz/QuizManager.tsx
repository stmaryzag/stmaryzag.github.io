// ============================================================================
// QuizManager — Premium listing & management of quizzes (admin + deacon view)
// ============================================================================
import React, { useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  collection, onSnapshot, deleteDoc, updateDoc, doc, query, orderBy, where, getDocs,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { resolveEffectiveGroupId } from '../../lib/groups';
import {
  Quiz, QuizSubmission, ChorusGroup, StudySubject,
} from '../../types';
import {
  FileQuestion, Plus, Trash2, Edit2, Clock, Calendar, CheckCircle2,
  XCircle, Award, Eye, Users, AlertCircle, Sparkles, Loader2, Play,
  Trophy, BarChart3, Search, Filter,
} from 'lucide-react';

// ---------------------------------------------------------------------------
// Subject metadata — label, icon (lucide), accent color (matches design system)
// ---------------------------------------------------------------------------
const SUBJECTS: Record<StudySubject, { label: string; icon: string; badge: string }> = {
  hymns:     { label: 'ألحان',     icon: '🎵', badge: 'badge-glow' },
  rituals:   { label: 'طقس',      icon: '🕯️', badge: 'badge-gold' },
  coptic:    { label: 'قبطي',     icon: '☩', badge: 'badge-sky' },
  bible:     { label: 'كتاب مقدس', icon: '📖', badge: 'badge-emerald' },
  creed:     { label: 'إيمان',     icon: '✝️', badge: 'badge-glow' },
  patrology: { label: 'آبائيات',   icon: '📜', badge: 'badge-gold' },
  spiritual:{ label: 'روحيات',    icon: '🕊️', badge: 'badge-emerald' },
};

const ALL_SUBJECTS = Object.keys(SUBJECTS) as StudySubject[];

// ---------------------------------------------------------------------------
// Quiz status logic — returns { key, label, badgeClass }
// ---------------------------------------------------------------------------
type QuizStatusKey = 'active' | 'upcoming' | 'ended' | 'inactive';

const getQuizStatus = (quiz: Quiz): { key: QuizStatusKey; label: string; badge: string } => {
  if (!quiz.active) return { key: 'inactive', label: 'مغلق مؤقتاً', badge: 'badge-rose' };
  const now = new Date();
  if (quiz.startDate && new Date(quiz.startDate) > now) {
    return { key: 'upcoming', label: 'لم يبدأ بعد', badge: 'badge-gold' };
  }
  if (quiz.endDate && new Date(quiz.endDate) < now) {
    return { key: 'ended', label: 'انتهى موعد التقديم', badge: 'badge-rose' };
  }
  return { key: 'active', label: 'متاح الآن', badge: 'badge-emerald' };
};

// ---------------------------------------------------------------------------
// Skeleton card (loading state)
// ---------------------------------------------------------------------------
const SkeletonCard: React.FC = () => (
  <div className="card-premium p-6 animate-pulse">
    <div className="flex items-start justify-between mb-4">
      <div className="h-6 w-24 rounded-full bg-white/10" />
      <div className="h-6 w-20 rounded-full bg-white/10" />
    </div>
    <div className="h-6 w-3/4 rounded-md bg-white/10 mb-3" />
    <div className="h-4 w-full rounded-md bg-white/5 mb-2" />
    <div className="h-4 w-2/3 rounded-md bg-white/5 mb-6" />
    <div className="grid grid-cols-2 gap-3 mb-6">
      <div className="h-10 rounded-xl bg-white/5" />
      <div className="h-10 rounded-xl bg-white/5" />
    </div>
    <div className="h-10 w-full rounded-xl bg-white/5" />
  </div>
);

// ===========================================================================
// Main component
// ===========================================================================
export const QuizManager: React.FC = () => {
  const { userData } = useAuth();
  const navigate = useNavigate();

  const isAdminOrAssistant =
    userData?.role === 'admin' ||
    userData?.role === 'chorus_admin' ||
    userData?.role === 'assistant';

  const effectiveGroupId = resolveEffectiveGroupId(userData);

  // State
  const [quizzes, setQuizzes] = useState<Quiz[]>([]);
  const [submissions, setSubmissions] = useState<Record<string, QuizSubmission>>({});
  const [choruses, setChoruses] = useState<ChorusGroup[]>([]);
  const [loading, setLoading] = useState(true);
  const [errorMsg, setErrorMsg] = useState('');
  const [successMsg, setSuccessMsg] = useState('');

  // Filters
  const [selectedGroup, setSelectedGroup] = useState<string>(
    isAdminOrAssistant ? 'all' : effectiveGroupId,
  );
  const [selectedSubject, setSelectedSubject] = useState<'all' | StudySubject>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [sortBy, setSortBy] = useState<'createdDesc' | 'endAsc'>('createdDesc');

  // ---- Load choruses (for the group filter dropdown) from the single
  //      `groups` collection — no auto-seeding here; seeding is centralized
  //      (GroupContext / ManageGroups). ----
  useEffect(() => {
    let mounted = true;
    getDocs(query(collection(db, 'groups'), orderBy('order', 'asc')))
      .then((snap) => {
        if (!mounted) return;
        const list = snap.docs.map((d) => ({ id: d.id, ...(d.data() as Omit<ChorusGroup, 'id'>) }));
        setChoruses(list);
      })
      .catch((err) => console.warn('QuizManager: groups load failed', err));
    return () => { mounted = false; };
  }, []);

  // ---- Subscribe to all quizzes ----
  useEffect(() => {
    setLoading(true);
    setErrorMsg('');
    let unsub = () => {};
    try {
      const q = query(collection(db, 'quizzes'), orderBy('createdAt', 'desc'));
      unsub = onSnapshot(
        q,
        (snap) => {
          const list = snap.docs.map((d) => ({ id: d.id, ...(d.data() as Omit<Quiz, 'id'>) }));
          setQuizzes(list);
          setLoading(false);
        },
        (err) => {
          console.error('QuizManager: quizzes listener failed', err);
          setErrorMsg('تعذّر تحميل الاختبارات من الخادم. حاول مرة أخرى.');
          setLoading(false);
        },
      );
    } catch (err) {
      console.error('QuizManager: query setup failed', err);
      setErrorMsg('حدث خطأ غير متوقع أثناء تحميل الاختبارات.');
      setLoading(false);
    }
    return () => unsub();
  }, []);

  // ---- Subscribe to current deacon's submissions (so we can show status) ----
  useEffect(() => {
    if (!userData?.id) return;
    let unsub = () => {};
    try {
      const q = query(
        collection(db, 'quiz_submissions'),
        where('deaconId', '==', userData.id),
      );
      unsub = onSnapshot(
        q,
        (snap) => {
          const map: Record<string, QuizSubmission> = {};
          snap.docs.forEach((d) => {
            const sub = { id: d.id, ...(d.data() as Omit<QuizSubmission, 'id'>) };
            if (sub.quizId) map[sub.quizId] = sub;
          });
          setSubmissions(map);
        },
        (err) => console.warn('QuizManager: submissions listener failed', err),
      );
    } catch (err) {
      console.warn('QuizManager: submissions query failed', err);
    }
    return () => unsub();
  }, [userData?.id]);

  // ---- Filtering ----
  const filteredQuizzes = useMemo(() => {
    const q = (searchQuery || '').trim().toLowerCase();
    const list = quizzes.filter((quiz) => {
      // Group filter: "all" shows everything; otherwise match quiz.groupId==='all' OR quiz.groupId===selectedGroup
      if (selectedGroup !== 'all' && quiz.groupId !== 'all' && quiz.groupId !== selectedGroup) {
        return false;
      }
      // Subject filter
      if (selectedSubject !== 'all' && quiz.subject !== selectedSubject) return false;
      // Search filter
      if (q) {
        const hay = `${quiz.title || ''} ${quiz.description || ''}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    // Sort
    if (sortBy === 'endAsc') {
      list.sort((a, b) => {
        const aTime = a.endDate ? new Date(a.endDate).getTime() : Infinity;
        const bTime = b.endDate ? new Date(b.endDate).getTime() : Infinity;
        return aTime - bTime;
      });
    } else {
      // createdDesc (default) — already from query, but re-sort defensively.
      list.sort((a, b) =>
        new Date(b.createdAt || 0).getTime() - new Date(a.createdAt || 0).getTime(),
      );
    }
    return list;
  }, [quizzes, selectedGroup, selectedSubject, searchQuery, sortBy]);

  // ---- Stats summary (admins only) ----
  const stats = useMemo(() => {
    const now = new Date();
    let activeCount = 0;
    quizzes.forEach((quiz) => {
      const s = getQuizStatus(quiz);
      if (s.key === 'active') activeCount += 1;
    });
    // Submission count + pass rate across all quizzes visible to this admin
    const allSubs: QuizSubmission[] = Object.values(submissions);
    const subCount = allSubs.length;
    const passCount = allSubs.filter((s) => s.passed).length;
    const passRate = subCount > 0 ? Math.round((passCount / subCount) * 100) : 0;
    return {
      total: quizzes.length,
      active: activeCount,
      submissions: subCount,
      passRate,
    };
  }, [quizzes, submissions]);

  // ---- Admin actions ----
  const handleDelete = async (quiz: Quiz) => {
    const ok = window.confirm(
      `هل أنت متأكد من حذف الاختبار "${quiz.title}"؟ سيتم مسح بياناته بالكامل.`,
    );
    if (!ok) return;
    try {
      await deleteDoc(doc(db, 'quizzes', quiz.id));
      setSuccessMsg('تم حذف الاختبار بنجاح.');
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error('QuizManager: delete failed', err);
      setErrorMsg('تعذّر حذف الاختبار: ' + (err?.message || 'خطأ غير معروف'));
      setTimeout(() => setErrorMsg(''), 5000);
    }
  };

  const handleToggleActive = async (quiz: Quiz) => {
    try {
      await updateDoc(doc(db, 'quizzes', quiz.id), { active: !quiz.active });
      setSuccessMsg(quiz.active ? 'تم تعطيل الاختبار.' : 'تم تفعيل الاختبار.');
      setTimeout(() => setSuccessMsg(''), 3000);
    } catch (err: any) {
      console.error('QuizManager: toggle active failed', err);
      setErrorMsg('تعذّر تحديث حالة الاختبار: ' + (err?.message || 'خطأ غير معروف'));
      setTimeout(() => setErrorMsg(''), 5000);
    }
  };

  // ---- Render helpers ----
  const renderGroupLabel = (groupId: string): string => {
    if (groupId === 'all') return 'عام لكل الخوارس';
    const c = choruses.find((g) => g.id === groupId);
    return c?.name || groupId;
  };

  // =========================================================================
  return (
    <div className="space-y-6 max-w-7xl mx-auto pb-12">
      {/* ===== Header ===== */}
      <div className="glass rounded-3xl p-6 md:p-8 animate-fade-in-up">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <div className="p-4 rounded-2xl bg-white/10 border border-white/15 shadow-inner animate-float">
              <FileQuestion className="w-8 h-8 text-[var(--color-gold)]" />
            </div>
            <div>
              <h1 className="text-3xl md:text-4xl font-black text-gradient-gold">
                الاختبارات
              </h1>
              <p className="text-sm text-[var(--color-text-muted)] mt-1">
                اختبر معلوماتك في الألحان والطقس والكتاب المقدس
              </p>
            </div>
          </div>

          {isAdminOrAssistant && (
            <button
              onClick={() => navigate('/quizzes/create')}
              className="btn-glow btn-gold inline-flex items-center justify-center gap-2 self-start md:self-auto"
            >
              <Plus className="w-5 h-5" />
              <span>إنشاء اختبار جديد</span>
            </button>
          )}
        </div>
      </div>

      {/* ===== Toasts ===== */}
      {errorMsg && (
        <div className="glass-soft rounded-2xl p-4 flex items-center gap-3 border border-rose-500/30 animate-fade-in">
          <AlertCircle className="w-5 h-5 text-[var(--color-rose)] flex-shrink-0" />
          <span className="text-sm font-bold text-[var(--color-rose-soft)]">{errorMsg}</span>
        </div>
      )}
      {successMsg && (
        <div className="glass-soft rounded-2xl p-4 flex items-center gap-3 border border-emerald-500/30 animate-fade-in">
          <CheckCircle2 className="w-5 h-5 text-[var(--color-emerald)] flex-shrink-0" />
          <span className="text-sm font-bold text-[var(--color-emerald-soft)]">{successMsg}</span>
        </div>
      )}

      {/* ===== Stats summary (admins only) ===== */}
      {isAdminOrAssistant && !loading && (
        <div className="grid grid-cols-2 md:grid-cols-4 gap-3 animate-fade-in-up stagger-1">
          <div className="glass-soft rounded-2xl p-4">
            <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
              <FileQuestion className="w-4 h-4" />
              <span>إجمالي الاختبارات</span>
            </div>
            <div className="text-2xl font-black text-gradient-purple">{stats.total}</div>
          </div>
          <div className="glass-soft rounded-2xl p-4">
            <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
              <Sparkles className="w-4 h-4" />
              <span>نشطة الآن</span>
            </div>
            <div className="text-2xl font-black text-gradient-emerald">{stats.active}</div>
          </div>
          <div className="glass-soft rounded-2xl p-4">
            <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
              <Users className="w-4 h-4" />
              <span>إجمالي التسليمات</span>
            </div>
            <div className="text-2xl font-black text-gradient-gold">{stats.submissions}</div>
          </div>
          <div className="glass-soft rounded-2xl p-4">
            <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
              <BarChart3 className="w-4 h-4" />
              <span>نسبة النجاح</span>
            </div>
            <div className="text-2xl font-black text-gradient-gold">{stats.passRate}%</div>
          </div>
        </div>
      )}

      {/* ===== Filters bar ===== */}
      <div className="glass rounded-2xl p-4 animate-fade-in-up stagger-2">
        <div className="flex flex-col md:flex-row items-stretch md:items-center gap-3">
          {/* Group selector (admins only) */}
          {isAdminOrAssistant ? (
            <div className="flex items-center gap-2 flex-1 min-w-[180px]">
              <Filter className="w-4 h-4 text-[var(--color-text-muted)] flex-shrink-0" />
              <select
                value={selectedGroup}
                onChange={(e) => setSelectedGroup(e.target.value)}
                className="input-premium !py-2 !px-3 text-sm"
              >
                <option value="all">كل الخوارس</option>
                {choruses.map((c) => (
                  <option key={c.id} value={c.id}>{c.name}</option>
                ))}
              </select>
            </div>
          ) : null}

          {/* Subject filter */}
          <div className="flex items-center gap-2 flex-1 min-w-[180px]">
            <Sparkles className="w-4 h-4 text-[var(--color-gold)] flex-shrink-0" />
            <select
              value={selectedSubject}
              onChange={(e) => setSelectedSubject(e.target.value as 'all' | StudySubject)}
              className="input-premium !py-2 !px-3 text-sm"
            >
              <option value="all">كل المواد</option>
              {ALL_SUBJECTS.map((s) => (
                <option key={s} value={s}>
                  {SUBJECTS[s].icon} {SUBJECTS[s].label}
                </option>
              ))}
            </select>
          </div>

          {/* Sort */}
          <div className="flex items-center gap-2 flex-1 min-w-[160px]">
            <Calendar className="w-4 h-4 text-[var(--color-purple-soft)] flex-shrink-0" />
            <select
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as 'createdDesc' | 'endAsc')}
              className="input-premium !py-2 !px-3 text-sm"
            >
              <option value="createdDesc">الأحدث أولاً</option>
              <option value="endAsc">قرب الانتهاء</option>
            </select>
          </div>

          {/* Search */}
          <div className="relative flex-1 min-w-[200px]">
            <Search className="w-4 h-4 text-[var(--color-text-muted)] absolute right-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              placeholder="ابحث عن اختبار..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="input-premium !py-2 !pr-10 text-sm"
            />
          </div>
        </div>
      </div>

      {/* ===== Quiz grid ===== */}
      {loading ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
          {[0, 1, 2, 3, 4, 5].map((i) => (
            <SkeletonCard key={i} />
          ))}
        </div>
      ) : filteredQuizzes.length === 0 ? (
        <div className="card-premium p-12 text-center animate-fade-in-up">
          <FileQuestion className="w-16 h-16 text-[var(--color-text-subtle)] mx-auto mb-4 animate-bounce-soft" />
          <p className="text-lg font-bold text-[var(--color-text)] mb-2">
            لا توجد اختبارات متاحة حالياً
          </p>
          <p className="text-sm text-[var(--color-text-muted)] mb-6">
            يقوم الخدام بجدولة الامتحانات ومسابقات الألحان دورياً — عُد قريباً!
          </p>
          {isAdminOrAssistant && (
            <button
              onClick={() => navigate('/quizzes/create')}
              className="btn-glow btn-gold inline-flex items-center gap-2 mx-auto"
            >
              <Plus className="w-5 h-5" />
              <span>أنشئ أول اختبار</span>
            </button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
          {filteredQuizzes.map((quiz, idx) => {
            const status = getQuizStatus(quiz);
            const subj = SUBJECTS[quiz.subject] || SUBJECTS.hymns;
            const submission = submissions[quiz.id];
            const deaconPassed = submission?.passed === true;
            const deaconFailed = submission && !submission.passed;
            const canTake =
              status.key === 'active' &&
              (!submission || quiz.allowRetake);
            const canViewResults = !!submission;

            return (
              <div
                key={quiz.id}
                className={`card-premium p-5 flex flex-col justify-between animate-fade-in-up stagger-${Math.min(idx + 1, 6)}`}
              >
                <div>
                  {/* Header row: subject badge + status badge */}
                  <div className="flex items-start justify-between gap-2 mb-3">
                    <span className={`badge-glow ${subj.badge === 'badge-glow' ? '' : subj.badge}`}>
                      <span>{subj.icon}</span>
                      <span>{subj.label}</span>
                    </span>
                    <span className={status.badge}>{status.label}</span>
                  </div>

                  {/* Title + description */}
                  <h3 className="font-black text-lg text-[var(--color-text)] leading-snug mb-1">
                    {quiz.title}
                  </h3>
                  {quiz.description && (
                    <p className="text-xs text-[var(--color-text-muted)] line-clamp-2 leading-relaxed mb-3">
                      {quiz.description}
                    </p>
                  )}

                  {/* Stats grid */}
                  <div className="grid grid-cols-2 gap-2 bg-white/5 rounded-xl p-3 mb-3 text-xs text-[var(--color-text-muted)]">
                    <div className="flex items-center gap-1.5">
                      <FileQuestion className="w-3.5 h-3.5 text-[var(--color-purple-soft)]" />
                      <span>{quiz.questions?.length || 0} أسئلة</span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <Award className="w-3.5 h-3.5 text-[var(--color-gold)]" />
                      <span>{quiz.totalPoints || 0} نقطة</span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <Clock className="w-3.5 h-3.5 text-[var(--color-sky-soft)]" />
                      <span>{quiz.timeLimitMinutes ? `${quiz.timeLimitMinutes} دقيقة` : 'بدون مؤقت'}</span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <CheckCircle2 className="w-3.5 h-3.5 text-[var(--color-emerald)]" />
                      <span>نجاح {quiz.passingPercentage}%</span>
                    </div>
                  </div>

                  {/* Date range */}
                  {(quiz.startDate || quiz.endDate) && (
                    <div className="flex items-center justify-between text-[11px] text-[var(--color-text-subtle)] mb-3">
                      {quiz.startDate && (
                        <span className="flex items-center gap-1">
                          <Calendar className="w-3 h-3" />
                          من {new Date(quiz.startDate).toLocaleDateString('ar-EG')}
                        </span>
                      )}
                      {quiz.endDate && (
                        <span className="flex items-center gap-1">
                          <Calendar className="w-3 h-3" />
                          حتى {new Date(quiz.endDate).toLocaleDateString('ar-EG')}
                        </span>
                      )}
                    </div>
                  )}

                  {/* Group label (admins only) */}
                  {isAdminOrAssistant && (
                    <div className="text-[11px] text-[var(--color-text-subtle)] mb-3">
                      الخورس: {renderGroupLabel(quiz.groupId)}
                    </div>
                  )}

                  {/* Deacon's submission status badge */}
                  {userData?.role === 'deacon' && submission && (
                    <div className="mb-3">
                      {deaconPassed ? (
                        <span className="badge-emerald">
                          <CheckCircle2 className="w-3.5 h-3.5" />
                          اجتزت بنسبة {submission.percentage}%
                        </span>
                      ) : (
                        <span className="badge-rose">
                          <XCircle className="w-3.5 h-3.5" />
                          لم تجتز ({submission.percentage}%)
                        </span>
                      )}
                    </div>
                  )}
                </div>

                {/* Action row */}
                <div className="pt-3 border-t border-white/10 flex items-center justify-between gap-2">
                  {/* Deacon actions */}
                  {userData?.role === 'deacon' ? (
                    <div className="flex items-center gap-2 w-full">
                      {canTake && (
                        <button
                          onClick={() => navigate(`/quizzes/${quiz.id}`)}
                          className="btn-glow btn-gold flex-1 inline-flex items-center justify-center gap-2 !py-2 text-sm"
                        >
                          <Play className="w-4 h-4 fill-current" />
                          <span>ابدأ الاختبار</span>
                        </button>
                      )}
                      {canViewResults && (
                        <button
                          onClick={() => navigate(`/quizzes/${quiz.id}/results`)}
                          className="btn-glow btn-emerald flex-1 inline-flex items-center justify-center gap-2 !py-2 text-sm"
                        >
                          <Eye className="w-4 h-4" />
                          <span>عرض النتائج</span>
                        </button>
                      )}
                      {!canTake && !canViewResults && (
                        <span className="text-xs text-[var(--color-text-subtle)] w-full text-center">
                          {status.label}
                        </span>
                      )}
                    </div>
                  ) : (
                    <div className="flex items-center justify-between w-full gap-2">
                      <div className="flex items-center gap-1.5">
                        <button
                          onClick={() => navigate(`/quizzes/${quiz.id}/results`)}
                          className="px-3 py-2 rounded-xl text-xs font-bold inline-flex items-center gap-1.5 bg-white/5 hover:bg-white/10 text-[var(--color-purple-soft)] border border-[var(--color-purple)]/30 transition-colors"
                          title="كشف الدرجات"
                        >
                          <Eye className="w-3.5 h-3.5" />
                          <span>النتائج</span>
                        </button>
                        <button
                          onClick={() => navigate(`/quizzes/create?edit=${quiz.id}`)}
                          className="px-3 py-2 rounded-xl text-xs font-bold inline-flex items-center gap-1.5 bg-white/5 hover:bg-white/10 text-[var(--color-gold-soft)] border border-[var(--color-gold)]/30 transition-colors"
                          title="تعديل"
                        >
                          <Edit2 className="w-3.5 h-3.5" />
                          <span>تعديل</span>
                        </button>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <button
                          onClick={() => handleToggleActive(quiz)}
                          className={`px-2.5 py-2 rounded-xl text-xs font-bold border transition-colors ${
                            quiz.active
                              ? 'border-[var(--color-gold)]/40 text-[var(--color-gold-soft)] hover:bg-[var(--color-gold)]/10'
                              : 'border-[var(--color-emerald)]/40 text-[var(--color-emerald-soft)] hover:bg-[var(--color-emerald)]/10'
                          }`}
                          title={quiz.active ? 'تعطيل' : 'تفعيل'}
                        >
                          {quiz.active ? 'تعطيل' : 'تفعيل'}
                        </button>
                        <button
                          onClick={() => handleDelete(quiz)}
                          className="p-2 rounded-xl text-xs font-bold text-[var(--color-rose-soft)] hover:bg-[var(--color-rose)]/10 border border-[var(--color-rose)]/30 transition-colors"
                          title="حذف"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
