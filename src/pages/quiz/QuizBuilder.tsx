// ============================================================================
// QuizBuilder — Google-Forms-grade quiz authoring for admins / chorus_admins /
// assistants. Premium dark cosmic UI built on top of the project design system
// (`.glass`, `.card-premium`, `.btn-glow`, `.input-premium`, `.badge-*`, …).
//
// Output: writes to `quizzes` collection with `addDoc`, sets `totalPoints`,
// `createdAt`, `createdBy`, `createdByName`, `active: true`.
// On success: shows a success toast, fires `fireConfetti(30)`, then navigates
// to `/quizzes`.
// ============================================================================

import { useEffect, useMemo, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import type { LucideIcon } from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { addDoc, collection, onSnapshot } from 'firebase/firestore';
import {
  AlertTriangle, ArrowRight, Award, Calendar, Check, CheckCircle2, ChevronDown,
  ChevronUp, Clock, FileQuestion, HelpCircle, Image as ImageIcon, Loader2, Music,
  Plus, Sparkles, Trash2, Type, X,
} from 'lucide-react';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { fireConfetti } from '../../lib/gamification';
import { initDefaultChoruses } from '../../lib/chorusHelper';
import type {
  ChorusGroup, QuestionType, Quiz, QuizQuestion, QuizQuestionOption, StudySubject,
} from '../../types';

// ---------------------------------------------------------------------------
// Subjects (7) — Arabic label + emoji icon
// ---------------------------------------------------------------------------
const SUBJECTS: Array<{ value: StudySubject; label: string; icon: string }> = [
  { value: 'hymns',     label: 'الألحان والمردات', icon: '🎵' },
  { value: 'rituals',   label: 'الطقس الكنسي',      icon: '⛪' },
  { value: 'coptic',    label: 'اللغة القبطية',      icon: '📜' },
  { value: 'bible',     label: 'الكتاب المقدس',      icon: '📖' },
  { value: 'creed',     label: 'العقيدة',             icon: '✝️' },
  { value: 'patrology', label: 'سير الآباء',          icon: '🕊️' },
  { value: 'spiritual', label: 'روحيات',              icon: '💫' },
];

// ---------------------------------------------------------------------------
// Question types metadata
// ---------------------------------------------------------------------------
const QUESTION_TYPE_META: Record<
  QuestionType,
  { label: string; short: string; icon: LucideIcon; hint: string }
> = {
  single_choice:   { label: 'اختيار من متعدد',  short: 'اختيار واحد', icon: HelpCircle,   hint: 'إجابة واحدة صحيحة' },
  multiple_choice: { label: 'اختيارات متعددة',  short: 'متعدد',        icon: CheckCircle2, hint: 'أكثر من إجابة صحيحة' },
  true_false:      { label: 'صح أو خطأ',        short: 'صح/خطأ',        icon: Check,         hint: 'سؤال ثنائي الإجابة' },
  audio_identify:  { label: 'استماع لحن',        short: 'استماع',        icon: Music,         hint: 'مقطع صوتي ثم اختيار' },
  text_short:      { label: 'إجابة نصية قصيرة',  short: 'نصي',           icon: Type,          hint: 'كتابة إجابة قصيرة' },
};

const ALL_QUESTION_TYPES = Object.keys(QUESTION_TYPE_META) as QuestionType[];

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
const newId = (prefix: string): string =>
  `${prefix}_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;

const makeQuestion = (type: QuestionType): QuizQuestion => {
  const q: QuizQuestion = {
    id: newId('q'),
    type,
    prompt: '',
    points: 5,
    timerSeconds: 0,
    explanation: '',
  };
  if (type === 'true_false') {
    q.options = [
      { id: 'opt_true',  text: 'صح'  },
      { id: 'opt_false', text: 'خطأ' },
    ];
    q.correctOptionIds = ['opt_true'];
  } else if (type === 'text_short') {
    q.correctTextAnswer = '';
  } else {
    q.options = [
      { id: newId('opt'), text: 'الخيار الأول' },
      { id: newId('opt'), text: 'الخيار الثاني' },
      { id: newId('opt'), text: 'الخيار الثالث' },
    ];
    q.correctOptionIds = [];
  }
  return q;
};

// ---------------------------------------------------------------------------
// Toggle — pill switch used for boolean settings
// ---------------------------------------------------------------------------
interface ToggleProps {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  hint?: string;
  icon: LucideIcon;
}
const Toggle = ({ checked, onChange, label, hint, icon: Icon }: ToggleProps) => (
  <button
    type="button"
    onClick={() => onChange(!checked)}
    className={`flex items-center justify-between gap-3 px-4 py-3 rounded-xl border transition-all text-right ${
      checked
        ? 'bg-emerald-500/10 border-emerald-400/40 shadow-[0_0_18px_-4px_rgba(16,185,129,0.35)]'
        : 'bg-white/5 border-white/10 hover:border-white/20'
    }`}
  >
    <span className="flex items-center gap-2">
      <span
        className={`flex items-center justify-center w-8 h-8 rounded-lg ${
          checked
            ? 'bg-emerald-500/20 text-emerald-300'
            : 'bg-white/5 text-slate-300'
        }`}
      >
        <Icon className="w-4 h-4" />
      </span>
      <span className="flex flex-col text-right">
        <span className="text-sm font-bold text-slate-100">{label}</span>
        {hint && <span className="text-[11px] text-slate-400">{hint}</span>}
      </span>
    </span>
    <span
      dir="ltr"
      className={`relative w-11 h-6 rounded-full transition-colors ${
        checked ? 'bg-emerald-500' : 'bg-slate-600'
      }`}
    >
      <span
        className={`absolute top-0.5 left-0.5 w-5 h-5 rounded-full bg-white shadow transition-transform ${
          checked ? 'translate-x-5' : 'translate-x-0'
        }`}
      />
    </span>
  </button>
);

// ===========================================================================
// QuizBuilder
// ===========================================================================
export const QuizBuilder = () => {
  const { userData } = useAuth();
  const navigate = useNavigate();

  const [choruses, setChoruses] = useState<ChorusGroup[]>([]);
  const [saving, setSaving] = useState(false);
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');
  const [showAddMenu, setShowAddMenu] = useState(false);

  // ---- Form state ----
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [instructions, setInstructions] = useState('');
  const [groupId, setGroupId] = useState('all');
  const [subject, setSubject] = useState<StudySubject>('hymns');
  const [startDate, setStartDate] = useState('');
  const [endDate, setEndDate] = useState('');
  const [timeLimitMinutes, setTimeLimitMinutes] = useState(15);
  const [passingPercentage, setPassingPercentage] = useState(60);
  const [pointsReward, setPointsReward] = useState(50);
  const [shuffleQuestions, setShuffleQuestions] = useState(true);
  const [showResultsImmediately, setShowResultsImmediately] = useState(true);
  const [showCorrectAnswers, setShowCorrectAnswers] = useState(true);
  const [allowRetake, setAllowRetake] = useState(false);

  const [questions, setQuestions] = useState<QuizQuestion[]>([makeQuestion('single_choice')]);

  const addMenuRef = useRef<HTMLDivElement>(null);

  // ---- Subscribe to chorus_groups; bootstrap defaults if empty ----
  useEffect(() => {
    const unsub = onSnapshot(collection(db, 'chorus_groups'), (snap) => {
      if (!snap.empty) {
        const list = snap.docs
          .map((d) => ({ id: d.id, ...(d.data() as Omit<ChorusGroup, 'id'>) }))
          .filter((c) => c.active !== false)
          .sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
        setChoruses(list);
      } else {
        initDefaultChoruses()
          .then((list) => setChoruses(list.filter((c) => c.active !== false)))
          .catch(() => { /* ignore — admin may lack write perms */ });
      }
    });
    return () => unsub();
  }, []);

  // ---- Close "add question" dropdown on outside click ----
  useEffect(() => {
    if (!showAddMenu) return;
    const onClick = (e: MouseEvent) => {
      if (addMenuRef.current && !addMenuRef.current.contains(e.target as Node)) {
        setShowAddMenu(false);
      }
    };
    document.addEventListener('mousedown', onClick);
    return () => document.removeEventListener('mousedown', onClick);
  }, [showAddMenu]);

  // ---- Toast helper ----
  const showToast = (msg: string, type: 'success' | 'error') => {
    if (type === 'success') {
      setSuccessMsg(msg);
      setErrorMsg('');
      setTimeout(() => setSuccessMsg(''), 4000);
    } else {
      setErrorMsg(msg);
      setSuccessMsg('');
      setTimeout(() => setErrorMsg(''), 6000);
    }
  };

  // ---- Live preview ----
  const totalQuizPoints = useMemo(
    () => questions.reduce((sum, q) => sum + (q.points || 0), 0),
    [questions],
  );

  // ---- Question mutations ----
  const handleAddQuestion = (type: QuestionType) => {
    setQuestions((prev) => [...prev, makeQuestion(type)]);
    setShowAddMenu(false);
  };

  const handleRemoveQuestion = (idx: number) => {
    if (questions.length === 1) {
      showToast('يجب أن يحتوي الاختبار على سؤال واحد على الأقل', 'error');
      return;
    }
    setQuestions((prev) => prev.filter((_, i) => i !== idx));
  };

  const handleMoveQuestion = (idx: number, dir: -1 | 1) => {
    const target = idx + dir;
    if (target < 0 || target >= questions.length) return;
    setQuestions((prev) => {
      const next = [...prev];
      [next[idx], next[target]] = [next[target], next[idx]];
      return next;
    });
  };

  const handleUpdateQuestion = (idx: number, updates: Partial<QuizQuestion>) => {
    setQuestions((prev) => {
      const next = [...prev];
      next[idx] = { ...next[idx], ...updates };
      return next;
    });
  };

  const handleChangeType = (idx: number, type: QuestionType) => {
    setQuestions((prev) => {
      const next = [...prev];
      const old = next[idx];
      const blank = makeQuestion(type);
      // Preserve common fields, reset type-specific ones.
      next[idx] = {
        ...blank,
        id: old.id,
        prompt: old.prompt,
        points: old.points,
        timerSeconds: old.timerSeconds ?? 0,
        explanation: old.explanation ?? '',
        imageUrl: old.imageUrl,
      };
      return next;
    });
  };

  const handleAddOption = (qIdx: number) => {
    setQuestions((prev) => {
      const next = [...prev];
      const q = next[qIdx];
      if (!q.options) return prev;
      const newOpt: QuizQuestionOption = {
        id: newId('opt'),
        text: `خيار ${q.options.length + 1}`,
      };
      next[qIdx] = { ...q, options: [...q.options, newOpt] };
      return next;
    });
  };

  const handleRemoveOption = (qIdx: number, optId: string) => {
    setQuestions((prev) => {
      const next = [...prev];
      const q = next[qIdx];
      if (!q.options) return prev;
      if (q.options.length <= 2) {
        showToast('يجب أن يتوفر خياران على الأقل', 'error');
        return prev;
      }
      const options = q.options.filter((o) => o.id !== optId);
      const correctOptionIds = (q.correctOptionIds || []).filter((id) => id !== optId);
      next[qIdx] = {
        ...q,
        options,
        correctOptionIds:
          correctOptionIds.length > 0 ? correctOptionIds : [options[0].id],
      };
      return next;
    });
  };

  const handleToggleCorrect = (qIdx: number, optId: string) => {
    setQuestions((prev) => {
      const next = [...prev];
      const q = next[qIdx];
      if (!q.options) return prev;
      if (
        q.type === 'single_choice' ||
        q.type === 'true_false' ||
        q.type === 'audio_identify'
      ) {
        next[qIdx] = { ...q, correctOptionIds: [optId] };
      } else {
        const current = q.correctOptionIds || [];
        const exists = current.includes(optId);
        const updated = exists
          ? current.filter((id) => id !== optId)
          : [...current, optId];
        next[qIdx] = { ...q, correctOptionIds: updated };
      }
      return next;
    });
  };

  const handleUpdateOption = (qIdx: number, optIdx: number, text: string) => {
    setQuestions((prev) => {
      const next = [...prev];
      const q = next[qIdx];
      if (!q.options) return prev;
      const opts = [...q.options];
      opts[optIdx] = { ...opts[optIdx], text };
      next[qIdx] = { ...q, options: opts };
      return next;
    });
  };

  // ---- Validation ----
  const validate = (): string | null => {
    if (!title.trim()) return 'يرجى كتابة عنوان الاختبار';
    if (questions.length === 0) return 'يجب إضافة سؤال واحد على الأقل';
    for (let i = 0; i < questions.length; i++) {
      const q = questions[i];
      if (!q.prompt.trim()) return `السؤال رقم ${i + 1} لا يحتوي على نص`;
      if (q.type === 'text_short') {
        if (!q.correctTextAnswer || !q.correctTextAnswer.trim()) {
          return `السؤال رقم ${i + 1} يتطلب إجابة نصية صحيحة`;
        }
      } else {
        if (!q.options || q.options.length < 2) {
          return `السؤال رقم ${i + 1} يجب أن يحتوي على خيارين على الأقل`;
        }
        if (!q.correctOptionIds || q.correctOptionIds.length === 0) {
          return `السؤال رقم ${i + 1} لم يتم تحديد إجابة صحيحة له`;
        }
      }
    }
    return null;
  };

  // ---- Submit ----
  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const err = validate();
    if (err) {
      showToast(err, 'error');
      return;
    }
    setSaving(true);
    try {
      const newQuiz: Omit<Quiz, 'id'> = {
        title: title.trim(),
        description: description.trim(),
        instructions: instructions.trim(),
        groupId,
        subject,
        startDate: startDate || undefined,
        endDate: endDate || undefined,
        timeLimitMinutes: Number(timeLimitMinutes) || 0,
        passingPercentage: Number(passingPercentage) || 60,
        pointsReward: Number(pointsReward) || 0,
        shuffleQuestions,
        showResultsImmediately,
        showCorrectAnswers,
        allowRetake,
        questions,
        totalPoints: totalQuizPoints,
        active: true,
        createdBy: userData?.id || 'unknown',
        createdByName: userData?.fullName || userData?.username || 'الخادم المسؤول',
        createdAt: new Date().toISOString(),
      };

      await addDoc(collection(db, 'quizzes'), newQuiz);
      fireConfetti(30);
      showToast('تم إنشاء الاختبار ونشره للشمامسة بنجاح ✨', 'success');
      // Give the toast + confetti a moment to land before navigating.
      setTimeout(() => navigate('/quizzes'), 1300);
    } catch (err: any) {
      console.error(err);
      showToast(
        'حدث خطأ أثناء حفظ الاختبار: ' + (err?.message || 'خطأ غير معروف'),
        'error',
      );
    } finally {
      setSaving(false);
    }
  };

  // =========================================================================
  // Render
  // =========================================================================
  return (
    <form
      onSubmit={handleSubmit}
      className="max-w-5xl mx-auto px-4 sm:px-6 pb-24 pt-6 space-y-6"
    >
      {/* ---------- Top action bar ---------- */}
      <div className="flex items-center justify-between gap-3 animate-fade-in">
        <button
          type="button"
          onClick={() => navigate('/quizzes')}
          className="inline-flex items-center gap-2 text-slate-300 hover:text-white font-bold text-sm transition-colors"
        >
          <ArrowRight className="w-4 h-4" />
          <span>العودة للاختبارات</span>
        </button>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => navigate('/quizzes')}
            className="px-4 py-2 rounded-xl border border-white/10 text-slate-300 hover:bg-white/5 text-sm font-bold transition-all"
          >
            إلغاء
          </button>
          <button
            type="submit"
            disabled={saving}
            className="btn-glow btn-gold px-6 py-2.5 flex items-center gap-2 text-sm"
          >
            {saving ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <Sparkles className="w-4 h-4" />
            )}
            <span>نشر وتفعيل الاختبار</span>
          </button>
        </div>
      </div>

      {/* ---------- Toasts ---------- */}
      {successMsg && (
        <div className="glass-soft px-4 py-3 rounded-xl border border-emerald-400/30 bg-emerald-500/10 text-emerald-200 text-sm font-bold flex items-center gap-2 animate-slide-in-right">
          <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
          <span>{successMsg}</span>
        </div>
      )}
      {errorMsg && (
        <div className="glass-soft px-4 py-3 rounded-xl border border-rose-400/30 bg-rose-500/10 text-rose-200 text-sm font-bold flex items-center gap-2 animate-slide-in-right">
          <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0" />
          <span>{errorMsg}</span>
        </div>
      )}

      {/* ---------- Main info card ---------- */}
      <div className="card-premium p-6 md:p-8 space-y-5 animate-fade-in-up stagger-1">
        <div className="flex items-center gap-3">
          <span className="w-10 h-10 rounded-xl bg-purple-500/15 border border-purple-400/30 flex items-center justify-center text-purple-300">
            <FileQuestion className="w-5 h-5" />
          </span>
          <h1 className="text-lg font-black text-gradient-purple">معلومات الاختبار</h1>
        </div>

        <input
          type="text"
          required
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          placeholder="عنوان الاختبار (مثال: اختبار لحن القيامة وطقس القداس)"
          className="w-full bg-transparent border-b border-purple-400/20 pb-2 text-2xl md:text-3xl font-black text-white placeholder:text-slate-500 focus:outline-none focus:border-purple-400 transition-colors"
        />

        <textarea
          rows={2}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          placeholder="وصف مختصر للاختبار..."
          className="input-premium resize-none"
        />

        <textarea
          rows={2}
          value={instructions}
          onChange={(e) => setInstructions(e.target.value)}
          placeholder="تعليمات وتوجيهات للشمامسة قبل البدء (اختياري)..."
          className="input-premium resize-none text-sm"
        />

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-bold text-slate-300 mb-2">
              الخورس المستهدف
            </label>
            <select
              value={groupId}
              onChange={(e) => setGroupId(e.target.value)}
              className="input-premium"
            >
              <option value="all">متاح لجميع الخوارس</option>
              {choruses.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.icon ? `${c.icon} ` : ''}{c.name}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="block text-xs font-bold text-slate-300 mb-2">
              المادة
            </label>
            <select
              value={subject}
              onChange={(e) => setSubject(e.target.value as StudySubject)}
              className="input-premium"
            >
              {SUBJECTS.map((s) => (
                <option key={s.value} value={s.value}>
                  {s.icon} {s.label}
                </option>
              ))}
            </select>
          </div>
        </div>
      </div>

      {/* ---------- Schedule + timer ---------- */}
      <div className="card-premium p-6 space-y-4 animate-fade-in-up stagger-2">
        <div className="flex items-center gap-2 text-slate-100 font-bold">
          <Calendar className="w-4 h-4 text-purple-300" />
          <span>المواعيد والمؤقت</span>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <div>
            <label className="block text-xs text-slate-400 mb-1">
              بداية الاختبار (اختياري)
            </label>
            <input
              type="datetime-local"
              value={startDate}
              onChange={(e) => setStartDate(e.target.value)}
              className="input-premium font-mono text-sm"
              dir="ltr"
            />
          </div>
          <div>
            <label className="block text-xs text-slate-400 mb-1">
              نهاية الاختبار (اختياري)
            </label>
            <input
              type="datetime-local"
              value={endDate}
              onChange={(e) => setEndDate(e.target.value)}
              className="input-premium font-mono text-sm"
              dir="ltr"
            />
          </div>
          <div>
            <label className="block text-xs text-slate-400 mb-1 flex items-center gap-1">
              <Clock className="w-3.5 h-3.5 text-amber-400" />
              <span>المدة الكلية (دقيقة)</span>
            </label>
            <input
              type="number"
              min={0}
              value={timeLimitMinutes}
              onChange={(e) => setTimeLimitMinutes(parseInt(e.target.value, 10) || 0)}
              className="input-premium text-sm"
              placeholder="0 = بدون مؤقت"
            />
          </div>
        </div>
      </div>

      {/* ---------- Settings grid ---------- */}
      <div className="card-premium p-6 space-y-4 animate-fade-in-up stagger-3">
        <div className="flex items-center gap-2 text-slate-100 font-bold">
          <Award className="w-4 h-4 text-amber-300" />
          <span>الإعدادات والنجاح والمكافآت</span>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div className="glass-soft p-4 rounded-xl">
            <label className="block text-xs text-slate-400 mb-1">نسبة النجاح %</label>
            <input
              type="number"
              min={10}
              max={100}
              value={passingPercentage}
              onChange={(e) => setPassingPercentage(parseInt(e.target.value, 10) || 60)}
              className="input-premium text-sm font-bold"
            />
          </div>
          <div className="glass-soft p-4 rounded-xl">
            <label className="block text-xs text-slate-400 mb-1 flex items-center gap-1">
              <Sparkles className="w-3.5 h-3.5 text-amber-300" />
              <span>مكافأة النقاط للشماس</span>
            </label>
            <input
              type="number"
              min={0}
              value={pointsReward}
              onChange={(e) => setPointsReward(parseInt(e.target.value, 10) || 0)}
              className="input-premium text-sm font-bold"
            />
          </div>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <Toggle
            checked={shuffleQuestions}
            onChange={setShuffleQuestions}
            label="ترتيب الأسئلة عشوائياً"
            icon={Sparkles}
          />
          <Toggle
            checked={showResultsImmediately}
            onChange={setShowResultsImmediately}
            label="إظهار النتيجة فور التسليم"
            icon={CheckCircle2}
          />
          <Toggle
            checked={showCorrectAnswers}
            onChange={setShowCorrectAnswers}
            label="إظهار الإجابات الصحيحة"
            icon={Check}
          />
          <Toggle
            checked={allowRetake}
            onChange={setAllowRetake}
            label="السماح بإعادة المحاولة"
            icon={HelpCircle}
          />
        </div>
      </div>

      {/* ---------- Live preview + questions header ---------- */}
      <div className="flex flex-wrap items-center justify-between gap-3 animate-fade-in-up stagger-3">
        <div className="flex items-center gap-3 flex-wrap">
          <h2 className="text-lg font-black text-white flex items-center gap-2">
            <span>الأسئلة</span>
            <span className="badge-glow">{questions.length} سؤال</span>
          </h2>
          <span className="badge-gold">إجمالي {totalQuizPoints} درجة</span>
        </div>

        <div className="relative" ref={addMenuRef}>
          <button
            type="button"
            onClick={() => setShowAddMenu((v) => !v)}
            className="btn-glow px-4 py-2 flex items-center gap-2 text-sm"
          >
            <Plus className="w-4 h-4" />
            <span>إضافة سؤال</span>
            <ChevronDown
              className={`w-3.5 h-3.5 transition-transform ${showAddMenu ? 'rotate-180' : ''}`}
            />
          </button>
          {showAddMenu && (
            <div className="absolute z-30 mt-2 left-0 w-60 glass rounded-2xl border border-white/10 p-2 shadow-2xl animate-scale-in origin-top">
              {ALL_QUESTION_TYPES.map((t) => {
                const meta = QUESTION_TYPE_META[t];
                const Icon = meta.icon;
                return (
                  <button
                    key={t}
                    type="button"
                    onClick={() => handleAddQuestion(t)}
                    className="w-full flex items-center gap-3 p-2.5 rounded-xl hover:bg-white/10 transition-colors text-right"
                  >
                    <span className="w-8 h-8 rounded-lg bg-purple-500/15 border border-purple-400/30 flex items-center justify-center text-purple-300 shrink-0">
                      <Icon className="w-4 h-4" />
                    </span>
                    <span className="flex flex-col text-right">
                      <span className="text-sm font-bold text-slate-100">{meta.label}</span>
                      <span className="text-[11px] text-slate-400">{meta.hint}</span>
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* ---------- Questions list ---------- */}
      <div className="space-y-4">
        {questions.map((q, qIdx) => {
          const meta = QUESTION_TYPE_META[q.type];
          return (
            <div
              key={q.id}
              className="card-premium p-5 md:p-6 space-y-4 animate-fade-in-up"
            >
              {/* Header: number, type, controls */}
              <div className="flex items-center justify-between gap-3 flex-wrap">
                <div className="flex items-center gap-2">
                  <span className="w-8 h-8 rounded-lg bg-gradient-to-br from-purple-500 to-purple-700 text-white font-black text-xs flex items-center justify-center shadow-lg">
                    {qIdx + 1}
                  </span>
                  <select
                    value={q.type}
                    onChange={(e) => handleChangeType(qIdx, e.target.value as QuestionType)}
                    className="input-premium text-xs font-bold py-1.5 w-auto"
                  >
                    {ALL_QUESTION_TYPES.map((t) => (
                      <option key={t} value={t}>
                        {QUESTION_TYPE_META[t].label}
                      </option>
                    ))}
                  </select>
                </div>

                <div className="flex items-center gap-2 flex-wrap">
                  <div className="flex items-center gap-1 glass-soft rounded-lg px-2 py-1">
                    <Clock className="w-3.5 h-3.5 text-amber-400" />
                    <input
                      type="number"
                      min={0}
                      value={q.timerSeconds ?? 0}
                      onChange={(e) =>
                        handleUpdateQuestion(qIdx, {
                          timerSeconds: parseInt(e.target.value, 10) || 0,
                        })
                      }
                      className="w-14 bg-transparent text-xs font-mono text-center focus:outline-none text-slate-200"
                      title="مؤقت السؤال بالثواني (0 = بدون)"
                    />
                    <span className="text-[10px] text-slate-400">ث</span>
                  </div>
                  <div className="flex items-center gap-1 glass-soft rounded-lg px-2 py-1">
                    <input
                      type="number"
                      min={1}
                      value={q.points}
                      onChange={(e) =>
                        handleUpdateQuestion(qIdx, {
                          points: parseInt(e.target.value, 10) || 1,
                        })
                      }
                      className="w-12 bg-transparent text-xs font-bold text-center focus:outline-none text-amber-300"
                    />
                    <span className="text-[10px] text-slate-400">درجة</span>
                  </div>
                  <div className="flex items-center gap-0.5">
                    <button
                      type="button"
                      onClick={() => handleMoveQuestion(qIdx, -1)}
                      disabled={qIdx === 0}
                      className="p-1.5 rounded-lg text-slate-400 hover:text-purple-300 hover:bg-white/5 disabled:opacity-30 disabled:pointer-events-none transition-colors"
                      title="تحريك لأعلى"
                    >
                      <ChevronUp className="w-4 h-4" />
                    </button>
                    <button
                      type="button"
                      onClick={() => handleMoveQuestion(qIdx, 1)}
                      disabled={qIdx === questions.length - 1}
                      className="p-1.5 rounded-lg text-slate-400 hover:text-purple-300 hover:bg-white/5 disabled:opacity-30 disabled:pointer-events-none transition-colors"
                      title="تحريك لأسفل"
                    >
                      <ChevronDown className="w-4 h-4" />
                    </button>
                    <button
                      type="button"
                      onClick={() => handleRemoveQuestion(qIdx)}
                      className="p-1.5 rounded-lg text-rose-400 hover:bg-rose-500/10 transition-colors"
                      title="حذف السؤال"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>
              </div>

              {/* Prompt */}
              <textarea
                rows={2}
                value={q.prompt}
                onChange={(e) => handleUpdateQuestion(qIdx, { prompt: e.target.value })}
                placeholder="نص السؤال..."
                className="input-premium resize-none text-base font-bold"
              />

              {/* Audio URL */}
              {q.type === 'audio_identify' && (
                <div className="glass-soft p-3 rounded-xl border border-emerald-400/20 flex items-center gap-3">
                  <Music className="w-5 h-5 text-emerald-300 shrink-0" />
                  <input
                    type="url"
                    value={q.audioUrl || ''}
                    onChange={(e) =>
                      handleUpdateQuestion(qIdx, { audioUrl: e.target.value })
                    }
                    placeholder="رابط المقطع الصوتي (MP3 URL)"
                    className="flex-1 bg-transparent text-xs font-mono focus:outline-none text-emerald-100 placeholder:text-emerald-700/70"
                    dir="ltr"
                  />
                </div>
              )}

              {/* Image URL */}
              <div className="flex items-center gap-2">
                <ImageIcon className="w-4 h-4 text-slate-500 shrink-0" />
                <input
                  type="url"
                  value={q.imageUrl || ''}
                  onChange={(e) =>
                    handleUpdateQuestion(qIdx, { imageUrl: e.target.value })
                  }
                  placeholder="رابط صورة للسؤال (اختياري)"
                  className="flex-1 bg-white/5 border border-white/10 rounded-lg px-3 py-1.5 text-xs font-mono text-slate-200 focus:outline-none focus:border-purple-400/40"
                  dir="ltr"
                />
              </div>

              {/* Options list (single / multiple / true_false / audio_identify) */}
              {q.type !== 'text_short' && q.options && (
                <div className="space-y-2 pt-1">
                  <p className="text-[11px] text-slate-400">
                    اضغط على الدائرة/المربع لتحديد الإجابة الصحيحة:
                  </p>
                  {q.options.map((opt, oIdx) => {
                    const isCorrect = (q.correctOptionIds || []).includes(opt.id);
                    const isMulti = q.type === 'multiple_choice';
                    return (
                      <div key={opt.id} className="flex items-center gap-3 group">
                        <button
                          type="button"
                          onClick={() => handleToggleCorrect(qIdx, opt.id)}
                          className={`shrink-0 w-6 h-6 flex items-center justify-center border transition-all ${
                            isCorrect
                              ? 'bg-emerald-500 border-emerald-500 text-white shadow-[0_0_12px_-2px_rgba(16,185,129,0.6)]'
                              : 'border-slate-500 hover:border-emerald-400 text-transparent'
                          } ${isMulti ? 'rounded-md' : 'rounded-full'}`}
                          title={isCorrect ? 'إجابة صحيحة' : 'تعيين كإجابة صحيحة'}
                        >
                          {isCorrect && <Check className="w-3.5 h-3.5 stroke-[3]" />}
                        </button>
                        <input
                          type="text"
                          value={opt.text}
                          onChange={(e) => handleUpdateOption(qIdx, oIdx, e.target.value)}
                          className={`flex-1 input-premium text-sm ${
                            isCorrect
                              ? 'border-emerald-400/40 bg-emerald-500/5 font-bold'
                              : ''
                          }`}
                        />
                        {q.type !== 'true_false' && (
                          <button
                            type="button"
                            onClick={() => handleRemoveOption(qIdx, opt.id)}
                            className="p-1.5 text-slate-500 hover:text-rose-400 transition-colors"
                            title="حذف الخيار"
                          >
                            <X className="w-4 h-4" />
                          </button>
                        )}
                      </div>
                    );
                  })}
                  {q.type !== 'true_false' && (
                    <button
                      type="button"
                      onClick={() => handleAddOption(qIdx)}
                      className="text-xs font-bold text-purple-300 hover:text-purple-200 flex items-center gap-1 mt-1"
                    >
                      <Plus className="w-3.5 h-3.5" />
                      <span>إضافة خيار</span>
                    </button>
                  )}
                </div>
              )}

              {/* Text-short correct answer */}
              {q.type === 'text_short' && (
                <div className="glass-soft p-3 rounded-xl border border-purple-400/20">
                  <label className="block text-xs text-slate-300 mb-1 flex items-center gap-1">
                    <Type className="w-3.5 h-3.5 text-purple-300" />
                    <span>الإجابة النصية الصحيحة (مطابقة تامة)</span>
                  </label>
                  <input
                    type="text"
                    value={q.correctTextAnswer || ''}
                    onChange={(e) =>
                      handleUpdateQuestion(qIdx, { correctTextAnswer: e.target.value })
                    }
                    placeholder="اكتب الإجابة الصحيحة..."
                    className="input-premium text-sm"
                  />
                </div>
              )}

              {/* Explanation */}
              <div>
                <label className="block text-[11px] text-slate-400 mb-1">
                  شرح الإجابة (يظهر بعد التسليم - اختياري)
                </label>
                <input
                  type="text"
                  value={q.explanation || ''}
                  onChange={(e) =>
                    handleUpdateQuestion(qIdx, { explanation: e.target.value })
                  }
                  placeholder="تفسير أو شرح مختصر للإجابة الصحيحة..."
                  className="input-premium text-xs"
                />
              </div>

              {/* small visual hint about meta */}
              <div className="text-[11px] text-slate-500 flex items-center gap-1">
                {(() => {
                  const Icon = meta.icon;
                  return <Icon className="w-3.5 h-3.5" />;
                })()}
                <span>{meta.hint}</span>
              </div>
            </div>
          );
        })}
      </div>

      {/* ---------- Floating add bar ---------- */}
      <div className="flex items-center justify-center pt-2">
        <button
          type="button"
          onClick={() => handleAddQuestion('single_choice')}
          className="btn-glow px-5 py-3 flex items-center gap-2 text-sm"
        >
          <Plus className="w-4 h-4" />
          <span>إضافة سؤال جديد</span>
        </button>
      </div>
    </form>
  );
};
