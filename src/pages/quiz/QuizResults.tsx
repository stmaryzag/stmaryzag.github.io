// ============================================================================
// QuizResults — Premium quiz results viewer (deacon's own + admin all-submissions)
// ============================================================================
import React, { useEffect, useMemo, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import {
  doc, getDoc, collection, query, where, getDocs, orderBy,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { animateNumber, fireConfetti } from '../../lib/gamification';
import {
  Quiz, QuizSubmission, QuizSubmissionAnswer, QuizQuestion, ChorusGroup,
} from '../../types';
import {
  ArrowRight, Award, CheckCircle2, XCircle, Users, Download,
  Loader2, Sparkles, Trophy, BarChart3, Percent, Search, Filter,
  AlertCircle, FileQuestion, Clock, Crown,
} from 'lucide-react';
import * as XLSX from 'xlsx';

// ---------------------------------------------------------------------------
// Sort keys for the all-submissions table
// ---------------------------------------------------------------------------
type SortKey = 'deaconName' | 'groupId' | 'score' | 'percentage' | 'submittedAt';
type SortDir = 'asc' | 'desc';

// ===========================================================================
// Animated score circle — uses SVG stroke-dasharray + count-up number
// ===========================================================================
const ScoreCircle: React.FC<{ percentage: number; passed: boolean }> = ({ percentage, passed }) => {
  const [displayed, setDisplayed] = useState(0);
  const radius = 80;
  const circumference = 2 * Math.PI * radius;
  const safePct = Math.max(0, Math.min(100, percentage));
  const offset = circumference - (safePct / 100) * circumference;

  useEffect(() => {
    setDisplayed(0);
    animateNumber(0, safePct, 1200, (v) => setDisplayed(v));
  }, [safePct]);

  const stroke = passed ? 'var(--color-emerald)' : 'var(--color-rose)';
  const glow = passed
    ? 'drop-shadow(0 0 10px rgba(16, 185, 129, 0.6))'
    : 'drop-shadow(0 0 10px rgba(244, 63, 94, 0.6))';

  return (
    <div className="relative inline-flex items-center justify-center" style={{ width: 200, height: 200 }}>
      <svg width="200" height="200" className="-rotate-90" style={{ filter: glow }}>
        <defs>
          <linearGradient id="scoreGradient" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor={passed ? '#6EE7B7' : '#FDA4AF'} />
            <stop offset="100%" stopColor={passed ? '#10B981' : '#F43F5E'} />
          </linearGradient>
        </defs>
        {/* Track */}
        <circle
          cx="100" cy="100" r={radius}
          fill="none" stroke="rgba(35, 45, 92, 0.6)" strokeWidth="14"
        />
        {/* Progress */}
        <circle
          cx="100" cy="100" r={radius}
          fill="none" stroke="url(#scoreGradient)" strokeWidth="14"
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          style={{ transition: 'stroke-dashoffset 1.2s cubic-bezier(0.34, 1.56, 0.64, 1)' }}
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center animate-count-up">
        <span className="text-5xl font-black text-gradient-gold">{displayed}%</span>
        <span className="text-xs text-[var(--color-text-muted)] font-bold mt-1">
          {passed ? 'ناجح' : 'راسب'}
        </span>
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------
// Question breakdown card
// ---------------------------------------------------------------------------
const QuestionBreakdown: React.FC<{
  question: QuizQuestion;
  answer?: QuizSubmission['answers'][string];
  showCorrect: boolean;
  index: number;
}> = ({ question, answer, showCorrect, index }) => {
  const isCorrect = answer?.isCorrect === true;
  const awardedPoints = answer?.awardedPoints ?? 0;

  const formatAnswer = (optIds?: string[], text?: string): string => {
    if (text) return text;
    if (optIds && question.options) {
      return optIds
        .map((id) => question.options?.find((o) => o.id === id)?.text || '')
        .filter(Boolean)
        .join('، ');
    }
    return '—';
  };

  return (
    <div className="card-premium p-4 animate-fade-in-up">
      <div className="flex items-start justify-between gap-3 mb-3">
        <div className="flex items-start gap-2 flex-1">
          <span className="badge-glow flex-shrink-0">سؤال {index + 1}</span>
          <p className="text-sm font-bold text-[var(--color-text)] leading-snug">{question.prompt}</p>
        </div>
        <span className={`badge-${isCorrect ? 'emerald' : 'rose'} flex-shrink-0`}>
          {awardedPoints} / {question.points} نقطة
        </span>
      </div>

      {/* User's answer */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-2 text-xs">
        <div className={`rounded-xl p-3 border ${
          isCorrect
            ? 'bg-[var(--color-emerald)]/10 border-[var(--color-emerald)]/30'
            : 'bg-[var(--color-rose)]/10 border-[var(--color-rose)]/30'
        }`}>
          <div className="flex items-center gap-1.5 text-[var(--color-text-muted)] mb-1 font-bold">
            {isCorrect
              ? <CheckCircle2 className="w-3.5 h-3.5 text-[var(--color-emerald)]" />
              : <XCircle className="w-3.5 h-3.5 text-[var(--color-rose)]" />}
            <span>إجابتك</span>
          </div>
          <div className="font-bold text-[var(--color-text)]">
            {formatAnswer(answer?.selectedOptionIds, answer?.textAnswer)}
          </div>
        </div>

        {/* Correct answer (only if showCorrectAnswers and not correct) */}
        {showCorrect && !isCorrect && (
          <div className="rounded-xl p-3 border bg-[var(--color-emerald)]/10 border-[var(--color-emerald)]/30">
            <div className="flex items-center gap-1.5 text-[var(--color-emerald-soft)] mb-1 font-bold">
              <CheckCircle2 className="w-3.5 h-3.5" />
              <span>الإجابة الصحيحة</span>
            </div>
            <div className="font-bold text-[var(--color-text)]">
              {formatAnswer(question.correctOptionIds, question.correctTextAnswer)}
            </div>
          </div>
        )}
      </div>

      {/* Explanation (if exists) */}
      {question.explanation && (
        <div className="mt-3 text-xs text-[var(--color-text-muted)] bg-white/5 rounded-xl p-3 border border-white/10">
          <Sparkles className="w-3.5 h-3.5 text-[var(--color-gold)] inline-block ml-1" />
          <span>{question.explanation}</span>
        </div>
      )}
    </div>
  );
};

// ===========================================================================
// Main component
// ===========================================================================
export const QuizResults: React.FC = () => {
  const { quizId } = useParams<{ quizId: string }>();
  const { userData } = useAuth();
  const navigate = useNavigate();

  const isAdminOrAssistant =
    userData?.role === 'admin' ||
    userData?.role === 'chorus_admin' ||
    userData?.role === 'assistant';

  // State
  const [quiz, setQuiz] = useState<Quiz | null>(null);
  const [mySubmission, setMySubmission] = useState<QuizSubmission | null>(null);
  const [allSubmissions, setAllSubmissions] = useState<QuizSubmission[]>([]);
  const [choruses, setChoruses] = useState<ChorusGroup[]>([]);
  const [loading, setLoading] = useState(true);
  const [errorMsg, setErrorMsg] = useState('');
  const [view, setView] = useState<'mine' | 'all'>('mine');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedGroup, setSelectedGroup] = useState('all');
  const [sortKey, setSortKey] = useState<SortKey>('percentage');
  const [sortDir, setSortDir] = useState<SortDir>('desc');
  const [expandedRow, setExpandedRow] = useState<string | null>(null);

  // ---- Load choruses (for group name lookups) from the single `groups`
  //      collection — no auto-seeding here; seeding is centralized
  //      (GroupContext / ManageGroups). ----
  useEffect(() => {
    let mounted = true;
    getDocs(query(collection(db, 'groups'), orderBy('order', 'asc')))
      .then((snap) => {
        if (!mounted) return;
        setChoruses(snap.docs.map((d) => ({ id: d.id, ...(d.data() as Omit<ChorusGroup, 'id'>) })));
      })
      .catch((err) => console.warn('QuizResults: groups load failed', err));
    return () => { mounted = false; };
  }, []);

  // ---- Load quiz + submissions ----
  useEffect(() => {
    if (!quizId || !userData?.id) return;
    let mounted = true;
    setLoading(true);
    setErrorMsg('');

    const load = async () => {
      try {
        // 1. Fetch quiz
        const quizDoc = await getDoc(doc(db, 'quizzes', quizId));
        if (!quizDoc.exists()) {
          setErrorMsg('الاختبار غير موجود أو تم حذفه.');
          setLoading(false);
          return;
        }
        if (!mounted) return;
        setQuiz({ id: quizDoc.id, ...(quizDoc.data() as Omit<Quiz, 'id'>) });

        // 2. Fetch current user's submission
        const subId = `${quizId}_${userData.id}`;
        const subDoc = await getDoc(doc(db, 'quiz_submissions', subId));
        if (mounted && subDoc.exists()) {
          setMySubmission({ id: subDoc.id, ...(subDoc.data() as Omit<QuizSubmission, 'id'>) });
        }

        // 3. For admins: fetch ALL submissions for this quiz
        if (isAdminOrAssistant) {
          const q = query(collection(db, 'quiz_submissions'), where('quizId', '==', quizId));
          const snap = await getDocs(q);
          if (!mounted) return;
          const list = snap.docs.map((d) => ({
            id: d.id, ...(d.data() as Omit<QuizSubmission, 'id'>),
          }));
          list.sort((a, b) => (b.percentage || 0) - (a.percentage || 0));
          setAllSubmissions(list);
        }
      } catch (err: any) {
        console.error('QuizResults: load failed', err);
        if (mounted) {
          setErrorMsg('تعذّر تحميل نتائج الاختبار: ' + (err?.message || 'خطأ غير معروف'));
        }
      } finally {
        if (mounted) setLoading(false);
      }
    };
    load();

    return () => { mounted = false; };
  }, [quizId, userData?.id, isAdminOrAssistant]);

  // ---- Fire confetti on pass (once) ----
  useEffect(() => {
    if (mySubmission?.passed && view === 'mine') {
      fireConfetti(60, 4500);
    }
  }, [mySubmission?.passed, view]);

  // ---- Compute rank for current user (across all submissions) ----
  const myRank = useMemo(() => {
    if (!mySubmission || allSubmissions.length === 0) return null;
    const sorted = [...allSubmissions].sort((a, b) => (b.percentage || 0) - (a.percentage || 0));
    const idx = sorted.findIndex((s) => s.deaconId === userData?.id);
    return idx >= 0 ? idx + 1 : null;
  }, [mySubmission, allSubmissions, userData?.id]);

  // ---- Filtered + sorted submissions for admin view ----
  const filteredSubmissions = useMemo(() => {
    const q = (searchQuery || '').trim().toLowerCase();
    const list = allSubmissions.filter((sub) => {
      if (selectedGroup !== 'all' && sub.groupId !== selectedGroup) return false;
      if (q && !(sub.deaconName || '').toLowerCase().includes(q)) return false;
      return true;
    });

    list.sort((a, b) => {
      let cmp = 0;
      switch (sortKey) {
        case 'deaconName':
          cmp = (a.deaconName || '').localeCompare(b.deaconName || '', 'ar');
          break;
        case 'groupId':
          cmp = (a.groupId || '').localeCompare(b.groupId || '');
          break;
        case 'score':
          cmp = (a.score || 0) - (b.score || 0);
          break;
        case 'percentage':
          cmp = (a.percentage || 0) - (b.percentage || 0);
          break;
        case 'submittedAt':
          cmp = new Date(a.submittedAt || 0).getTime() - new Date(b.submittedAt || 0).getTime();
          break;
      }
      return sortDir === 'asc' ? cmp : -cmp;
    });
    return list;
  }, [allSubmissions, searchQuery, selectedGroup, sortKey, sortDir]);

  // ---- Summary stats for admin view ----
  const adminSummary = useMemo(() => {
    const total = allSubmissions.length;
    const passCount = allSubmissions.filter((s) => s.passed).length;
    const failCount = total - passCount;
    const avgScore = total > 0
      ? Math.round(allSubmissions.reduce((sum, s) => sum + (s.percentage || 0), 0) / total)
      : 0;
    const topScorer = [...allSubmissions].sort((a, b) => (b.percentage || 0) - (a.percentage || 0))[0] || null;
    return { total, passCount, failCount, avgScore, topScorer };
  }, [allSubmissions]);

  // ---- Excel export ----
  const exportExcel = () => {
    if (!filteredSubmissions.length) return;
    const rows = filteredSubmissions.map((s, idx) => ({
      '#': idx + 1,
      'اسم الشماس': s.deaconName || '',
      'الخورس': chorusName(s.groupId),
      'الدرجة': s.score ?? 0,
      'إجمالي الدرجات': s.totalPoints ?? 0,
      'النسبة المئوية': `${s.percentage ?? 0}%`,
      'النقاط المضافة': s.pointsAwarded ?? 0,
      'النتيجة': s.passed ? 'ناجح' : 'راسب',
      'تاريخ التسليم': s.submittedAt
        ? new Date(s.submittedAt).toLocaleString('ar-EG')
        : '',
    }));

    const ws = XLSX.utils.json_to_sheet(rows);
    // RTL hint for Excel
    (ws as any)['!cols'] = [
      { wch: 5 }, { wch: 25 }, { wch: 20 }, { wch: 10 }, { wch: 15 },
      { wch: 15 }, { wch: 15 }, { wch: 12 }, { wch: 25 },
    ];
    const wb = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(wb, ws, 'كشف الدرجات');
    const fileName = `كشف_درجات_${quiz?.title || 'الاختبار'}.xlsx`;
    XLSX.writeFile(wb, fileName);
  };

  // ---- Helpers ----
  const chorusName = (gid?: string): string => {
    if (!gid) return '—';
    if (gid === 'all') return 'عام';
    return choruses.find((c) => c.id === gid)?.name || gid;
  };

  const totalSeconds = useMemo(() => {
    if (!mySubmission?.answers) return 0;
    const answers: QuizSubmissionAnswer[] = Object.values(mySubmission.answers);
    return answers.reduce(
      (sum, a) => sum + (a?.timeSpentSeconds || 0), 0,
    );
  }, [mySubmission]);

  const formatDuration = (sec: number): string => {
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    if (m > 0) return `${m} دقيقة ${s} ثانية`;
    return `${s} ثانية`;
  };

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    } else {
      setSortKey(key);
      setSortDir(key === 'deaconName' ? 'asc' : 'desc');
    }
  };

  // =========================================================================
  if (loading) {
    return (
      <div className="max-w-5xl mx-auto p-12 text-center">
        <Loader2 className="w-10 h-10 animate-spin mx-auto text-[var(--color-gold)]" />
        <p className="mt-4 font-bold text-[var(--color-text-muted)]">جاري تحميل النتائج...</p>
      </div>
    );
  }

  if (errorMsg && !quiz) {
    return (
      <div className="max-w-3xl mx-auto space-y-4">
        <button
          onClick={() => navigate('/quizzes')}
          className="inline-flex items-center gap-2 text-[var(--color-text-muted)] hover:text-[var(--color-text)] font-bold text-sm"
        >
          <ArrowRight className="w-4 h-4" />
          <span>العودة للاختبارات</span>
        </button>
        <div className="card-premium p-8 text-center">
          <AlertCircle className="w-12 h-12 text-[var(--color-rose)] mx-auto mb-3" />
          <p className="text-[var(--color-text)] font-bold mb-2">{errorMsg}</p>
        </div>
      </div>
    );
  }

  // ---- No submission yet (deacon view) ----
  if (!mySubmission && !isAdminOrAssistant) {
    return (
      <div className="max-w-3xl mx-auto space-y-4">
        <button
          onClick={() => navigate('/quizzes')}
          className="inline-flex items-center gap-2 text-[var(--color-text-muted)] hover:text-[var(--color-text)] font-bold text-sm"
        >
          <ArrowRight className="w-4 h-4" />
          <span>العودة للاختبارات</span>
        </button>
        <div className="card-premium p-8 text-center animate-fade-in-up">
          <FileQuestion className="w-16 h-16 text-[var(--color-text-subtle)] mx-auto mb-4 animate-bounce-soft" />
          <p className="text-lg font-bold text-[var(--color-text)] mb-2">
            لم تقم بأداء هذا الاختبار بعد
          </p>
          <p className="text-sm text-[var(--color-text-muted)] mb-6">
            {quiz?.title}
          </p>
          <button
            onClick={() => navigate(`/quizzes/${quizId}`)}
            className="btn-glow btn-gold inline-flex items-center gap-2 mx-auto"
          >
            <Sparkles className="w-5 h-5" />
            <span>ابدأ الاختبار الآن</span>
          </button>
        </div>
      </div>
    );
  }

  // ---- Render ----
  return (
    <div className="max-w-5xl mx-auto space-y-6 pb-12">
      {/* Top bar: back + export */}
      <div className="flex items-center justify-between animate-fade-in">
        <button
          onClick={() => navigate('/quizzes')}
          className="inline-flex items-center gap-2 text-[var(--color-text-muted)] hover:text-[var(--color-text)] font-bold text-sm"
        >
          <ArrowRight className="w-4 h-4" />
          <span>العودة للاختبارات</span>
        </button>

        {view === 'all' && (
          <button
            onClick={exportExcel}
            disabled={filteredSubmissions.length === 0}
            className="btn-glow btn-emerald inline-flex items-center gap-2 !py-2 text-sm"
          >
            <Download className="w-4 h-4" />
            <span>تصدير Excel</span>
          </button>
        )}
      </div>

      {/* Error toast */}
      {errorMsg && (
        <div className="glass-soft rounded-2xl p-4 flex items-center gap-3 border border-rose-500/30 animate-fade-in">
          <AlertCircle className="w-5 h-5 text-[var(--color-rose)] flex-shrink-0" />
          <span className="text-sm font-bold text-[var(--color-rose-soft)]">{errorMsg}</span>
        </div>
      )}

      {/* View toggle (admin only) */}
      {isAdminOrAssistant && (
        <div className="glass rounded-2xl p-2 inline-flex items-center gap-2 animate-fade-in">
          <button
            onClick={() => setView('mine')}
            className={`px-4 py-2 rounded-xl text-sm font-bold transition-all ${
              view === 'mine'
                ? 'bg-[var(--color-purple)] text-white shadow-md'
                : 'text-[var(--color-text-muted)] hover:text-[var(--color-text)]'
            }`}
          >
            نتيجتي
          </button>
          <button
            onClick={() => setView('all')}
            className={`px-4 py-2 rounded-xl text-sm font-bold transition-all ${
              view === 'all'
                ? 'bg-[var(--color-purple)] text-white shadow-md'
                : 'text-[var(--color-text-muted)] hover:text-[var(--color-text)]'
            }`}
          >
            كل النتائج ({allSubmissions.length})
          </button>
        </div>
      )}

      {/* =====================================================================
          PERSONAL VIEW
      ===================================================================== */}
      {view === 'mine' && mySubmission && quiz && (
        <div className="space-y-6">
          {/* Pass/Fail banner */}
          <div
            className={`rounded-3xl p-6 md:p-8 text-center animate-scale-in ${
              mySubmission.passed
                ? 'bg-gradient-to-br from-[var(--color-emerald)]/30 via-[var(--color-emerald-deep)]/20 to-transparent border border-[var(--color-emerald)]/40'
                : 'bg-gradient-to-br from-[var(--color-rose)]/30 via-[var(--color-rose-deep)]/20 to-transparent border border-[var(--color-rose)]/40'
            }`}
          >
            <div className="flex flex-col items-center gap-4">
              {mySubmission.passed ? (
                <Trophy className="w-16 h-16 text-[var(--color-gold)] animate-bounce-soft" />
              ) : (
                <XCircle className="w-16 h-16 text-[var(--color-rose)]" />
              )}
              <div>
                <h2 className="text-2xl md:text-3xl font-black text-[var(--color-text)] mb-1">
                  {mySubmission.passed ? 'مبروك! لقد اجتزت الاختبار 🎉' : 'لم تجتز الاختبار هذه المرة'}
                </h2>
                <p className="text-sm text-[var(--color-text-muted)]">{quiz.title}</p>
              </div>
            </div>
          </div>

          {/* Score circle + stats */}
          <div className="glass rounded-3xl p-6 md:p-8 grid grid-cols-1 md:grid-cols-2 gap-6 items-center animate-fade-in-up">
            <div className="flex justify-center">
              <ScoreCircle percentage={mySubmission.percentage} passed={mySubmission.passed} />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="glass-soft rounded-2xl p-4">
                <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
                  <Award className="w-4 h-4" />
                  <span>درجتك</span>
                </div>
                <div className="text-xl font-black text-[var(--color-text)]">
                  {mySubmission.score} / {mySubmission.totalPoints}
                </div>
              </div>
              <div className="glass-soft rounded-2xl p-4">
                <div className="flex items-center gap-2 text-[var(--color-gold-soft)] text-xs font-bold mb-1">
                  <Sparkles className="w-4 h-4" />
                  <span>نقاط مكتسبة</span>
                </div>
                <div className="text-xl font-black text-gradient-gold">
                  +{mySubmission.pointsAwarded}
                </div>
              </div>
              <div className="glass-soft rounded-2xl p-4">
                <div className="flex items-center gap-2 text-[var(--color-sky-soft)] text-xs font-bold mb-1">
                  <Clock className="w-4 h-4" />
                  <span>الوقت المستغرق</span>
                </div>
                <div className="text-sm font-black text-[var(--color-text)]">
                  {formatDuration(totalSeconds)}
                </div>
              </div>
              <div className="glass-soft rounded-2xl p-4">
                <div className="flex items-center gap-2 text-[var(--color-purple-soft)] text-xs font-bold mb-1">
                  <Crown className="w-4 h-4" />
                  <span>ترتيبك</span>
                </div>
                <div className="text-xl font-black text-gradient-purple">
                  {myRank ? `#${myRank}` : '—'}
                </div>
              </div>
            </div>
          </div>

          {/* Question-by-question breakdown */}
          {quiz.questions && quiz.questions.length > 0 && (
            <div className="space-y-3">
              <div className="flex items-center gap-2">
                <BarChart3 className="w-5 h-5 text-[var(--color-purple-soft)]" />
                <h3 className="text-lg font-black text-[var(--color-text)]">مراجعة الأسئلة</h3>
              </div>
              {quiz.questions.map((q, idx) => (
                <QuestionBreakdown
                  key={q.id}
                  question={q}
                  answer={mySubmission.answers?.[q.id]}
                  showCorrect={quiz.showCorrectAnswers !== false}
                  index={idx}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {/* Personal view but no submission (admin viewing "mine" without submitting) */}
      {view === 'mine' && !mySubmission && (
        <div className="card-premium p-8 text-center animate-fade-in-up">
          <FileQuestion className="w-16 h-16 text-[var(--color-text-subtle)] mx-auto mb-4 animate-bounce-soft" />
          <p className="text-lg font-bold text-[var(--color-text)] mb-2">
            لم تقم بأداء هذا الاختبار بعد
          </p>
          <p className="text-sm text-[var(--color-text-muted)] mb-6">{quiz?.title}</p>
          <button
            onClick={() => navigate(`/quizzes/${quizId}`)}
            className="btn-glow btn-gold inline-flex items-center gap-2 mx-auto"
          >
            <Sparkles className="w-5 h-5" />
            <span>ابدأ الاختبار الآن</span>
          </button>
        </div>
      )}

      {/* =====================================================================
          ALL SUBMISSIONS VIEW (admin only)
      ===================================================================== */}
      {view === 'all' && (
        <div className="space-y-6">
          {/* Summary */}
          <div className="grid grid-cols-2 md:grid-cols-5 gap-3 animate-fade-in-up">
            <div className="glass-soft rounded-2xl p-4">
              <div className="flex items-center gap-2 text-[var(--color-text-muted)] text-xs font-bold mb-1">
                <Users className="w-4 h-4" />
                <span>إجمالي المشاركين</span>
              </div>
              <div className="text-2xl font-black text-gradient-purple">{adminSummary.total}</div>
            </div>
            <div className="glass-soft rounded-2xl p-4">
              <div className="flex items-center gap-2 text-[var(--color-emerald-soft)] text-xs font-bold mb-1">
                <CheckCircle2 className="w-4 h-4" />
                <span>ناجح</span>
              </div>
              <div className="text-2xl font-black text-gradient-emerald">{adminSummary.passCount}</div>
            </div>
            <div className="glass-soft rounded-2xl p-4">
              <div className="flex items-center gap-2 text-[var(--color-rose-soft)] text-xs font-bold mb-1">
                <XCircle className="w-4 h-4" />
                <span>راسب</span>
              </div>
              <div className="text-2xl font-black text-[var(--color-rose-soft)]">{adminSummary.failCount}</div>
            </div>
            <div className="glass-soft rounded-2xl p-4">
              <div className="flex items-center gap-2 text-[var(--color-gold-soft)] text-xs font-bold mb-1">
                <Percent className="w-4 h-4" />
                <span>متوسط الدرجات</span>
              </div>
              <div className="text-2xl font-black text-gradient-gold">{adminSummary.avgScore}%</div>
            </div>
            <div className="glass-soft rounded-2xl p-4 col-span-2 md:col-span-1">
              <div className="flex items-center gap-2 text-[var(--color-purple-soft)] text-xs font-bold mb-1">
                <Crown className="w-4 h-4" />
                <span>الأعلى تقييماً</span>
              </div>
              <div className="text-sm font-black text-[var(--color-text)] truncate">
                {adminSummary.topScorer?.deaconName || '—'}
              </div>
              <div className="text-xs text-[var(--color-text-muted)]">
                {adminSummary.topScorer ? `${adminSummary.topScorer.percentage}%` : ''}
              </div>
            </div>
          </div>

          {/* Filters bar */}
          <div className="glass rounded-2xl p-4 flex flex-col md:flex-row items-stretch md:items-center gap-3 animate-fade-in">
            <div className="flex items-center gap-2 flex-1 min-w-[160px]">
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
            <div className="relative flex-1 min-w-[200px]">
              <Search className="w-4 h-4 text-[var(--color-text-muted)] absolute right-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                placeholder="بحث باسم الشماس..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="input-premium !py-2 !pr-10 text-sm"
              />
            </div>
          </div>

          {/* Submissions table */}
          <div className="glass rounded-3xl overflow-hidden animate-fade-in">
            <div className="overflow-x-auto">
              <table className="w-full text-right text-sm">
                <thead className="bg-white/5 text-[var(--color-text-muted)] font-bold border-b border-white/10">
                  <tr>
                    <th className="p-4">#</th>
                    <SortableTh label="اسم الشماس" k="deaconName" sortKey={sortKey} sortDir={sortDir} onClick={toggleSort} />
                    <SortableTh label="الخورس" k="groupId" sortKey={sortKey} sortDir={sortDir} onClick={toggleSort} />
                    <SortableTh label="الدرجة" k="score" sortKey={sortKey} sortDir={sortDir} onClick={toggleSort} />
                    <SortableTh label="النسبة" k="percentage" sortKey={sortKey} sortDir={sortDir} onClick={toggleSort} />
                    <th className="p-4">النقاط المضافة</th>
                    <th className="p-4">الحالة</th>
                    <SortableTh label="توقيت التسليم" k="submittedAt" sortKey={sortKey} sortDir={sortDir} onClick={toggleSort} />
                  </tr>
                </thead>
                <tbody className="divide-y divide-white/5 text-[var(--color-text)]">
                  {filteredSubmissions.length === 0 ? (
                    <tr>
                      <td colSpan={8} className="p-8 text-center text-[var(--color-text-muted)] font-bold">
                        لا توجد إجابات مسجلة بعد لهذا الاختبار
                      </td>
                    </tr>
                  ) : (
                    filteredSubmissions.map((sub, idx) => {
                      const isExpanded = expandedRow === sub.id;
                      return (
                        <React.Fragment key={sub.id}>
                          <tr
                            className={`cursor-pointer transition-colors ${isExpanded ? 'bg-white/5' : 'hover:bg-white/5'}`}
                            onClick={() => setExpandedRow(isExpanded ? null : sub.id)}
                          >
                            <td className="p-4 font-bold text-[var(--color-text-subtle)]">{idx + 1}</td>
                            <td className="p-4 font-bold">{sub.deaconName}</td>
                            <td className="p-4 text-xs text-[var(--color-text-muted)]">{chorusName(sub.groupId)}</td>
                            <td className="p-4 font-black text-[var(--color-purple-soft)]">{sub.score} / {sub.totalPoints}</td>
                            <td className="p-4 font-black text-gradient-gold">{sub.percentage}%</td>
                            <td className="p-4 font-bold text-[var(--color-emerald-soft)]">
                              {sub.pointsAwarded > 0 ? `+${sub.pointsAwarded}` : '0'}
                            </td>
                            <td className="p-4">
                              <span className={`badge-${sub.passed ? 'emerald' : 'rose'}`}>
                                {sub.passed
                                  ? <CheckCircle2 className="w-3 h-3" />
                                  : <XCircle className="w-3 h-3" />}
                                <span>{sub.passed ? 'ناجح' : 'راسب'}</span>
                              </span>
                            </td>
                            <td className="p-4 text-xs text-[var(--color-text-muted)]">
                              {sub.submittedAt
                                ? new Date(sub.submittedAt).toLocaleString('ar-EG', { dateStyle: 'short', timeStyle: 'short' })
                                : '—'}
                            </td>
                          </tr>
                          {isExpanded && quiz?.questions && (
                            <tr className="bg-white/5">
                              <td colSpan={8} className="p-4">
                                <div className="space-y-3">
                                  {quiz.questions.map((q, qi) => {
                                    const ans = sub.answers?.[q.id];
                                    const isCorrect = ans?.isCorrect === true;
                                    return (
                                      <div key={q.id} className="bg-white/5 rounded-xl p-3 border border-white/10">
                                        <div className="flex items-start justify-between gap-2 mb-2">
                                          <p className="text-xs font-bold text-[var(--color-text)]">
                                            <span className="text-[var(--color-text-muted)]">سؤال {qi + 1}:</span>{' '}
                                            {q.prompt}
                                          </p>
                                          <span className={`badge-${isCorrect ? 'emerald' : 'rose'}`}>
                                            {ans?.awardedPoints ?? 0} / {q.points}
                                          </span>
                                        </div>
                                        <p className={`text-xs ${isCorrect ? 'text-[var(--color-emerald-soft)]' : 'text-[var(--color-rose-soft)]'}`}>
                                          إجابة الشماس: {ans?.textAnswer ||
                                            (ans?.selectedOptionIds || [])
                                              .map((id) => q.options?.find((o) => o.id === id)?.text || '')
                                              .filter(Boolean)
                                              .join('، ') || '—'}
                                        </p>
                                      </div>
                                    );
                                  })}
                                </div>
                              </td>
                            </tr>
                          )}
                        </React.Fragment>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

// ---------------------------------------------------------------------------
// Sortable table header helper
// ---------------------------------------------------------------------------
const SortableTh: React.FC<{
  label: string;
  k: SortKey;
  sortKey: SortKey;
  sortDir: SortDir;
  onClick: (k: SortKey) => void;
}> = ({ label, k, sortKey, sortDir, onClick }) => {
  const isActive = sortKey === k;
  return (
    <th
      className="p-4 cursor-pointer select-none hover:text-[var(--color-text)] transition-colors"
      onClick={() => onClick(k)}
    >
      <span className="inline-flex items-center gap-1">
        {label}
        <span className={`text-[10px] ${isActive ? 'text-[var(--color-gold)]' : 'text-[var(--color-text-subtle)]'}`}>
          {isActive ? (sortDir === 'asc' ? '▲' : '▼') : '↕'}
        </span>
      </span>
    </th>
  );
};
