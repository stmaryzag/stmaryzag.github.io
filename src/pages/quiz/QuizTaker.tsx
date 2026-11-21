// ============================================================================
// QuizTaker — Deacon-facing quiz taking experience.
// Premium dark cosmic UI on top of the project design system.
//
// Phases: 'start' | 'taking' | 'results'
// On mount: fetches the quiz by `quizId` and any existing submission by id
// `${quizId}_${userData.id}`. If already submitted and !allowRetake, the
// results screen is shown directly. Otherwise the start screen is shown.
// On submit: writes setDoc to `quiz_submissions` and, if passed, a `point_logs`
// entry with `pointsReward`. Fires fireConfetti(80) on pass.
// ============================================================================

import { useCallback, useEffect, useRef, useState } from 'react';
import type { ComponentType } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { addDoc, collection, doc, getDoc, setDoc } from 'firebase/firestore';
import {
  AlertTriangle, ArrowRight, Award, Check, CheckCircle2, Clock, HelpCircle,
  Loader2, Pause, Play, Sparkles, Trophy, Volume2, X,
} from 'lucide-react';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { animateNumber, fireConfetti } from '../../lib/gamification';
import type {
  Quiz, QuizQuestion, QuizSubmission, QuizSubmissionAnswer,
} from '../../types';

type Phase = 'start' | 'taking' | 'results';

const formatTime = (seconds: number): string => {
  const safe = Math.max(0, Math.floor(seconds));
  const m = Math.floor(safe / 60);
  const s = safe % 60;
  return `${m}:${s < 10 ? '0' : ''}${s}`;
};

const getQuizAvailability = (
  quiz: Quiz,
): { available: boolean; reason?: string } => {
  if (!quiz.active) return { available: false, reason: 'هذا الاختبار مغلق مؤقتاً من قبل الخادم.' };
  const now = new Date();
  if (quiz.startDate && new Date(quiz.startDate) > now) {
    return {
      available: false,
      reason: `يبدأ هذا الاختبار في ${new Date(quiz.startDate).toLocaleString('ar-EG')}.`,
    };
  }
  if (quiz.endDate && new Date(quiz.endDate) < now) {
    return {
      available: false,
      reason: `انتهى موعد تقديم هذا الاختبار في ${new Date(quiz.endDate).toLocaleString('ar-EG')}.`,
    };
  }
  return { available: true };
};

