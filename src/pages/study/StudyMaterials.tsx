// ============================================================================
// StudyMaterials — Premium dark-cosmic study library page.
//
// Renders the seven subjects (hymns, rituals, coptic, bible, creed, patrology,
// spiritual) as filterable cards with inline audio playback (single shared
// <audio> element — only one material plays at a time), video / attachment
// links, expandable text notes, and admin CRUD.
// ============================================================================
import React, { useState, useEffect, useRef, useMemo } from 'react';
import {
  collection, onSnapshot, addDoc, deleteDoc, doc, updateDoc,
  query, orderBy,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useAuth } from '../../contexts/AuthContext';
import { StudyMaterial, StudySubject, ChorusGroup } from '../../types';
import { initDefaultChoruses } from '../../lib/chorusHelper';
import {
  BookOpen, Music, FileText, Plus, Trash2, Pencil, Play, Pause,
  ExternalLink, Video, Download, ListFilter, Search, LoaderCircle,
  Sparkles, CircleCheckBig, X, HeartHandshake, Crown, Volume2,
} from 'lucide-react';
import clsx from 'clsx';

// ---------------------------------------------------------------------------
// Subjects metadata — colors + icons + display names.
// ---------------------------------------------------------------------------
const SUBJECTS_METADATA: Record<
  StudySubject,
  { name: string; color: string; icon: any; gradient: string; badge: string }
> = {
  hymns:     { name: 'الألحان والمردات',    color: 'purple',  icon: Music,           gradient: 'from-purple-500 to-indigo-600',   badge: 'badge-glow' },
  rituals:   { name: 'الطقس الكنسي',        color: 'rose',    icon: BookOpen,        gradient: 'from-rose-500 to-pink-600',       badge: 'badge-rose' },
  coptic:    { name: 'اللغة القبطية',       color: 'emerald', icon: FileText,        gradient: 'from-emerald-500 to-teal-600',    badge: 'badge-emerald' },
  bible:     { name: 'الكتاب المقدس',       color: 'amber',   icon: BookOpen,        gradient: 'from-amber-500 to-orange-600',    badge: 'badge-gold' },
  creed:     { name: 'العقيدة المسيحية',    color: 'sky',     icon: Sparkles,        gradient: 'from-sky-500 to-blue-600',       badge: 'badge-sky' },
  patrology: { name: 'سير الآباء والشهداء',  color: 'rose',    icon: Crown,           gradient: 'from-rose-600 to-red-700',        badge: 'badge-rose' },
  spiritual: { name: 'روحيات ومحاضرات',      color: 'teal',    icon: HeartHandshake,  gradient: 'from-teal-500 to-cyan-600',       badge: 'badge-emerald' },
};

const SUBJECT_KEYS = Object.keys(SUBJECTS_METADATA) as StudySubject[];