// ===========================================================================
// QuizTaker
// ===========================================================================
export const QuizTaker = () => {
  const { quizId } = useParams<{ quizId: string }>();
  const { userData } = useAuth();
  const navigate = useNavigate();

  const [quiz, setQuiz] = useState<Quiz | null>(null);
  const [existingSubmission, setExistingSubmission] = useState<QuizSubmission | null>(null);
  const [resultSubmission, setResultSubmission] = useState<QuizSubmission | null>(null);
  const [loading, setLoading] = useState(true);
  const [errorMsg, setErrorMsg] = useState('');

  const [phase, setPhase] = useState<Phase>('start');
  const [currentIdx, setCurrentIdx] = useState(0);
  const [answers, setAnswers] = useState<Record<string, QuizSubmissionAnswer>>({});
  const [submitting, setSubmitting] = useState(false);
  const [secondsLeft, setSecondsLeft] = useState<number | null>(null);
  const [timerLabel, setTimerLabel] = useState('');
  const [animatedPct, setAnimatedPct] = useState(0);

  const autoFiredRef = useRef(false);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [audioPlaying, setAudioPlaying] = useState(false);

  // ---- Load quiz + existing submission ----
  useEffect(() => {
    if (!quizId) return;
    let cancelled = false;
    const run = async () => {
      try {
        const qSnap = await getDoc(doc(db, 'quizzes', quizId));
        if (cancelled) return;
        if (!qSnap.exists()) {
          setErrorMsg('هذا الاختبار غير موجود أو تم حذفه.');
          setLoading(false);
          return;
        }
        const data = { id: qSnap.id, ...qSnap.data() } as Quiz;
        setQuiz(data);

        if (userData?.id) {
          const subSnap = await getDoc(
            doc(db, 'quiz_submissions', `${quizId}_${userData.id}`),
          );
          if (cancelled) return;
          if (subSnap.exists()) {
            setExistingSubmission(subSnap.data() as QuizSubmission);
          }
        }
      } catch (err: any) {
        console.error(err);
        if (!cancelled) {
          setErrorMsg(
            'تعذر تحميل الاختبار: ' + (err?.message || 'خطأ غير معروف'),
          );
        }
      } finally {
        if (!cancelled) setLoading(false);
      }
    };
    run();
    return () => {
      cancelled = true;
    };
  }, [quizId, userData]);

  // ---- If quiz loaded and already submitted and !allowRetake → jump to results ----
  useEffect(() => {
    if (!quiz || !existingSubmission) return;
    if (quiz.allowRetake) return; // let user re-take from start screen
    setPhase('results');
  }, [quiz, existingSubmission]);

  // ---- Timer setup for current phase/question ----
  useEffect(() => {
    if (phase !== 'taking' || !quiz) {
      setSecondsLeft(null);
      setTimerLabel('');
      return;
    }
    autoFiredRef.current = false;
    // Total quiz timer takes precedence; otherwise per-question timer.
    if (quiz.timeLimitMinutes && quiz.timeLimitMinutes > 0) {
      setSecondsLeft(quiz.timeLimitMinutes * 60);
      setTimerLabel('الوقت المتبقي للاختبار');
    } else {
      const cq = quiz.questions[currentIdx];
      const qSecs = cq?.timerSeconds || 0;
      if (qSecs > 0) {
        setSecondsLeft(qSecs);
        setTimerLabel('وقت هذا السؤال');
      } else {
        setSecondsLeft(null);
        setTimerLabel('');
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, currentIdx, quiz?.id]);

  // ---- Tick timer ----
  useEffect(() => {
    if (phase !== 'taking' || secondsLeft === null) return;
    if (secondsLeft <= 0) {
      if (autoFiredRef.current) return;
      autoFiredRef.current = true;
      void handleSubmit(true);
      return;
    }
    const t = setInterval(() => {
      setSecondsLeft((prev) => (prev === null ? null : Math.max(0, prev - 1)));
    }, 1000);
    return () => clearInterval(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, secondsLeft]);

  // ---- Warn before leaving mid-quiz ----
  useEffect(() => {
    if (phase !== 'taking') return;
    const handler = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = '';
    };
    window.addEventListener('beforeunload', handler);
    return () => window.removeEventListener('beforeunload', handler);
  }, [phase]);

  // ---- Animate percentage on results ----
  useEffect(() => {
    const display = resultSubmission || existingSubmission;
    if (phase !== 'results' || !display) {
      setAnimatedPct(0);
      return;
    }
    animateNumber(0, display.percentage, 900, (v) => setAnimatedPct(v));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, resultSubmission, existingSubmission]);

  // ---- Pause audio when leaving current question ----
  useEffect(() => {
    if (audioRef.current) {
      audioRef.current.pause();
      setAudioPlaying(false);
    }
  }, [currentIdx, phase]);

  // =======================================================================
  // Helpers / handlers
  // =======================================================================
  const handleSelectOption = (question: QuizQuestion, optId: string) => {
    const qId = question.id;
    setAnswers((prev) => {
      const current = prev[qId] || { questionId: qId, awardedPoints: 0 };
      if (
        question.type === 'single_choice' ||
        question.type === 'true_false' ||
        question.type === 'audio_identify'
      ) {
        return {
          ...prev,
          [qId]: { ...current, selectedOptionIds: [optId] },
        };
      }
      // multiple_choice
      const selected = current.selectedOptionIds || [];
      const updated = selected.includes(optId)
        ? selected.filter((id) => id !== optId)
        : [...selected, optId];
      return {
        ...prev,
        [qId]: { ...current, selectedOptionIds: updated },
      };
    });
  };

  const handleTextAnswer = (question: QuizQuestion, text: string) => {
    const qId = question.id;
    setAnswers((prev) => {
      const current = prev[qId] || { questionId: qId, awardedPoints: 0 };
      return {
        ...prev,
        [qId]: { ...current, textAnswer: text },
      };
    });
  };

  const handleSubmit = useCallback(
    async (forced: boolean) => {
      if (!quiz || !userData) return;
      if (
        !forced &&
        !window.confirm('هل أنت متأكد من تسليم إجاباتك؟ لا يمكن التراجع بعد التسليم.')
      ) {
        return;
      }
      setSubmitting(true);
      try {
        let earnedPoints = 0;
        const evaluated: Record<string, QuizSubmissionAnswer> = {};

        quiz.questions.forEach((q) => {
          const ans = answers[q.id];
          let isCorrect = false;
          let awarded = 0;

          if (
            q.type === 'single_choice' ||
            q.type === 'true_false' ||
            q.type === 'audio_identify'
          ) {
            const selected = ans?.selectedOptionIds?.[0];
            const correct = q.correctOptionIds?.[0];
            if (selected && selected === correct) {
              isCorrect = true;
              awarded = q.points;
            }
          } else if (q.type === 'multiple_choice') {
            const selSet = new Set(ans?.selectedOptionIds || []);
            const corSet = new Set(q.correctOptionIds || []);
            const isEqual =
              selSet.size === corSet.size &&
              [...selSet].every((x) => corSet.has(x));
            if (isEqual) {
              isCorrect = true;
              awarded = q.points;
            }
          } else if (q.type === 'text_short') {
            const txt = (ans?.textAnswer || '').trim().toLowerCase();
            const target = (q.correctTextAnswer || '').trim().toLowerCase();
            if (txt && target && txt === target) {
              isCorrect = true;
              awarded = q.points;
            }
          }

          earnedPoints += awarded;
          evaluated[q.id] = {
            questionId: q.id,
            selectedOptionIds: ans?.selectedOptionIds || [],
            textAnswer: ans?.textAnswer || '',
            isCorrect,
            awardedPoints: awarded,
          };
        });

        const total = quiz.totalPoints || 1;
        const percentage = Math.round((earnedPoints / total) * 100);
        const passed = percentage >= quiz.passingPercentage;
        const pointsAwarded =
          passed && (quiz.pointsReward || 0) > 0 ? quiz.pointsReward : 0;

        const submission: QuizSubmission = {
          id: `${quiz.id}_${userData.id}`,
          quizId: quiz.id,
          quizTitle: quiz.title,
          deaconId: userData.id,
          deaconName: userData.fullName || userData.username,
          groupId: quiz.groupId || userData.groupId || 'all',
          score: earnedPoints,
          totalPoints: quiz.totalPoints,
          percentage,
          passed,
          pointsAwarded,
          submittedAt: new Date().toISOString(),
          answers: evaluated,
        };

        // Persist submission (id = `${quizId}_${deaconId}` prevents duplicates).
        await setDoc(doc(db, 'quiz_submissions', submission.id), submission);

        // Award points log entry on pass.
        if (pointsAwarded > 0) {
          const now = new Date();
          const monthKey = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
          await addDoc(collection(db, 'point_logs'), {
            deaconId: userData.id,
            reason: `اجتياز اختبار: ${quiz.title}`,
            points: pointsAwarded,
            date: now.toISOString(),
            addedBy: 'system_quiz',
            monthKey,
            activityTypeId: 'quiz',
            groupId: quiz.groupId || userData.groupId || 'all',
          });
        }

        setResultSubmission(submission);
        setPhase('results');
        if (passed) fireConfetti(80);
      } catch (err: any) {
        console.error(err);
        setErrorMsg(
          'حدث خطأ أثناء حفظ نتيجتك: ' + (err?.message || 'خطأ غير معروف'),
        );
      } finally {
        setSubmitting(false);
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [quiz, userData, answers],
  );

  const toggleAudio = () => {
    const el = audioRef.current;
    if (!el) return;
    if (audioPlaying) {
      el.pause();
      setAudioPlaying(false);
    } else {
      el
        .play()
        .then(() => setAudioPlaying(true))
        .catch((e) => {
          console.warn('Audio playback failed', e);
          setAudioPlaying(false);
        });
    }
  };

  // =======================================================================
  // Render: loading
  // =======================================================================
  if (loading) {
    return (
      <div className="min-h-[60vh] flex flex-col items-center justify-center text-slate-300">
        <Loader2 className="w-10 h-10 animate-spin text-purple-400" />
        <p className="mt-4 font-bold">جاري تحميل الاختبار...</p>
      </div>
    );
  }

  // =======================================================================
  // Render: error / not found
  // =======================================================================
  if (!quiz) {
    return (
      <div className="max-w-xl mx-auto px-4 py-12">
        <div className="card-premium p-8 text-center space-y-4 animate-scale-in">
          <div className="w-14 h-14 rounded-2xl bg-rose-500/15 border border-rose-400/30 flex items-center justify-center mx-auto">
            <AlertTriangle className="w-7 h-7 text-rose-400" />
          </div>
          <h2 className="text-xl font-black text-white">تعذر تحميل الاختبار</h2>
          <p className="text-sm text-slate-400">{errorMsg || 'الاختبار غير موجود.'}</p>
          <button
            onClick={() => navigate('/quizzes')}
            className="btn-glow btn-gold px-5 py-2.5 inline-flex items-center gap-2 text-sm"
          >
            <ArrowRight className="w-4 h-4" />
            <span>العودة للاختبارات</span>
          </button>
        </div>
      </div>
    );
  }

  // ---- Quiz availability (active + date range) ----
  const availability = getQuizAvailability(quiz);

  // =======================================================================
  // Render: results (existing submission OR just-submitted)
  // =======================================================================
  const displayResult = resultSubmission || existingSubmission;
  if (phase === 'results' && displayResult) {
    const passed = displayResult.passed;
    const showImmediate = quiz.showResultsImmediately !== false;
    const showAnswers = quiz.showCorrectAnswers !== false;
    const RADIUS = 56;
    const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
    const offset = CIRCUMFERENCE * (1 - animatedPct / 100);
    const gradId = passed ? 'grad-emerald' : 'grad-rose';

    return (
      <div className="max-w-3xl mx-auto px-4 sm:px-6 pb-24 pt-6 space-y-6">
        {/* Banner */}
        <div
          className={`card-premium p-6 md:p-8 text-center space-y-4 animate-fade-in-up ${
            passed ? 'border-emerald-400/40' : 'border-rose-400/40'
          }`}
          style={{
            boxShadow: passed
              ? '0 0 30px -10px rgba(16,185,129,0.4)'
              : '0 0 30px -10px rgba(244,63,94,0.4)',
          }}
        >
          <div
            className={`w-20 h-20 rounded-3xl mx-auto flex items-center justify-center border ${
              passed
                ? 'bg-emerald-500/15 border-emerald-400/40 text-emerald-300'
                : 'bg-rose-500/15 border-rose-400/40 text-rose-300'
            } ${passed ? 'animate-bounce-soft' : ''}`}
          >
            {passed ? (
              <Trophy className="w-11 h-11" />
            ) : (
              <AlertTriangle className="w-11 h-11" />
            )}
          </div>

          <div>
            <h1 className="text-2xl md:text-3xl font-black text-white">
              {passed ? 'مبروك! اجتزت الاختبار بنجاح 🎉' : 'لم تجتز الاختبار هذه المرة'}
            </h1>
            <p className="text-slate-400 text-sm mt-1">{quiz.title}</p>
          </div>

          {/* Percentage circle + stats */}
          {showImmediate ? (
            <div className="flex flex-col sm:flex-row items-center justify-center gap-6 py-2">
              <div className="relative w-36 h-36 flex items-center justify-center">
                <svg viewBox="0 0 140 140" className="w-36 h-36 -rotate-90">
                  <defs>
                    <linearGradient id="grad-emerald" x1="0%" y1="0%" x2="100%" y2="100%">
                      <stop offset="0%" stopColor="#6EE7B7" />
                      <stop offset="100%" stopColor="#047857" />
                    </linearGradient>
                    <linearGradient id="grad-rose" x1="0%" y1="0%" x2="100%" y2="100%">
                      <stop offset="0%" stopColor="#FDA4AF" />
                      <stop offset="100%" stopColor="#BE123C" />
                    </linearGradient>
                  </defs>
                  <circle
                    cx="70"
                    cy="70"
                    r={RADIUS}
                    fill="none"
                    stroke="rgba(255,255,255,0.08)"
                    strokeWidth="10"
                  />
                  <circle
                    cx="70"
                    cy="70"
                    r={RADIUS}
                    fill="none"
                    stroke={`url(#${gradId})`}
                    strokeWidth="10"
                    strokeLinecap="round"
                    strokeDasharray={CIRCUMFERENCE}
                    strokeDashoffset={offset}
                    style={{ transition: 'stroke-dashoffset 0.3s linear' }}
                  />
                </svg>
                <div className="absolute inset-0 flex flex-col items-center justify-center animate-count-up">
                  <span
                    className={`text-3xl font-black ${
                      passed ? 'text-emerald-300' : 'text-rose-300'
                    }`}
                  >
                    {animatedPct}%
                  </span>
                  <span className="text-[11px] text-slate-400">النسبة</span>
                </div>
              </div>

              <div className="flex flex-col gap-2 text-center sm:text-right">
                <div className="glass-soft px-4 py-2 rounded-xl border border-white/10">
                  <span className="text-xs text-slate-400 block">الدرجة</span>
                  <span className="text-xl font-black text-white">
                    {displayResult.score} / {displayResult.totalPoints}
                  </span>
                </div>
                {displayResult.pointsAwarded > 0 && (
                  <div className="px-4 py-2 rounded-xl border border-amber-400/40 bg-amber-500/15 text-amber-200 font-black flex items-center gap-2 justify-center sm:justify-start">
                    <Sparkles className="w-4 h-4" />
                    <span>+{displayResult.pointsAwarded} نقطة</span>
                  </div>
                )}
                <div
                  className={`px-4 py-2 rounded-xl border font-bold text-sm ${
                    passed
                      ? 'border-emerald-400/40 bg-emerald-500/10 text-emerald-200'
                      : 'border-rose-400/40 bg-rose-500/10 text-rose-200'
                  }`}
                >
                  {passed ? '✅ ناجح' : '❌ يحتاج إعادة'}
                </div>
              </div>
            </div>
          ) : (
            <div className="glass-soft p-4 rounded-xl border border-amber-400/30 bg-amber-500/10 text-amber-200 text-sm font-bold flex items-center gap-2 justify-center">
              <Clock className="w-4 h-4" />
              <span>سيتم إعلان النتائج لاحقاً من قبل الخادم.</span>
            </div>
          )}
        </div>

        {/* Per-question review */}
        {showImmediate && showAnswers && (
          <div className="card-premium p-5 md:p-6 space-y-4 animate-fade-in-up stagger-1">
            <h2 className="font-bold text-slate-100 flex items-center gap-2 border-b border-white/10 pb-3">
              <HelpCircle className="w-4 h-4 text-purple-300" />
              <span>مراجعة الإجابات والنموذج الصحيح</span>
            </h2>

            <div className="space-y-3">
              {quiz.questions.map((q, idx) => {
                const ans = displayResult.answers?.[q.id];
                const isCorrect = ans?.isCorrect;
                return (
                  <div
                    key={q.id}
                    className={`p-4 rounded-xl border ${
                      isCorrect
                        ? 'bg-emerald-500/5 border-emerald-400/30'
                        : 'bg-rose-500/5 border-rose-400/30'
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2 mb-2">
                      <span className="font-bold text-slate-100 text-sm leading-relaxed">
                        {idx + 1}. {q.prompt}
                      </span>
                      <span
                        className={`text-xs font-bold px-2 py-0.5 rounded-full whitespace-nowrap ${
                          isCorrect
                            ? 'bg-emerald-500/20 text-emerald-200'
                            : 'bg-rose-500/20 text-rose-200'
                        }`}
                      >
                        {isCorrect ? `+${q.points}` : '0'}
                      </span>
                    </div>

                    {q.options && (
                      <div className="space-y-1.5 pt-1">
                        {q.options.map((opt) => {
                          const wasChosen = ans?.selectedOptionIds?.includes(opt.id);
                          const isCorrectOpt = q.correctOptionIds?.includes(opt.id);
                          let cls =
                            'bg-white/5 border border-white/10 text-slate-300';
                          if (isCorrectOpt) {
                            cls =
                              'bg-emerald-500/10 border border-emerald-400/40 text-emerald-200 font-bold';
                          } else if (wasChosen && !isCorrectOpt) {
                            cls =
                              'bg-rose-500/10 border border-rose-400/40 text-rose-200 line-through';
                          }
                          return (
                            <div
                              key={opt.id}
                              className={`px-3 py-1.5 rounded-lg text-xs flex items-center justify-between ${cls}`}
                            >
                              <span className="flex items-center gap-2">
                                {isCorrectOpt && (
                                  <Check className="w-3.5 h-3.5 text-emerald-400" />
                                )}
                                {wasChosen && !isCorrectOpt && (
                                  <X className="w-3.5 h-3.5 text-rose-400" />
                                )}
                                <span>{opt.text}</span>
                              </span>
                              {isCorrectOpt && (
                                <span className="text-[10px] text-emerald-300 font-bold">
                                  الإجابة الصحيحة
                                </span>
                              )}
                              {wasChosen && !isCorrectOpt && (
                                <span className="text-[10px] text-rose-300 font-bold">
                                  إجابتك
                                </span>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    )}

                    {q.type === 'text_short' && (
                      <div className="space-y-1 pt-1 text-xs">
                        <div className="px-3 py-1.5 rounded-lg bg-rose-500/10 border border-rose-400/40 text-rose-200">
                          <span className="font-bold">إجابتك: </span>
                          <span>{ans?.textAnswer || '—'}</span>
                        </div>
                        <div className="px-3 py-1.5 rounded-lg bg-emerald-500/10 border border-emerald-400/40 text-emerald-200">
                          <span className="font-bold">الإجابة الصحيحة: </span>
                          <span>{q.correctTextAnswer}</span>
                        </div>
                      </div>
                    )}

                    {q.explanation && (
                      <p className="text-xs text-slate-400 mt-2 pt-2 border-t border-white/5 flex items-start gap-1">
                        <HelpCircle className="w-3.5 h-3.5 text-purple-300 shrink-0 mt-0.5" />
                        <span>{q.explanation}</span>
                      </p>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        )}

        <div className="text-center pt-2">
          <button
            onClick={() => navigate('/quizzes')}
            className="btn-glow px-6 py-2.5 inline-flex items-center gap-2 text-sm"
          >
            <ArrowRight className="w-4 h-4" />
            <span>العودة للاختبارات</span>
          </button>
        </div>
      </div>
    );
  }

  // =======================================================================
  // Render: not available
  // =======================================================================
  if (!availability.available) {
    return (
      <div className="max-w-xl mx-auto px-4 py-12">
        <div className="card-premium p-8 text-center space-y-4 animate-scale-in">
          <div className="w-14 h-14 rounded-2xl bg-amber-500/15 border border-amber-400/30 flex items-center justify-center mx-auto">
            <Clock className="w-7 h-7 text-amber-400" />
          </div>
          <h2 className="text-xl font-black text-white">الاختبار غير متاح الآن</h2>
          <p className="text-sm text-slate-400">{availability.reason}</p>
          <button
            onClick={() => navigate('/quizzes')}
            className="btn-glow px-5 py-2.5 inline-flex items-center gap-2 text-sm"
          >
            <ArrowRight className="w-4 h-4" />
            <span>العودة للاختبارات</span>
          </button>
        </div>
      </div>
    );
  }

  // =======================================================================
  // Render: start screen
  // =======================================================================
  if (phase === 'start') {
    return (
      <div className="max-w-2xl mx-auto px-4 sm:px-6 pb-24 pt-6 space-y-5">
        <div className="card-premium p-6 md:p-8 space-y-5 animate-fade-in-up">
          <div className="flex items-center gap-3">
            <span className="w-12 h-12 rounded-2xl bg-purple-500/15 border border-purple-400/30 flex items-center justify-center text-purple-300">
              <Award className="w-6 h-6" />
            </span>
            <div>
              <h1 className="text-xl md:text-2xl font-black text-white leading-tight">
                {quiz.title}
              </h1>
              <span className="text-xs text-slate-400">
                اختبار في {quiz.subject === 'hymns' ? 'الألحان' : quiz.subject === 'rituals' ? 'الطقس' : quiz.subject === 'coptic' ? 'القبطية' : quiz.subject === 'bible' ? 'الكتاب المقدس' : quiz.subject === 'creed' ? 'العقيدة' : quiz.subject === 'patrology' ? 'سير الآباء' : 'روحيات'}
              </span>
            </div>
          </div>

          {quiz.description && (
            <p className="text-sm text-slate-300 leading-relaxed">{quiz.description}</p>
          )}

          {quiz.instructions && (
            <div className="glass-soft p-4 rounded-xl border border-purple-400/20">
              <p className="text-xs font-bold text-purple-300 mb-1 flex items-center gap-1">
                <HelpCircle className="w-3.5 h-3.5" />
                <span>تعليمات</span>
              </p>
              <p className="text-sm text-slate-300 whitespace-pre-wrap">{quiz.instructions}</p>
            </div>
          )}

          {/* Stats grid */}
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
            <StatTile
              icon={HelpCircle}
              label="عدد الأسئلة"
              value={`${quiz.questions.length}`}
              tone="purple"
            />
            <StatTile
              icon={Award}
              label="إجمالي الدرجات"
              value={`${quiz.totalPoints}`}
              tone="gold"
            />
            {quiz.timeLimitMinutes && quiz.timeLimitMinutes > 0 ? (
              <StatTile
                icon={Clock}
                label="المدة"
                value={`${quiz.timeLimitMinutes} دقيقة`}
                tone="emerald"
              />
            ) : (
              <StatTile icon={Clock} label="المؤقت" value="بدون" tone="emerald" />
            )}
            <StatTile
              icon={Sparkles}
              label="نسبة النجاح"
              value={`${quiz.passingPercentage}%`}
              tone="sky"
            />
          </div>

          {quiz.pointsReward > 0 && (
            <div className="glass-soft px-4 py-3 rounded-xl border border-amber-400/30 bg-amber-500/10 text-amber-200 text-sm font-bold flex items-center gap-2">
              <Trophy className="w-4 h-4 text-amber-300" />
              <span>
                عند اجتياز الاختبار ستحصل على{' '}
                <span className="font-black">+{quiz.pointsReward} نقطة</span>
              </span>
            </div>
          )}

          {existingSubmission && (
            <div className="glass-soft px-4 py-3 rounded-xl border border-sky-400/30 bg-sky-500/10 text-sky-200 text-xs font-bold flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 text-sky-300" />
              <span>
                لديك محاولة سابقة بنسبة {existingSubmission.percentage}% — يمكنك إعادة المحاولة الآن.
              </span>
            </div>
          )}

          {errorMsg && (
            <div className="glass-soft px-4 py-3 rounded-xl border border-rose-400/30 bg-rose-500/10 text-rose-200 text-xs font-bold flex items-center gap-2">
              <AlertTriangle className="w-4 h-4 text-rose-400" />
              <span>{errorMsg}</span>
            </div>
          )}

          <button
            onClick={() => setPhase('taking')}
            className="btn-glow btn-gold w-full py-3 flex items-center justify-center gap-2 text-base font-black"
          >
            <Sparkles className="w-5 h-5" />
            <span>ابدأ الاختبار</span>
          </button>
        </div>
      </div>
    );
  }

  // =======================================================================
  // Render: taking (active question)
  // =======================================================================
  const currentQ = quiz.questions[currentIdx];
  const totalQuestions = quiz.questions.length;
  const progressPct = ((currentIdx + 1) / totalQuestions) * 100;
  const isLast = currentIdx === totalQuestions - 1;
  const currentAnswer = answers[currentQ.id];
  const selectedIds = currentAnswer?.selectedOptionIds || [];

  return (
    <div className="max-w-2xl mx-auto px-4 sm:px-6 pb-24 pt-6 space-y-5">
      {/* Top bar: title + timer */}
      <div className="glass rounded-2xl p-4 flex items-center justify-between gap-3 animate-fade-in">
        <div className="min-w-0">
          <h1 className="font-bold text-white text-sm md:text-base truncate">
            {quiz.title}
          </h1>
          <span className="text-xs text-slate-400">
            السؤال {currentIdx + 1} من {totalQuestions}
          </span>
        </div>
        {secondsLeft !== null && (
          <div
            className={`flex items-center gap-2 px-3 py-1.5 rounded-xl border font-mono font-bold text-sm shrink-0 ${
              secondsLeft <= 10
                ? 'bg-rose-500/15 border-rose-400/40 text-rose-300 animate-pulse-glow'
                : 'bg-purple-500/15 border-purple-400/40 text-purple-200'
            }`}
            dir="ltr"
          >
            <Clock className="w-4 h-4" />
            <span>{formatTime(secondsLeft)}</span>
            {timerLabel && (
              <span className="text-[10px] text-slate-400 font-sans" dir="rtl">
                {timerLabel}
              </span>
            )}
          </div>
        )}
      </div>

      {/* Progress bar */}
      <div className="space-y-1">
        <div className="progress-track">
          <div
            className="progress-fill progress-fill-purple"
            style={{ width: `${progressPct}%` }}
          />
        </div>
        <div className="flex items-center justify-between text-[11px] text-slate-400">
          <span>{Math.round(progressPct)}% مكتمل</span>
          <span>{currentQ.points} درجة لهذا السؤال</span>
        </div>
      </div>

      {/* Current question */}
      <div className="card-premium p-6 md:p-7 space-y-5 animate-fade-in-up">
        <div className="flex items-start justify-between gap-3">
          <h2 className="text-base md:text-lg font-black text-white leading-relaxed">
            <span className="text-purple-300">{currentIdx + 1}.</span>{' '}
            {currentQ.prompt}
          </h2>
        </div>

        {/* Image (if any) */}
        {currentQ.imageUrl && (
          <img
            src={currentQ.imageUrl}
            alt="سؤال"
            className="rounded-xl border border-white/10 max-h-72 w-auto mx-auto"
          />
        )}

        {/* Audio player (audio_identify) */}
        {currentQ.type === 'audio_identify' && currentQ.audioUrl && (
          <div className="glass-soft p-3 rounded-xl border border-emerald-400/20 flex items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-emerald-200">
              <Volume2 className="w-5 h-5 text-emerald-300" />
              <span className="text-xs font-bold">استمع للمقطع الصوتي</span>
            </div>
            <button
              type="button"
              onClick={toggleAudio}
              className="btn-emerald px-3 py-1.5 flex items-center gap-2 text-xs font-bold rounded-lg"
            >
              {audioPlaying ? (
                <>
                  <Pause className="w-4 h-4" />
                  <span>إيقاف</span>
                </>
              ) : (
                <>
                  <Play className="w-4 h-4" />
                  <span>تشغيل</span>
                </>
              )}
            </button>
            <audio
              ref={audioRef}
              src={currentQ.audioUrl}
              onEnded={() => setAudioPlaying(false)}
              className="hidden"
              preload="auto"
            />
          </div>
        )}

        {/* True / False big buttons */}
        {currentQ.type === 'true_false' && currentQ.options && (
          <div className="grid grid-cols-2 gap-3">
            {currentQ.options.map((opt) => {
              const selected = selectedIds.includes(opt.id);
              const isTrue = opt.id === 'opt_true';
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => handleSelectOption(currentQ, opt.id)}
                  className={`py-6 rounded-2xl border-2 font-black text-base flex flex-col items-center gap-2 transition-all ${
                    selected
                      ? isTrue
                        ? 'bg-emerald-500/20 border-emerald-400 text-emerald-200 shadow-[0_0_24px_-6px_rgba(16,185,129,0.6)]'
                        : 'bg-rose-500/20 border-rose-400 text-rose-200 shadow-[0_0_24px_-6px_rgba(244,63,94,0.6)]'
                      : 'bg-white/5 border-white/10 text-slate-300 hover:border-white/30'
                  }`}
                >
                  {isTrue ? (
                    <Check className="w-8 h-8" />
                  ) : (
                    <X className="w-8 h-8" />
                  )}
                  <span>{opt.text}</span>
                </button>
              );
            })}
          </div>
        )}

        {/* Choice options (single / multiple / audio_identify) */}
        {currentQ.type !== 'true_false' &&
          currentQ.type !== 'text_short' &&
          currentQ.options && (
            <div className="space-y-2.5">
              {currentQ.options.map((opt) => {
                const selected = selectedIds.includes(opt.id);
                const isMulti = currentQ.type === 'multiple_choice';
                return (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => handleSelectOption(currentQ, opt.id)}
                    className={`w-full p-4 rounded-2xl border-2 text-right transition-all flex items-center justify-between gap-3 ${
                      selected
                        ? 'border-amber-400 bg-amber-500/10 text-amber-100 font-bold shadow-[0_0_24px_-6px_rgba(245,194,66,0.6)] ring-2 ring-amber-400/40'
                        : 'border-white/10 bg-white/5 hover:border-purple-400/40 text-slate-200'
                    }`}
                  >
                    <span className="text-sm">{opt.text}</span>
                    <span
                      className={`shrink-0 w-5 h-5 flex items-center justify-center border-2 transition-all ${
                        selected
                          ? 'bg-amber-400 border-amber-400 text-slate-900'
                          : 'border-slate-500'
                      } ${isMulti ? 'rounded-md' : 'rounded-full'}`}
                    >
                      {selected && <Check className="w-3.5 h-3.5 stroke-[3]" />}
                    </span>
                  </button>
                );
              })}
            </div>
          )}

        {/* Text short input */}
        {currentQ.type === 'text_short' && (
          <div>
            <input
              type="text"
              value={currentAnswer?.textAnswer || ''}
              onChange={(e) => handleTextAnswer(currentQ, e.target.value)}
              placeholder="اكتب إجابتك هنا..."
              className="input-premium text-base font-bold"
              autoFocus
            />
          </div>
        )}
      </div>

      {/* Error toast (mid-quiz) */}
      {errorMsg && (
        <div className="glass-soft px-4 py-3 rounded-xl border border-rose-400/30 bg-rose-500/10 text-rose-200 text-sm font-bold flex items-center gap-2 animate-slide-in-right">
          <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0" />
          <span>{errorMsg}</span>
        </div>
      )}

      {/* Navigation buttons */}
      <div className="flex items-center justify-between gap-3">
        <button
          type="button"
          disabled={currentIdx === 0}
          onClick={() => setCurrentIdx((p) => Math.max(0, p - 1))}
          className="px-4 py-2.5 rounded-xl border border-white/10 text-slate-300 font-bold text-xs disabled:opacity-30 disabled:pointer-events-none hover:bg-white/5 transition-all"
        >
          السابق
        </button>

        {isLast ? (
          <button
            type="button"
            disabled={submitting}
            onClick={() => handleSubmit(false)}
            className="btn-glow btn-emerald px-6 py-2.5 flex items-center gap-2 text-sm"
          >
            {submitting ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <CheckCircle2 className="w-4 h-4" />
            )}
            <span>تسليم الاختبار</span>
          </button>
        ) : (
          <button
            type="button"
            onClick={() => setCurrentIdx((p) => p + 1)}
            className="btn-glow px-6 py-2.5 flex items-center gap-2 text-sm"
          >
            <span>التالي</span>
            <ArrowRight className="w-4 h-4 rotate-180" />
          </button>
        )}
      </div>
    </div>
  );
};

// ---------------------------------------------------------------------------
// Small stat tile used on the start screen
// ---------------------------------------------------------------------------
interface StatTileProps {
  icon: ComponentType<{ className?: string }>;
  label: string;
  value: string;
  tone: 'purple' | 'gold' | 'emerald' | 'sky';
}
const StatTile = ({ icon: Icon, label, value, tone }: StatTileProps) => {
  const toneClasses: Record<StatTileProps['tone'], string> = {
    purple: 'bg-purple-500/10 border-purple-400/30 text-purple-200',
    gold: 'bg-amber-500/10 border-amber-400/30 text-amber-200',
    emerald: 'bg-emerald-500/10 border-emerald-400/30 text-emerald-200',
    sky: 'bg-sky-500/10 border-sky-400/30 text-sky-200',
  };
  return (
    <div className={`glass-soft p-3 rounded-xl border ${toneClasses[tone]}`}>
      <Icon className="w-4 h-4 mb-1 opacity-80" />
      <div className="text-base font-black">{value}</div>
      <div className="text-[10px] text-slate-400">{label}</div>
    </div>
  );
};