// Helper to map a subject color to a tailwind text/bg class set for icons.
const subjectIconClasses: Record<string, string> = {
  purple:  'bg-purple-500/15 text-purple-300 border-purple-500/30',
  rose:    'bg-rose-500/15 text-rose-300 border-rose-500/30',
  emerald: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30',
  amber:   'bg-amber-500/15 text-amber-300 border-amber-500/30',
  sky:     'bg-sky-500/15 text-sky-300 border-sky-500/30',
  teal:    'bg-teal-500/15 text-teal-300 border-teal-500/30',
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
const formatTime = (seconds: number): string => {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00';
  const m = Math.floor(seconds / 60);
  const s = Math.floor(seconds % 60);
  return `${m}:${s.toString().padStart(2, '0')}`;
};

const emptyForm = (): {
  title: string;
  description: string;
  subject: StudySubject;
  groupId: string;
  audioUrl: string;
  attachmentUrl: string;
  videoUrl: string;
  content: string;
  targetStage: string;
} => ({
  title: '',
  description: '',
  subject: 'hymns',
  groupId: 'all',
  audioUrl: '',
  attachmentUrl: '',
  videoUrl: '',
  content: '',
  targetStage: '',
});

// ============================================================================
// Component
// ============================================================================
export const StudyMaterials: React.FC = () => {
  const { userData } = useAuth();
  const isAdminOrAssistant =
    userData?.role === 'admin' ||
    userData?.role === 'chorus_admin' ||
    userData?.role === 'assistant';

  // Data state
  const [materials, setMaterials] = useState<StudyMaterial[]>([]);
  const [choruses, setChoruses] = useState<ChorusGroup[]>([]);
  const [loading, setLoading] = useState(true);

  // Filters
  const [selectedSubject, setSelectedSubject] = useState<string>('all');
  const [selectedChorus, setSelectedChorus] = useState<string>(
    // Admins default to "all", deacons default to their own chorus.
    isAdminOrAssistant ? 'all' : (userData?.groupId || 'all')
  );
  const [searchQuery, setSearchQuery] = useState('');

  // Shared audio player state (cards)
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [currentPlayingId, setCurrentPlayingId] = useState<string | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [progress, setProgress] = useState(0);
  const [duration, setDuration] = useState(0);

  // Form-preview audio (in modal) — separate from the shared player so it
  // doesn't interfere with the card state machine.
  const previewAudioRef = useRef<HTMLAudioElement | null>(null);
  const [isPreviewPlaying, setIsPreviewPlaying] = useState(false);

  // Modal state
  const [showAddModal, setShowAddModal] = useState(false);
  const [editingItem, setEditingItem] = useState<StudyMaterial | null>(null);
  const [saving, setSaving] = useState(false);
  const [formData, setFormData] = useState(emptyForm());

  // Inline "toasts" (success + error) — matches the codebase pattern.
  const [successMsg, setSuccessMsg] = useState('');
  const [errorMsg, setErrorMsg] = useState('');

  // Cards that have their content expanded (notes toggle).
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());

  // ===========================================================================
  // EFFECTS — Firestore subscriptions
  // ===========================================================================

  // Bootstrap chorus_groups on mount if empty + live-subscribe thereafter.
  useEffect(() => {
    // Seed defaults first if Firestore is empty.
    (async () => {
      try {
        const seeded = await initDefaultChoruses();
        if (seeded.length) setChoruses(prev => (prev.length ? prev : seeded));
      } catch (e) {
        console.warn('initDefaultChoruses failed', e);
      }
    })();

    const unsub = onSnapshot(
      collection(db, 'chorus_groups'),
      (snap) => {
        if (!snap.empty) {
          const list = snap.docs
            .map(d => ({ id: d.id, ...d.data() } as ChorusGroup))
            .sort((a, b) => (a.order ?? 99) - (b.order ?? 99));
          setChoruses(list);
        }
      },
      (err) => console.warn('chorus_groups snapshot error', err)
    );
    return () => unsub();
  }, []);

  // Live materials subscription. Sort by createdAt desc — we filter
  // chorus / subject / search client-side to avoid composite-index headaches.
  useEffect(() => {
    const q = query(collection(db, 'study_materials'), orderBy('createdAt', 'desc'));
    const unsub = onSnapshot(
      q,
      (snap) => {
        const list = snap.docs.map(d => ({ id: d.id, ...d.data() } as StudyMaterial));
        setMaterials(list);
        setLoading(false);
      },
      (err) => {
        console.error('study_materials snapshot error', err);
        setErrorMsg('تعذّر تحميل المواد الدراسية. حاول مرة أخرى.');
        setLoading(false);
      }
    );
    return () => unsub();
  }, []);

  // Default filter for deacons: their own chorus (overrides "all" fallback).
  useEffect(() => {
    if (userData?.role === 'deacon' && userData.groupId) {
      setSelectedChorus(userData.groupId);
    }
  }, [userData]);

  // Cleanup audio on unmount.
  useEffect(() => {
    return () => {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current = null;
      }
      if (previewAudioRef.current) {
        previewAudioRef.current.pause();
        previewAudioRef.current = null;
      }
    };
  }, []);

  // Auto-clear toasts.
  useEffect(() => {
    if (!successMsg) return;
    const t = setTimeout(() => setSuccessMsg(''), 3500);
    return () => clearTimeout(t);
  }, [successMsg]);
  useEffect(() => {
    if (!errorMsg) return;
    const t = setTimeout(() => setErrorMsg(''), 5000);
    return () => clearTimeout(t);
  }, [errorMsg]);

  // ===========================================================================
  // FILTERING — client-side by group + subject + search.
  // ===========================================================================
  const filteredMaterials = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return materials.filter(item => {
      // Chorus filter: match the specific chorus OR materials that target 'all'.
      if (selectedChorus !== 'all' && item.groupId !== 'all' && item.groupId !== selectedChorus) {
        return false;
      }
      // Subject filter
      if (selectedSubject !== 'all' && item.subject !== selectedSubject) {
        return false;
      }
      // Search across title / description / content.
      if (q) {
        const matchTitle = (item.title || '').toLowerCase().includes(q);
        const matchDesc = (item.description || '').toLowerCase().includes(q);
        const matchContent = (item.content || '').toLowerCase().includes(q);
        if (!matchTitle && !matchDesc && !matchContent) return false;
      }
      return true;
    });
  }, [materials, selectedChorus, selectedSubject, searchQuery]);

  // ===========================================================================
  // AUDIO PLAYER — single shared <audio> element controlled by React state.
  // ===========================================================================

  // Attach listeners once on mount.
  useEffect(() => {
    const el = audioRef.current;
    if (!el) return;

    const onTime = () => setProgress(el.currentTime);
    const onMeta = () => setDuration(el.duration || 0);
    const onEnd = () => {
      setIsPlaying(false);
      setProgress(0);
      setCurrentPlayingId(null);
      el.currentTime = 0;
    };
    const onPlay = () => setIsPlaying(true);
    const onPause = () => setIsPlaying(false);

    el.addEventListener('timeupdate', onTime);
    el.addEventListener('loadedmetadata', onMeta);
    el.addEventListener('durationchange', onMeta);
    el.addEventListener('ended', onEnd);
    el.addEventListener('play', onPlay);
    el.addEventListener('pause', onPause);

    return () => {
      el.removeEventListener('timeupdate', onTime);
      el.removeEventListener('loadedmetadata', onMeta);
      el.removeEventListener('durationchange', onMeta);
      el.removeEventListener('ended', onEnd);
      el.removeEventListener('play', onPlay);
      el.removeEventListener('pause', onPause);
    };
  }, []);

  const handleToggleAudio = (item: StudyMaterial) => {
    const el = audioRef.current;
    if (!el || !item.audioUrl) return;

    // Same item → toggle play/pause.
    if (currentPlayingId === item.id) {
      if (el.paused) {
        el.play().catch(err => {
          console.warn('audio play failed', err);
          setErrorMsg('تعذّر تشغيل المقطع الصوتي.');
        });
      } else {
        el.pause();
      }
      return;
    }

    // Switching to a different material → reset & load new source.
    el.pause();
    el.currentTime = 0;
    el.src = item.audioUrl;
    setProgress(0);
    setDuration(0);
    setCurrentPlayingId(item.id);
    setIsPlaying(false);
    el.play()
      .then(() => setIsPlaying(true))
      .catch(err => {
        console.warn('audio play failed', err);
        setErrorMsg('تعذّر تشغيل المقطع الصوتي. تحقق من الرابط.');
        setCurrentPlayingId(null);
      });
  };

  const handleSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const el = audioRef.current;
    if (!el) return;
    const value = Number(e.target.value);
    el.currentTime = value;
    setProgress(value);
  };

  // ===========================================================================
  // MODAL — add / edit
  // ===========================================================================
  const openCreateModal = () => {
    setEditingItem(null);
    setFormData({
      ...emptyForm(),
      // Pre-fill the chorus filter when an admin is browsing a specific group.
      groupId: selectedChorus !== 'all' ? selectedChorus : 'all',
    });
    stopPreview();
    setShowAddModal(true);
  };

  const openEditModal = (item: StudyMaterial) => {
    setEditingItem(item);
    setFormData({
      title: item.title || '',
      description: item.description || '',
      subject: item.subject || 'hymns',
      groupId: item.groupId || 'all',
      audioUrl: item.audioUrl || '',
      attachmentUrl: item.attachmentUrl || '',
      videoUrl: item.videoUrl || '',
      content: item.content || '',
      targetStage: item.targetStage || '',
    });
    stopPreview();
    setShowAddModal(true);
  };

  const closeModal = () => {
    stopPreview();
    setShowAddModal(false);
    setEditingItem(null);
  };

  // Preview audio in the modal — separate from the shared card player.
  const togglePreview = () => {
    if (!formData.audioUrl.trim()) {
      setErrorMsg('أدخل رابط المقطع الصوتي أولاً للمعاينة.');
      return;
    }
    if (!previewAudioRef.current) {
      previewAudioRef.current = new Audio();
    }
    const el = previewAudioRef.current;

    if (isPreviewPlaying) {
      el.pause();
      setIsPreviewPlaying(false);
      return;
    }

    if (el.src !== formData.audioUrl) {
      el.src = formData.audioUrl;
      el.currentTime = 0;
    }
    el.play()
      .then(() => setIsPreviewPlaying(true))
      .catch(err => {
        console.warn('preview play failed', err);
        setErrorMsg('تعذّر تشغيل المعاينة. تحقق من الرابط.');
        setIsPreviewPlaying(false);
      });
    el.onended = () => {
      setIsPreviewPlaying(false);
      el.currentTime = 0;
    };
  };

  const stopPreview = () => {
    if (previewAudioRef.current) {
      previewAudioRef.current.pause();
      previewAudioRef.current.currentTime = 0;
      previewAudioRef.current.onended = null;
    }
    setIsPreviewPlaying(false);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!formData.title.trim()) {
      setErrorMsg('الرجاء إدخال عنوان للمادة.');
      return;
    }
    setSaving(true);
    try {
      const base = {
        title: formData.title.trim(),
        description: formData.description.trim(),
        subject: formData.subject,
        groupId: formData.groupId,
        audioUrl: formData.audioUrl.trim(),
        attachmentUrl: formData.attachmentUrl.trim(),
        videoUrl: formData.videoUrl.trim(),
        content: formData.content.trim(),
        targetStage: formData.targetStage.trim(),
      };

      if (editingItem) {
        await updateDoc(doc(db, 'study_materials', editingItem.id), {
          ...base,
          updatedAt: new Date().toISOString(),
        });
        setSuccessMsg('تم تحديث المادة بنجاح ✨');
      } else {
        await addDoc(collection(db, 'study_materials'), {
          ...base,
          createdBy: userData?.id || 'unknown',
          createdByName: userData?.fullName || 'الخادم المسؤول',
          createdAt: new Date().toISOString(),
        });
        setSuccessMsg('تمت إضافة المادة بنجاح ✨');
      }
      closeModal();
    } catch (err: any) {
      console.error('save study_material failed', err);
      setErrorMsg('حدث خطأ أثناء حفظ المادة. حاول مرة أخرى.');
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string, title: string) => {
    if (!window.confirm(`هل أنت متأكد من حذف «${title}»؟ لا يمكن التراجع عن هذا الإجراء.`)) {
      return;
    }
    try {
      // If we're deleting the currently playing material, stop audio first.
      if (currentPlayingId === id && audioRef.current) {
        audioRef.current.pause();
        audioRef.current.src = '';
        setCurrentPlayingId(null);
        setIsPlaying(false);
      }
      await deleteDoc(doc(db, 'study_materials', id));
      setSuccessMsg('تم حذف المادة بنجاح.');
    } catch (err: any) {
      console.error('delete study_material failed', err);
      setErrorMsg('تعذّر حذف المادة. حاول مرة أخرى.');
    }
  };

  const toggleExpanded = (id: string) => {
    setExpandedIds(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  // ===========================================================================
  // RENDER
  // ===========================================================================
  return (
    <div className="relative space-y-6 p-4 md:p-6 max-w-7xl mx-auto">
      {/* Hidden single shared audio element for card playback. */}
      <audio ref={audioRef} preload="none" />

      {/* ---------- Inline toasts ---------- */}
      {successMsg && (
        <div className="fixed top-4 left-1/2 -translate-x-1/2 z-[60] glass border border-emerald-500/30 rounded-2xl px-5 py-3 flex items-center gap-3 shadow-lg animate-slide-in-right">
          <CircleCheckBig className="w-5 h-5 text-emerald-400 shrink-0" />
          <span className="text-sm font-bold text-emerald-200">{successMsg}</span>
          <button
            onClick={() => setSuccessMsg('')}
            className="text-slate-400 hover:text-white"
            aria-label="إغلاق"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      )}
      {errorMsg && (
        <div className="fixed top-4 left-1/2 -translate-x-1/2 z-[60] glass border border-rose-500/30 rounded-2xl px-5 py-3 flex items-center gap-3 shadow-lg animate-slide-in-right">
          <X className="w-5 h-5 text-rose-400 shrink-0" />
          <span className="text-sm font-bold text-rose-200">{errorMsg}</span>
          <button
            onClick={() => setErrorMsg('')}
            className="text-slate-400 hover:text-white"
            aria-label="إغلاق"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      )}

      {/* ---------- Header ---------- */}
      <header className="card-premium p-6 md:p-8 animate-fade-in-up">
        <div className="flex flex-col md:flex-row md:items-center md:justify-between gap-4">
          <div className="flex items-center gap-4">
            <div className="relative shrink-0">
              <div className="absolute inset-0 bg-gradient-to-br from-amber-400/30 to-purple-600/30 blur-xl rounded-2xl" />
              <div className="relative p-4 rounded-2xl bg-gradient-to-br from-amber-500/20 to-purple-600/20 border border-amber-500/30 animate-float">
                <BookOpen className="w-7 h-7 md:w-8 md:h-8 text-amber-300" />
              </div>
            </div>
            <div>
              <h1 className="text-2xl md:text-4xl font-black text-gradient-gold leading-tight">
                المواد الدراسية
              </h1>
              <p className="text-slate-300/80 text-sm md:text-base mt-1">
                مكتبة شاملة للألحان والطقس والكتاب المقدس
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <div className="badge-glow">
              <Sparkles className="w-3.5 h-3.5" />
              <span>{filteredMaterials.length} مادة</span>
            </div>
            <div className="badge-emerald">
              <BookOpen className="w-3.5 h-3.5" />
              <span>{materials.length} إجمالي</span>
            </div>
          </div>
        </div>
      </header>

      {/* ---------- Subject tabs (horizontal scrollable on mobile) ---------- */}
      <div className="glass rounded-2xl p-3 animate-fade-in-up">
        <div className="flex gap-2 overflow-x-auto no-scrollbar pb-1">
          <button
            onClick={() => setSelectedSubject('all')}
            className={clsx(
              'shrink-0 inline-flex items-center gap-2 px-4 py-2.5 rounded-xl text-sm font-bold transition-all border',
              selectedSubject === 'all'
                ? 'bg-gradient-to-r from-purple-600 to-indigo-600 text-white border-purple-400/50 shadow-lg shadow-purple-500/30'
                : 'bg-white/5 text-slate-300 border-white/10 hover:bg-white/10 hover:text-white'
            )}
          >
            <ListFilter className="w-4 h-4" />
            <span>الكل</span>
          </button>
          {SUBJECT_KEYS.map(key => {
            const meta = SUBJECTS_METADATA[key];
            const Icon = meta.icon;
            const active = selectedSubject === key;
            return (
              <button
                key={key}
                onClick={() => setSelectedSubject(key)}
                className={clsx(
                  'shrink-0 inline-flex items-center gap-2 px-4 py-2.5 rounded-xl text-sm font-bold transition-all border',
                  active
                    ? clsx('bg-gradient-to-r', meta.gradient, 'text-white border-white/30 shadow-lg')
                    : 'bg-white/5 text-slate-300 border-white/10 hover:bg-white/10 hover:text-white'
                )}
              >
                <Icon className="w-4 h-4" />
                <span>{meta.name}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* ---------- Filters bar ---------- */}
      <div className="glass rounded-2xl p-4 animate-fade-in-up">
        <div className="flex flex-col md:flex-row gap-3">
          {/* Group selector */}
          <div className="flex-1">
            <label className="block text-xs font-bold text-slate-400 mb-1.5">الخورس</label>
            <div className="relative">
              <select
                value={selectedChorus}
                onChange={e => setSelectedChorus(e.target.value)}
                className="input-premium appearance-none pr-10 pl-3"
                disabled={!isAdminOrAssistant && !!userData?.groupId}
              >
                <option value="all">جميع الخوارس + المواد العامة</option>
                {choruses.map(c => (
                  <option key={c.id} value={c.id}>{c.name}</option>
                ))}
              </select>
              <ListFilter className="w-4 h-4 text-slate-400 absolute right-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            </div>
          </div>

          {/* Search input */}
          <div className="flex-1">
            <label className="block text-xs font-bold text-slate-400 mb-1.5">بحث</label>
            <div className="relative">
              <input
                type="text"
                value={searchQuery}
                onChange={e => setSearchQuery(e.target.value)}
                placeholder="ابحث عن لحن، طقس، موضوع…"
                className="input-premium pr-10 pl-3"
              />
              <Search className="w-4 h-4 text-slate-400 absolute right-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            </div>
          </div>
        </div>
      </div>

      {/* ---------- Materials grid / loading / empty ---------- */}
      {loading ? (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
          {Array.from({ length: 6 }).map((_, i) => (
            <div
              key={i}
              className="card-premium p-5 space-y-3 animate-pulse"
              style={{ minHeight: 220 }}
            >
              <div className="flex justify-between">
                <div className="h-5 w-24 bg-white/10 rounded-full" />
                <div className="h-5 w-16 bg-white/10 rounded-full" />
              </div>
              <div className="h-6 w-3/4 bg-white/10 rounded-lg" />
              <div className="h-4 w-full bg-white/5 rounded" />
              <div className="h-4 w-2/3 bg-white/5 rounded" />
              <div className="h-10 w-full bg-white/5 rounded-xl mt-3" />
            </div>
          ))}
        </div>
      ) : filteredMaterials.length === 0 ? (
        <div className="card-premium p-10 md:p-16 text-center animate-fade-in">
          <div className="inline-flex items-center justify-center w-20 h-20 rounded-full bg-gradient-to-br from-purple-600/20 to-indigo-600/20 border border-purple-500/30 mb-5 animate-float">
            <BookOpen className="w-10 h-10 text-purple-300" />
          </div>
          <h3 className="text-xl font-black text-white mb-2">لا توجد مواد دراسية في هذه الفئة بعد</h3>
          <p className="text-slate-400 text-sm max-w-md mx-auto mb-6">
            ابدأ بإضافة تسجيلات الألحان، شروحات الطقس، أو ملاحظات الكتاب المقدس ليستفيد منها الشمامسة.
          </p>
          {isAdminOrAssistant && (
            <button
              onClick={openCreateModal}
              className="btn-glow btn-gold inline-flex items-center gap-2"
            >
              <Plus className="w-5 h-5" />
              <span>إضافة أول مادة دراسية</span>
            </button>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
          {filteredMaterials.map((item, idx) => {
            const meta = SUBJECTS_METADATA[item.subject] || SUBJECTS_METADATA.hymns;
            const SubjectIcon = meta.icon;
            const chorusObj = choruses.find(c => c.id === item.groupId);
            const isCurrent = currentPlayingId === item.id;
            const expanded = expandedIds.has(item.id);
            const staggerClass = `stagger-${Math.min(idx + 1, 6)}`;

            return (
              <article
                key={item.id}
                className={clsx(
                  'card-premium p-5 flex flex-col animate-fade-in-up',
                  staggerClass
                )}
              >
                {/* Top row: subject badge + chorus badge */}
                <div className="flex items-start justify-between gap-2 mb-3">
                  <div className={clsx('inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-bold border', meta.badge)}>
                    <SubjectIcon className="w-3.5 h-3.5" />
                    <span>{meta.name}</span>
                  </div>
                  <span className="text-[11px] font-bold px-2.5 py-1 rounded-full bg-white/5 text-slate-300 border border-white/10">
                    {item.groupId === 'all' ? 'عام لكل الخوارس' : (chorusObj?.name || 'خورس')}
                  </span>
                </div>

                {/* Title */}
                <h3 className="font-black text-lg text-white leading-snug mb-1">
                  {item.title}
                </h3>

                {/* Description (truncated 2 lines) */}
                {item.description && (
                  <p className="text-sm text-slate-300/80 line-clamp-2 leading-relaxed mb-3">
                    {item.description}
                  </p>
                )}

                {/* Target stage badge */}
                {item.targetStage && (
                  <div className="mb-3">
                    <span className="badge-gold text-[10px]">
                      <Sparkles className="w-3 h-3" />
                      <span>{item.targetStage}</span>
                    </span>
                  </div>
                )}

                {/* Media type icons */}
                {(item.audioUrl || item.videoUrl || item.attachmentUrl || item.content) && (
                  <div className="flex items-center gap-1.5 mb-3 flex-wrap">
                    {item.audioUrl && (
                      <span className={clsx('inline-flex items-center justify-center w-7 h-7 rounded-lg border', subjectIconClasses[meta.color] || subjectIconClasses.purple)} title="تسجيل صوتي">
                        <Volume2 className="w-3.5 h-3.5" />
                      </span>
                    )}
                    {item.videoUrl && (
                      <span className="inline-flex items-center justify-center w-7 h-7 rounded-lg bg-rose-500/15 text-rose-300 border border-rose-500/30" title="فيديو">
                        <Video className="w-3.5 h-3.5" />
                      </span>
                    )}
                    {item.attachmentUrl && (
                      <span className="inline-flex items-center justify-center w-7 h-7 rounded-lg bg-sky-500/15 text-sky-300 border border-sky-500/30" title="ملف مرفق">
                        <FileText className="w-3.5 h-3.5" />
                      </span>
                    )}
                    {item.content && (
                      <span className="inline-flex items-center justify-center w-7 h-7 rounded-lg bg-amber-500/15 text-amber-300 border border-amber-500/30" title="ملاحظات نصية">
                        <BookOpen className="w-3.5 h-3.5" />
                      </span>
                    )}
                  </div>
                )}

                {/* Inline audio player */}
                {item.audioUrl && (
                  <div className="rounded-2xl bg-white/5 border border-white/10 p-3 mb-3">
                    <div className="flex items-center gap-3 mb-2">
                      <button
                        onClick={() => handleToggleAudio(item)}
                        className={clsx(
                          'shrink-0 w-11 h-11 rounded-xl flex items-center justify-center transition-all active:scale-95 shadow-md',
                          isCurrent && isPlaying
                            ? 'bg-gradient-to-br from-emerald-500 to-teal-600 text-white shadow-emerald-500/40 animate-pulse-glow'
                            : 'bg-gradient-to-br from-purple-600 to-indigo-700 text-white shadow-purple-500/30'
                        )}
                        aria-label={isCurrent && isPlaying ? 'إيقاف' : 'تشغيل'}
                      >
                        {isCurrent && isPlaying
                          ? <Pause className="w-5 h-5" />
                          : <Play className="w-5 h-5 mr-0.5" />}
                      </button>
                      <div className="flex-1 min-w-0">
                        <div className="text-xs font-bold text-white truncate">
                          {isCurrent ? 'جاري التشغيل' : 'تسجيل صوتي'}
                        </div>
                        <div className="text-[10px] text-slate-400">
                          {isCurrent
                            ? `${formatTime(progress)} / ${formatTime(duration)}`
                            : 'اضغط للتشغيل'}
                        </div>
                      </div>
                      <a
                        href={item.audioUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="shrink-0 w-8 h-8 inline-flex items-center justify-center rounded-lg text-slate-300 hover:text-white hover:bg-white/10 transition-colors"
                        title="تحميل المقطع الصوتي"
                      >
                        <Download className="w-4 h-4" />
                      </a>
                    </div>

                    {/* Progress bar — only shown for the active material */}
                    {isCurrent && (
                      <div className="flex items-center gap-2 mt-1">
                        <span className="text-[10px] text-slate-400 tabular-nums">{formatTime(progress)}</span>
                        <input
                          type="range"
                          min={0}
                          max={duration || 0}
                          step={0.1}
                          value={progress}
                          onChange={handleSeek}
                          className="flex-1 h-1.5 accent-purple-500 cursor-pointer"
                          aria-label="شريط التقدم"
                        />
                        <span className="text-[10px] text-slate-400 tabular-nums">{formatTime(duration)}</span>
                      </div>
                    )}
                  </div>
                )}

                {/* Expandable content (notes / lyrics) */}
                {item.content && (
                  <div className="rounded-xl bg-white/5 border border-white/10 p-3 mb-3">
                    <button
                      onClick={() => toggleExpanded(item.id)}
                      className="w-full flex items-center justify-between text-xs font-bold text-amber-300 hover:text-amber-200"
                    >
                      <span className="inline-flex items-center gap-1.5">
                        <BookOpen className="w-3.5 h-3.5" />
                        عرض الملاحظات
                      </span>
                      <span className="text-[10px] text-slate-400">{expanded ? 'إخفاء' : 'إظهار'}</span>
                    </button>
                    {expanded && (
                      <pre className="mt-2 text-xs text-slate-200 whitespace-pre-wrap font-sans leading-relaxed max-h-48 overflow-y-auto no-scrollbar animate-fade-in">
                        {item.content}
                      </pre>
                    )}
                  </div>
                )}

                {/* Action buttons */}
                <div className="mt-auto pt-3 border-t border-white/10 flex flex-wrap items-center gap-2">
                  {item.attachmentUrl && (
                    <a
                      href={item.attachmentUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-sky-500/15 hover:bg-sky-500/25 text-sky-200 text-xs font-bold transition-colors border border-sky-500/30"
                    >
                      <Download className="w-3.5 h-3.5" />
                      <span>تحميل الملف</span>
                    </a>
                  )}
                  {item.videoUrl && (
                    <a
                      href={item.videoUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-200 text-xs font-bold transition-colors border border-rose-500/30"
                    >
                      <Video className="w-3.5 h-3.5" />
                      <span>مشاهدة الفيديو</span>
                      <ExternalLink className="w-3 h-3 opacity-70" />
                    </a>
                  )}
                </div>

                {/* Footer: creator + admin actions */}
                <div className="pt-3 mt-2 border-t border-white/10 flex items-center justify-between text-[11px] text-slate-400">
                  <span className="truncate">بواسطة: {item.createdByName || 'الخادم'}</span>
                  {isAdminOrAssistant && (
                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        onClick={() => openEditModal(item)}
                        className="p-1.5 text-sky-300 hover:bg-sky-500/15 rounded-lg transition-colors"
                        aria-label="تعديل"
                        title="تعديل"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
                      <button
                        onClick={() => handleDelete(item.id, item.title)}
                        className="p-1.5 text-rose-300 hover:bg-rose-500/15 rounded-lg transition-colors"
                        aria-label="حذف"
                        title="حذف"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}

      {/* ---------- Floating "إضافة مادة" button for admins ---------- */}
      {isAdminOrAssistant && (
        <button
          onClick={openCreateModal}
          className="btn-glow btn-gold fixed bottom-6 left-6 z-40 rounded-full w-14 h-14 md:w-auto md:h-auto md:px-6 md:py-3.5 inline-flex items-center justify-center gap-2 shadow-2xl animate-pulse-glow"
          aria-label="إضافة مادة دراسية"
        >
          <Plus className="w-6 h-6" />
          <span className="hidden md:inline">إضافة مادة</span>
        </button>
      )}

      {/* ---------- Add/Edit modal ---------- */}
      {showAddModal && (
        <div
          className="fixed inset-0 z-50 glass flex items-center justify-center p-4 animate-fade-in"
          onClick={closeModal}
        >
          <div
            className="card-premium w-full max-w-2xl max-h-[90vh] overflow-y-auto no-scrollbar p-6 animate-scale-in"
            onClick={e => e.stopPropagation()}
          >
            {/* Modal header */}
            <div className="flex items-center justify-between mb-5 pb-3 border-b border-white/10">
              <div className="flex items-center gap-3">
                <div className="w-10 h-10 rounded-xl bg-gradient-to-br from-amber-500/20 to-purple-600/20 border border-amber-500/30 inline-flex items-center justify-center">
                  <Sparkles className="w-5 h-5 text-amber-300" />
                </div>
                <h3 className="text-lg font-black text-white">
                  {editingItem ? 'تعديل المادة الدراسية' : 'إضافة مادة دراسية جديدة'}
                </h3>
              </div>
              <button
                onClick={closeModal}
                className="w-9 h-9 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 transition-colors inline-flex items-center justify-center"
                aria-label="إغلاق"
              >
                <X className="w-5 h-5" />
              </button>
            </div>

            <form onSubmit={handleSave} className="space-y-4">
              {/* Title */}
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">
                  عنوان المادة <span className="text-rose-400">*</span>
                </label>
                <input
                  type="text"
                  required
                  placeholder="مثال: لحن إبؤورو، مرد الإنجيل، طقس دورة البخور…"
                  value={formData.title}
                  onChange={e => setFormData({ ...formData, title: e.target.value })}
                  className="input-premium"
                />
              </div>

              {/* Subject + Group */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">التصنيف</label>
                  <select
                    value={formData.subject}
                    onChange={e => setFormData({ ...formData, subject: e.target.value as StudySubject })}
                    className="input-premium"
                  >
                    {SUBJECT_KEYS.map(key => (
                      <option key={key} value={key}>{SUBJECTS_METADATA[key].name}</option>
                    ))}
                  </select>
                </div>
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">الخورس المستهدف</label>
                  <select
                    value={formData.groupId}
                    onChange={e => setFormData({ ...formData, groupId: e.target.value })}
                    className="input-premium"
                  >
                    <option value="all">عام لكل الخوارس</option>
                    {choruses.map(c => (
                      <option key={c.id} value={c.id}>{c.name}</option>
                    ))}
                  </select>
                </div>
              </div>

              {/* Description */}
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">الوصف</label>
                <textarea
                  rows={2}
                  placeholder="وصف مختصر للمادة وملاحظات الحفظ…"
                  value={formData.description}
                  onChange={e => setFormData({ ...formData, description: e.target.value })}
                  className="input-premium resize-none"
                />
              </div>

              {/* Audio URL with preview button */}
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">
                  رابط التسجيل الصوتي (MP3)
                </label>
                <div className="flex gap-2">
                  <input
                    type="url"
                    placeholder="https://.../hymn.mp3"
                    value={formData.audioUrl}
                    onChange={e => setFormData({ ...formData, audioUrl: e.target.value })}
                    dir="ltr"
                    className="input-premium flex-1"
                  />
                  <button
                    type="button"
                    onClick={togglePreview}
                    className={clsx(
                      'shrink-0 px-4 rounded-lg font-bold text-sm inline-flex items-center gap-1.5 transition-all border',
                      isPreviewPlaying
                        ? 'bg-rose-500/15 text-rose-200 border-rose-500/30'
                        : 'bg-emerald-500/15 text-emerald-200 border-emerald-500/30 hover:bg-emerald-500/25'
                    )}
                  >
                    {isPreviewPlaying
                      ? <><Pause className="w-4 h-4" /><span>إيقاف</span></>
                      : <><Play className="w-4 h-4" /><span>معاينة</span></>}
                  </button>
                </div>
                <span className="text-[10px] text-slate-500 mt-1 block">
                  ضع رابطاً مباشراً للملف الصوتي ليُشغَّل داخل المشغّل المدمج.
                </span>
              </div>

              {/* Attachment + Video URLs */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">
                    رابط الملف المرفق (PDF)
                  </label>
                  <input
                    type="url"
                    placeholder="https://.../notes.pdf"
                    value={formData.attachmentUrl}
                    onChange={e => setFormData({ ...formData, attachmentUrl: e.target.value })}
                    dir="ltr"
                    className="input-premium"
                  />
                </div>
                <div>
                  <label className="block text-xs font-bold text-slate-300 mb-1.5">
                    رابط الفيديو (YouTube)
                  </label>
                  <input
                    type="url"
                    placeholder="https://youtube.com/…"
                    value={formData.videoUrl}
                    onChange={e => setFormData({ ...formData, videoUrl: e.target.value })}
                    dir="ltr"
                    className="input-premium"
                  />
                </div>
              </div>

              {/* Target stage */}
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">
                  المرحلة المستهدفة (اختياري)
                </label>
                <input
                  type="text"
                  placeholder="مثال: مرحلة الابتدائي، أو همه معينة…"
                  value={formData.targetStage}
                  onChange={e => setFormData({ ...formData, targetStage: e.target.value })}
                  className="input-premium"
                />
              </div>

              {/* Content textarea */}
              <div>
                <label className="block text-xs font-bold text-slate-300 mb-1.5">
                  نص الملاحظات / كلمات اللحن / الهزات
                </label>
                <textarea
                  rows={5}
                  placeholder="اكتب كلمات اللحن أو النص القبطي أو الهزات هنا ليقرأها الشماس مباشرة…"
                  value={formData.content}
                  onChange={e => setFormData({ ...formData, content: e.target.value })}
                  className="input-premium resize-none font-mono"
                />
              </div>

              {/* Footer actions */}
              <div className="flex items-center justify-end gap-3 pt-4 border-t border-white/10">
                <button
                  type="button"
                  onClick={closeModal}
                  className="px-5 py-2.5 rounded-xl text-slate-300 hover:bg-white/10 font-bold text-sm transition-colors"
                >
                  إلغاء
                </button>
                <button
                  type="submit"
                  disabled={saving}
                  className="btn-glow btn-gold inline-flex items-center gap-2 disabled:opacity-60"
                >
                  {saving
                    ? <LoaderCircle className="w-4 h-4 animate-spin" />
                    : <CircleCheckBig className="w-4 h-4" />}
                  <span>{editingItem ? 'حفظ التعديلات' : 'نشر المادة'}</span>
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};

export default StudyMaterials;
