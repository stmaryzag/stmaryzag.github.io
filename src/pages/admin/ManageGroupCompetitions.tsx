// ============================================================================
// ManageGroupCompetitions — Admin page for the Inter-Group (Inter-Khors)
// Competitions subsystem.
//
// Per the user requirement:
//   "يمكن عمل مسابقة جماعية بجانب المسابقة الخاصة بكل مجموعه (خورس) ولا
//    يتعارض الاثنان ولا يكون لهما علاقة ببعضهما"
//   ("A group competition can be created alongside the per-group competition;
//    the two must not conflict and must be unrelated to each other.")
//
// This competition is COMPLEMENTARY to each group's internal ranking (which is
// built from `points_log` per deacon). The inter-group competition aggregates
// each group's points across one or many groups within a date range.
//
// Visual theme: emerald / teal — intentionally distinct from the per-group
// ranking pages that use purple / indigo.
//
// Features:
//   1. List all competitions in cards (active + finalized).
//   2. Create new competition form (name, description, dates, participating
//      groups multi-select chips, scoring mode, included categories, active
//      toggle, optional category weights).
//   3. Live leaderboard per competition: rank each participating group by
//      aggregated score (computed client-side from `points_log` filtered by
//      date range + participatingGroupIds + activity category).
//   4. "تحديث النتيجة" (refresh score) — recomputes & writes a
//      `group_competition_participants` doc per group (id = `${compId}_${gid}`)
//      with the live score and lastUpdated timestamp.
//   5. "إنهاء المسابقة وتثبيت الترتيب" (finalize & lock rankings) — sets
//      active=false, finalizedAt, and snapshots finalizedRankings.
//   6. Delete competition (with confirmation).
//   7. Emerald / teal theme to visually distinguish from per-group ranking.
// ============================================================================

import React, { useState, useEffect, useMemo, useCallback, useRef } from 'react';
import {
  collection, onSnapshot, doc, setDoc, deleteDoc, getDocs, query, where,
  updateDoc, addDoc,
} from 'firebase/firestore';
import { db } from '../../lib/firebase';
import { useGroup } from '../../contexts/GroupContext';
import { useAuth } from '../../contexts/AuthContext';
import { Group, GroupCompetition } from '../../types';
import {
  Trophy, Plus, Trash2, Loader2, RefreshCw, Lock, X, Calendar,
  Users, Layers, Sparkles, Crown, Medal, Scale, Info,
} from 'lucide-react';
import clsx from 'clsx';

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------
type CategoryId = 'liturgy' | 'confession' | 'hymns' | 'service' | 'other';

const CATEGORIES: Array<{ id: CategoryId; label: string }> = [
  { id: 'liturgy', label: 'قداس إلهي' },
  { id: 'confession', label: 'سر اعتراف' },
  { id: 'hymns', label: 'حصة ألحان' },
  { id: 'service', label: 'خدمة خورس' },
  { id: 'other', label: 'نشاط آخر' },
];

const CATEGORY_LABELS: Record<string, string> = Object.fromEntries(
  CATEGORIES.map((c) => [c.id, c.label]),
);

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------
interface RankedGroup {
  groupId: string;
  groupName: string;
  score: number;
  rank: number;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/** Tailwind classes for the rank badge (gold / silver / bronze / default). */
const rankBadgeClass = (rank: number): string => {
  if (rank === 1) return 'bg-amber-100 text-amber-700 border-amber-300';
  if (rank === 2) return 'bg-slate-200 text-slate-700 border-slate-400';
  if (rank === 3) return 'bg-orange-100 text-orange-700 border-orange-300';
  return 'bg-slate-50 text-slate-500 border-slate-200';
};

/**
 * Assign dense ranks to a list sorted descending by score. Ties share the
 * same rank; the next distinct score gets the count-based rank (not skipped).
 */
const assignDenseRanks = (rows: RankedGroup[]): RankedGroup[] => {
  let lastScore: number | null = null;
  let currentRank = 0;
  let count = 0;
  return rows.map((r) => {
    count += 1;
    if (lastScore === null || r.score !== lastScore) {
      currentRank = count;
      lastScore = r.score;
    }
    return { ...r, rank: currentRank };
  });
};

// ===========================================================================
// Component
// ===========================================================================
export const ManageGroupCompetitions = () => {
  const { activeGroupId } = useGroup();
  const { userData } = useAuth();

  // ---- Lists / subscriptions --------------------------------------------
  const [competitions, setCompetitions] = useState<GroupCompetition[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [activityTypes, setActivityTypes] = useState<
    Array<{ id: string; category?: string }>
  >([]);
  const [loading, setLoading] = useState(true);

  // ---- UI state ----------------------------------------------------------
  const [showForm, setShowForm] = useState(false);
  const [error, setError] = useState('');
  const [success, setSuccess] = useState('');

  // ---- Form state --------------------------------------------------------
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [startDate, setStartDate] = useState('');
  const [endDate, setEndDate] = useState('');
  const [participatingGroupIds, setParticipatingGroupIds] = useState<string[]>([]);
  const [scoringMode, setScoringMode] = useState<'sum' | 'average_per_deacon'>(
    'sum',
  );
  const [includedCategories, setIncludedCategories] = useState<string[]>([]);
  const [active, setActive] = useState(true);
  const [categoryWeights, setCategoryWeights] = useState<Record<string, number>>(
    {},
  );
  const [saving, setSaving] = useState(false);

  // ---- Live leaderboard state -------------------------------------------
  // Keyed by competition id → ranked rows. For finalized competitions we
  // fall back to `finalizedRankings` snapshot stored on the doc.
  const [liveScores, setLiveScores] = useState<Record<string, RankedGroup[]>>({});
  const [scoresLoading, setScoresLoading] = useState<Record<string, boolean>>({});
  const [actionLoading, setActionLoading] = useState<Record<string, boolean>>({});

  // ---- Refs / caches -----------------------------------------------------
  // Cache deacon counts per group so we don't re-query Firestore on every
  // recomputation of `average_per_deacon` competitions.
  const deaconCountsRef = useRef<Record<string, number>>({});

  // =======================================================================
  // Subscriptions
  // =======================================================================
  useEffect(() => {
    const unsubComps = onSnapshot(
      collection(db, 'group_competitions'),
      (snap) => {
        const list = snap.docs.map(
          (d) => ({ id: d.id, ...(d.data() as any) }) as GroupCompetition,
        );
        // Sort: active first, then by createdAt desc.
        list.sort((a, b) => {
          if (a.active !== b.active) return a.active ? -1 : 1;
          return (b.createdAt || '').localeCompare(a.createdAt || '');
        });
        setCompetitions(list);
        setLoading(false);
      },
      (err) => {
        console.error('Failed to subscribe to group_competitions', err);
        setLoading(false);
      },
    );

    const unsubGroups = onSnapshot(collection(db, 'groups'), (snap) => {
      const list = snap.docs.map(
        (d) => ({ id: d.id, ...(d.data() as any) }) as Group,
      );
      list.sort((a, b) => (a.name || '').localeCompare(b.name || ''));
      setGroups(list);
    });

    const unsubActs = onSnapshot(collection(db, 'activity_types'), (snap) => {
      setActivityTypes(
        snap.docs.map((d) => ({ id: d.id, ...(d.data() as any) })),
      );
    });

    return () => {
      unsubComps();
      unsubGroups();
      unsubActs();
    };
  }, []);

  // =======================================================================
  // Derived maps
  // =======================================================================
  const groupsMap = useMemo(() => {
    const m: Record<string, Group> = {};
    groups.forEach((g) => {
      m[g.id] = g;
    });
    return m;
  }, [groups]);

  /** Map of `activityTypeId → category` (liturgy / confession / hymns / ...). */
  const activityCategoryMap = useMemo(() => {
    const m: Record<string, string> = {};
    activityTypes.forEach((a) => {
      if (a.id && a.category) m[a.id] = a.category;
    });
    return m;
  }, [activityTypes]);

  // =======================================================================
  // Form helpers
  // =======================================================================
  const toggleGroup = (gid: string) => {
    setParticipatingGroupIds((prev) =>
      prev.includes(gid) ? prev.filter((x) => x !== gid) : [...prev, gid],
    );
  };

  const toggleCategory = (cat: string) => {
    setIncludedCategories((prev) =>
      prev.includes(cat) ? prev.filter((x) => x !== cat) : [...prev, cat],
    );
  };

  const resetForm = () => {
    setName('');
    setDescription('');
    setStartDate('');
    setEndDate('');
    setParticipatingGroupIds([]);
    setScoringMode('sum');
    setIncludedCategories([]);
    setActive(true);
    setCategoryWeights({});
  };

  // =======================================================================
  // Create competition
  // =======================================================================
  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setSuccess('');

    if (!name.trim() || !startDate || !endDate) {
      setError('الاسم وتاريخ البداية والنهاية مطلوبة.');
      return;
    }
    if (new Date(endDate) < new Date(startDate)) {
      setError('تاريخ النهاية يجب أن يكون بعد تاريخ البداية.');
      return;
    }

    setSaving(true);
    try {
      const payload: Omit<GroupCompetition, 'id'> = {
        name: name.trim(),
        description: description.trim(),
        startDate,
        endDate,
        participatingGroupIds:
          participatingGroupIds.length > 0
            ? participatingGroupIds
            : groups.map((g) => g.id),
        scoringMode,
        includedCategories:
          includedCategories.length > 0 ? includedCategories : undefined,
        active,
        createdAt: new Date().toISOString(),
        createdBy: userData?.id,
        categoryWeights:
          Object.keys(categoryWeights).length > 0
            ? categoryWeights
            : undefined,
      };

      await addDoc(collection(db, 'group_competitions'), payload as any);

      setSuccess('تم إنشاء المسابقة بنجاح ✅');
      resetForm();
      setShowForm(false);
      setTimeout(() => setSuccess(''), 3500);
    } catch (err: any) {
      console.error(err);
      setError('فشل إنشاء المسابقة: ' + (err?.message || 'خطأ غير معروف'));
    } finally {
      setSaving(false);
    }
  };

  // =======================================================================
  // Score computation
  // =======================================================================

  /** Returns the cached deacon count for a group, or fetches it on demand. */
  const getDeaconCount = useCallback(async (groupId: string): Promise<number> => {
    if (deaconCountsRef.current[groupId] !== undefined) {
      return deaconCountsRef.current[groupId];
    }
    try {
      const snap = await getDocs(
        query(
          collection(db, 'users'),
          where('role', '==', 'deacon'),
          where('groupId', '==', groupId),
        ),
      );
      const count = snap.size;
      deaconCountsRef.current[groupId] = count;
      return count;
    } catch (err) {
      console.warn('Failed to fetch deacon count for', groupId, err);
      return 0;
    }
  }, []);

  /**
   * Compute the live leaderboard for a competition by reading `points_log`
   * documents within [startDate, endDate] (inclusive of full end day), then
   * filtering client-side by participatingGroupIds and (optionally) by
   * activity category. Returns a sorted, dense-ranked list.
   */
  const computeLeaderboard = useCallback(
    async (comp: GroupCompetition): Promise<RankedGroup[]> => {
      if (!comp.id) return [];

      const endDateInclusive = `${comp.endDate}T23:59:59`;
      const q = query(
        collection(db, 'points_log'),
        where('date', '>=', comp.startDate),
        where('date', '<=', endDateInclusive),
      );
      const snap = await getDocs(q);

      const participatingGroupIds: string[] =
        comp.participatingGroupIds && comp.participatingGroupIds.length > 0
          ? comp.participatingGroupIds
          : groups.map((g) => g.id);
      const participatingSet = new Set<string>(participatingGroupIds);

      const includedCats: Set<string> | null =
        comp.includedCategories && comp.includedCategories.length > 0
          ? new Set<string>(comp.includedCategories)
          : null;
      const weights: Record<string, number> = comp.categoryWeights || {};

      // Sum points per group (after applying optional category weight).
      const sums: Record<string, number> = {};
      snap.forEach((docSnap) => {
        const data = docSnap.data() as any;
        const gid = data.groupId;
        if (!gid || !participatingSet.has(gid)) return;

        // Category filter (only if includedCategories is specified).
        let cat: string | undefined;
        if (includedCats && data.activityTypeId) {
          cat = activityCategoryMap[data.activityTypeId];
          if (!cat || !includedCats.has(cat)) return;
        } else if (includedCats && !data.activityTypeId) {
          // No activity type → can't categorise → skip when filtering.
          return;
        }

        let pts = Number(data.points) || 0;
        if (cat && weights[cat] !== undefined) {
          pts = pts * Number(weights[cat]);
        }
        sums[gid] = (sums[gid] || 0) + pts;
      });

      // Build ranked rows (one per participating group).
      const rows: RankedGroup[] = [];
      for (const gid of participatingSet) {
        const groupName = groupsMap[gid]?.name || 'خورس';
        let score = sums[gid] || 0;
        if (comp.scoringMode === 'average_per_deacon') {
          const count = await getDeaconCount(gid);
          score = count > 0 ? score / count : 0;
        }
        rows.push({
          groupId: gid,
          groupName,
          score: Math.round(score * 100) / 100,
          rank: 0,
        });
      }

      // Sort descending by score, then assign dense ranks.
      rows.sort((a, b) => b.score - a.score);
      return assignDenseRanks(rows);
    },
    [groups, groupsMap, activityCategoryMap, getDeaconCount],
  );

  // =======================================================================
  // Refresh score action — recompute + persist participant docs
  // =======================================================================
  const refreshScore = async (comp: GroupCompetition) => {
    if (!comp.id) return;
    setScoresLoading((prev) => ({ ...prev, [comp.id!]: true }));
    setActionLoading((prev) => ({ ...prev, [`refresh_${comp.id}`]: true }));
    try {
      const rankings = await computeLeaderboard(comp);
      setLiveScores((prev) => ({ ...prev, [comp.id!]: rankings }));

      const lastUpdated = new Date().toISOString();
      await Promise.all(
        rankings.map((r) =>
          setDoc(
            doc(db, 'group_competition_participants', `${comp.id}_${r.groupId}`),
            {
              competitionId: comp.id,
              groupId: r.groupId,
              score: r.score,
              lastUpdated,
            },
            { merge: true },
          ),
        ),
      );

      setSuccess(`تم تحديث نتائج مسابقة "${comp.name}" بنجاح ✅`);
      setTimeout(() => setSuccess(''), 3500);
    } catch (err: any) {
      console.error(err);
      setError('فشل تحديث النتيجة: ' + (err?.message || ''));
    } finally {
      setScoresLoading((prev) => ({ ...prev, [comp.id!]: false }));
      setActionLoading((prev) => ({ ...prev, [`refresh_${comp.id}`]: false }));
    }
  };

  // =======================================================================
  // Finalize competition — lock rankings
  // =======================================================================
  const finalizeCompetition = async (comp: GroupCompetition) => {
    if (!comp.id) return;
    if (
      !window.confirm(
        `سيتم إنهاء مسابقة "${comp.name}" وتثبيت الترتيب النهائي. لا يمكن التراجع عن هذه العملية بسهولة. هل أنت متأكد؟`,
      )
    ) {
      return;
    }
    setScoresLoading((prev) => ({ ...prev, [comp.id!]: true }));
    setActionLoading((prev) => ({ ...prev, [`finalize_${comp.id}`]: true }));
    try {
      const rankings = await computeLeaderboard(comp);
      setLiveScores((prev) => ({ ...prev, [comp.id!]: rankings }));

      await updateDoc(doc(db, 'group_competitions', comp.id), {
        active: false,
        finalizedAt: new Date().toISOString(),
        finalizedRankings: rankings.map((r) => ({
          groupId: r.groupId,
          groupName: r.groupName,
          score: r.score,
          rank: r.rank,
        })),
      });

      setSuccess(`تم إنهاء مسابقة "${comp.name}" وتثبيت الترتيب ✅`);
      setTimeout(() => setSuccess(''), 3500);
    } catch (err: any) {
      console.error(err);
      setError('فشل إنهاء المسابقة: ' + (err?.message || ''));
    } finally {
      setScoresLoading((prev) => ({ ...prev, [comp.id!]: false }));
      setActionLoading((prev) => ({ ...prev, [`finalize_${comp.id}`]: false }));
    }
  };

  // =======================================================================
  // Delete competition
  // =======================================================================
  const handleDelete = async (comp: GroupCompetition) => {
    if (!comp.id) return;
    if (!window.confirm(`هل أنت متأكد من حذف مسابقة "${comp.name}"؟`)) return;
    setActionLoading((prev) => ({ ...prev, [`delete_${comp.id}`]: true }));
    try {
      // Best-effort: also delete associated participant docs.
      try {
        const participantSnaps = await getDocs(
          query(
            collection(db, 'group_competition_participants'),
            where('competitionId', '==', comp.id),
          ),
        );
        await Promise.all(
          participantSnaps.docs.map((d) => deleteDoc(d.ref)),
        );
      } catch (e) {
        // Non-fatal — competition doc deletion is the main thing.
        console.warn('Could not clean up participant docs', e);
      }

      await deleteDoc(doc(db, 'group_competitions', comp.id));

      setLiveScores((prev) => {
        const next = { ...prev };
        delete next[comp.id!];
        return next;
      });

      setSuccess('تم حذف المسابقة.');
      setTimeout(() => setSuccess(''), 3000);
    } catch (err: any) {
      console.error(err);
      setError('فشل حذف المسابقة: ' + (err?.message || ''));
    } finally {
      setActionLoading((prev) => ({ ...prev, [`delete_${comp.id}`]: false }));
    }
  };

  // =======================================================================
  // Auto-load live leaderboard for each active competition on mount.
  // =======================================================================
  useEffect(() => {
    competitions.forEach((comp) => {
      if (!comp.id) return;
      if (!comp.active) return; // finalized competitions use stored rankings.
      if (liveScores[comp.id] !== undefined) return; // already loaded.
      if (scoresLoading[comp.id]) return; // already loading.

      // Mark as loading, then fetch.
      setScoresLoading((prev) => ({ ...prev, [comp.id!]: true }));
      computeLeaderboard(comp)
        .then((rankings) => {
          setLiveScores((prev) => ({ ...prev, [comp.id!]: rankings }));
        })
        .catch((err) => {
          console.error('Auto-load leaderboard failed for', comp.id, err);
        })
        .finally(() => {
          setScoresLoading((prev) => ({ ...prev, [comp.id!]: false }));
        });
    });
    // We deliberately depend on competitions list + compute function only.
    // liveScores/scoresLoading are read but not in deps to avoid retriggering.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [competitions, computeLeaderboard]);

  // =======================================================================
  // Leaderboard renderer
  // =======================================================================
  const renderLeaderboard = (comp: GroupCompetition) => {
    if (!comp.id) return null;

    const rankings: RankedGroup[] = comp.active
      ? liveScores[comp.id] || []
      : (comp.finalizedRankings as RankedGroup[] | undefined) ||
        liveScores[comp.id] ||
        [];

    if (scoresLoading[comp.id]) {
      return (
        <div className="flex items-center justify-center gap-2 py-6 text-emerald-600">
          <Loader2 className="w-4 h-4 animate-spin" />
          <span className="text-xs font-bold">جاري احتساب الترتيب المباشر…</span>
        </div>
      );
    }

    if (rankings.length === 0) {
      return (
        <div className="text-center py-6 text-slate-400 text-xs">
          لا توجد نتائج بعد. اضغط «تحديث النتيجة» لاحتساب الترتيب المباشر.
        </div>
      );
    }

    const maxScore = Math.max(
      ...rankings.map((r) => Math.abs(r.score)),
      1,
    );

    return (
      <div className="space-y-2">
        {rankings.map((r) => {
          const pct =
            maxScore > 0
              ? Math.max(2, Math.min(100, (Math.abs(r.score) / maxScore) * 100))
              : 0;
          const isActiveGroup = r.groupId === activeGroupId;
          return (
            <div
              key={r.groupId}
              className={clsx(
                'flex items-center gap-3 p-2.5 rounded-xl border transition-colors',
                isActiveGroup
                  ? 'bg-emerald-50/70 border-emerald-200'
                  : 'bg-slate-50 border-slate-100',
              )}
            >
              <div
                className={clsx(
                  'w-7 h-7 flex items-center justify-center rounded-lg font-black text-xs border flex-shrink-0',
                  rankBadgeClass(r.rank),
                )}
              >
                {r.rank}
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center justify-between mb-1 gap-2">
                  <span className="text-xs font-bold text-slate-700 truncate flex items-center gap-1">
                    {r.rank === 1 && (
                      <Crown className="w-3.5 h-3.5 text-amber-500 flex-shrink-0" />
                    )}
                    {r.rank === 2 && (
                      <Medal className="w-3.5 h-3.5 text-slate-400 flex-shrink-0" />
                    )}
                    {r.rank === 3 && (
                      <Medal className="w-3.5 h-3.5 text-orange-400 flex-shrink-0" />
                    )}
                    <span className="truncate">{r.groupName}</span>
                    {isActiveGroup && (
                      <span className="text-[9px] bg-emerald-500 text-white px-1.5 py-0.5 rounded-full flex-shrink-0">
                        خورسك الحالي
                      </span>
                    )}
                  </span>
                  <span
                    className="text-xs font-black text-emerald-700 flex-shrink-0"
                    dir="ltr"
                  >
                    {r.score.toLocaleString('ar-EG')}
                  </span>
                </div>
                <div className="h-1.5 bg-slate-200 rounded-full overflow-hidden">
                  <div
                    className="h-full bg-gradient-to-l from-emerald-500 to-teal-500 rounded-full transition-all"
                    style={{ width: `${pct}%` }}
                  />
                </div>
              </div>
            </div>
          );
        })}
      </div>
    );
  };

  // =======================================================================
  // Render
  // =======================================================================
  return (
    <div className="space-y-6 max-w-7xl mx-auto">
      {/* Header banner — emerald/teal theme (distinct from per-group purple) */}
      <div className="bg-gradient-to-l from-emerald-700 via-teal-700 to-cyan-800 p-6 rounded-3xl shadow-md text-white">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="p-3 bg-white/15 backdrop-blur-md rounded-2xl border border-white/20">
              <Trophy className="w-7 h-7 text-emerald-50" />
            </div>
            <div>
              <span className="inline-block px-3 py-0.5 bg-emerald-500/30 text-emerald-100 text-xs font-bold rounded-full mb-1">
                مسابقات بين الخورسات • مستقلة عن ترتيب الخورس الواحد
              </span>
              <h2 className="text-xl md:text-2xl font-black">
                إدارة المسابقات الجماعية (بين الخورسات)
              </h2>
              <p className="text-xs text-emerald-100/85 mt-0.5">
                مسابقة جانبية لا تتعارض مع ترتيب الشمامسة داخل كل خورس — يتم
                احتساب نقاط كل خورس منفصلة عن المسابقة الداخلية.
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => {
              if (showForm) resetForm();
              setShowForm((s) => !s);
            }}
            className="px-4 py-2.5 bg-white text-emerald-800 rounded-xl text-xs font-bold flex items-center gap-2 shadow-sm hover:bg-emerald-50 transition-all"
          >
            {showForm ? <X className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
            {showForm ? 'إغلاق النموذج' : 'إنشاء مسابقة جديدة'}
          </button>
        </div>
      </div>

      {/* Inline notices */}
      {error && (
        <div className="p-3 bg-red-50 border border-red-200 text-red-700 rounded-2xl text-xs font-bold flex items-center gap-2">
          <Info className="w-4 h-4 shrink-0 text-red-500" />
          <span>{error}</span>
        </div>
      )}
      {success && (
        <div className="p-3 bg-emerald-50 border border-emerald-200 text-emerald-800 rounded-2xl text-xs font-bold flex items-center gap-2">
          <Info className="w-4 h-4 shrink-0 text-emerald-600" />
          <span>{success}</span>
        </div>
      )}

      {/* Create form (collapsible) */}
      {showForm && (
        <form
          onSubmit={handleCreate}
          className="bg-white p-6 rounded-3xl shadow-sm border border-emerald-100 space-y-5"
        >
          <div className="flex items-center gap-2 mb-2">
            <Sparkles className="w-4 h-4 text-emerald-600" />
            <h3 className="text-sm font-bold text-slate-800">
              بيانات المسابقة الجديدة
            </h3>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">
                اسم المسابقة *
              </label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="مثال: مسابقة أنبا كاراس الرمضانية"
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-emerald-500"
              />
            </div>
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">
                وصف مختصر
              </label>
              <input
                type="text"
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder="مثال: مسابقة شهرية تجمع كل الخورسات"
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-emerald-500"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">
                تاريخ البداية *
              </label>
              <input
                type="date"
                value={startDate}
                onChange={(e) => setStartDate(e.target.value)}
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-emerald-500"
              />
            </div>
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">
                تاريخ النهاية *
              </label>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs focus:outline-none focus:border-emerald-500"
              />
            </div>
          </div>

          {/* Participating groups chips */}
          <div>
            <label className="block text-xs font-bold text-slate-700 mb-1">
              الخورسات المشاركة
              <span className="text-slate-400 font-normal">
                {' '}
                (فارغ = كل الخورسات)
              </span>
            </label>
            <div className="flex flex-wrap gap-2 p-3 bg-slate-50 border border-slate-200 rounded-xl">
              {groups.map((g) => {
                const selected = participatingGroupIds.includes(g.id);
                const isActive = g.id === activeGroupId;
                return (
                  <button
                    type="button"
                    key={g.id}
                    onClick={() => toggleGroup(g.id)}
                    className={clsx(
                      'px-3 py-1.5 rounded-full text-xs font-bold border transition-all flex items-center gap-1',
                      selected
                        ? 'bg-emerald-500 text-white border-emerald-500 shadow-sm'
                        : 'bg-white text-slate-600 border-slate-200 hover:border-emerald-400',
                    )}
                  >
                    {g.icon && <span>{g.icon}</span>}
                    {g.name}
                    {isActive && !selected && (
                      <span className="text-[9px] text-emerald-600">★</span>
                    )}
                  </button>
                );
              })}
              {groups.length === 0 && (
                <span className="text-xs text-slate-400">
                  لا توجد خورسات مسجلة بعد.
                </span>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-bold text-slate-700 mb-1">
                نظام الاحتساب
              </label>
              <select
                value={scoringMode}
                onChange={(e) =>
                  setScoringMode(e.target.value as 'sum' | 'average_per_deacon')
                }
                className="w-full px-4 py-2.5 bg-slate-50 border border-slate-200 rounded-xl text-xs font-bold text-slate-700 focus:outline-none focus:border-emerald-500"
              >
                <option value="sum">مجموع النقاط الكلي</option>
                <option value="average_per_deacon">
                  متوسط النقاط لكل شماس
                </option>
              </select>
            </div>
            <div className="flex items-end">
              <div className="w-full bg-slate-50 border border-slate-200 rounded-xl p-3 flex items-center justify-between">
                <div>
                  <p className="text-xs font-bold text-slate-700">
                    المسابقة نشطة؟
                  </p>
                  <p className="text-[10px] text-slate-500">
                    عند الإيقاف يتم تثبيت الترتيب النهائي.
                  </p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={active}
                    onChange={() => setActive((a) => !a)}
                    className="sr-only peer"
                  />
                  <div className="w-11 h-6 bg-slate-200 peer-focus:outline-none rounded-full peer peer-checked:after:-translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:right-[2px] after:bg-white after:border-gray-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
                </label>
              </div>
            </div>
          </div>

          {/* Included categories chips */}
          <div>
            <label className="block text-xs font-bold text-slate-700 mb-1">
              التصنيفات المُحتسبة
              <span className="text-slate-400 font-normal">
                {' '}
                (فارغ = كل التصنيفات)
              </span>
            </label>
            <div className="flex flex-wrap gap-2">
              {CATEGORIES.map((c) => {
                const selected = includedCategories.includes(c.id);
                return (
                  <button
                    type="button"
                    key={c.id}
                    onClick={() => toggleCategory(c.id)}
                    className={clsx(
                      'px-3 py-1.5 rounded-full text-xs font-bold border transition-all',
                      selected
                        ? 'bg-teal-500 text-white border-teal-500 shadow-sm'
                        : 'bg-white text-slate-600 border-slate-200 hover:border-teal-400',
                    )}
                  >
                    {c.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Optional category weights */}
          <div>
            <label className="block text-xs font-bold text-slate-700 mb-1">
              أوزان التصنيفات (اختياري) — مضاعف للنقاط
            </label>
            <div className="grid grid-cols-2 md:grid-cols-5 gap-2">
              {CATEGORIES.map((c) => (
                <div
                  key={c.id}
                  className="bg-slate-50 border border-slate-200 rounded-xl p-2"
                >
                  <p className="text-[10px] text-slate-500 mb-1">{c.label}</p>
                  <input
                    type="number"
                    step="0.1"
                    min="0"
                    placeholder="1.0"
                    value={categoryWeights[c.id] ?? ''}
                    onChange={(e) => {
                      const v = e.target.value;
                      setCategoryWeights((prev) => {
                        const next = { ...prev };
                        if (v === '' || isNaN(Number(v))) {
                          delete next[c.id];
                        } else {
                          next[c.id] = parseFloat(v);
                        }
                        return next;
                      });
                    }}
                    className="w-full px-2 py-1.5 bg-white border border-slate-200 rounded-lg text-[11px] text-left focus:outline-none focus:border-emerald-500"
                    dir="ltr"
                  />
                </div>
              ))}
            </div>
          </div>

          {/* Actions */}
          <div className="flex flex-wrap gap-3 pt-2">
            <button
              type="submit"
              disabled={saving || !name.trim() || !startDate || !endDate}
              className="flex-1 min-w-[200px] bg-emerald-600 hover:bg-emerald-700 text-white px-6 py-3 rounded-2xl font-bold text-xs flex items-center justify-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed transition-colors shadow-sm"
            >
              {saving ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Plus className="w-4 h-4" />
              )}
              إنشاء المسابقة
            </button>
            <button
              type="button"
              onClick={() => {
                resetForm();
                setShowForm(false);
              }}
              className="px-6 py-3 bg-slate-100 hover:bg-slate-200 text-slate-700 rounded-2xl font-bold text-xs transition-colors"
            >
              إلغاء
            </button>
          </div>
        </form>
      )}

      {/* Competitions list */}
      {loading ? (
        <div className="text-center py-16">
          <Loader2 className="w-8 h-8 animate-spin text-emerald-500 mx-auto" />
          <p className="mt-2 text-xs text-slate-500 font-bold">
            جاري تحميل المسابقات...
          </p>
        </div>
      ) : competitions.length === 0 ? (
        <div className="bg-white rounded-3xl border border-slate-100 p-12 text-center">
          <Trophy className="w-12 h-12 text-slate-400 mx-auto mb-3" />
          <p className="text-sm text-slate-500 font-bold">
            لا توجد مسابقات جماعية بعد.
          </p>
          <p className="text-xs text-slate-400 mt-1">
            اضغط «إنشاء مسابقة جديدة» لإضافة أول مسابقة بين الخورسات.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          {competitions.map((comp) => {
            const participatingGroups =
              comp.participatingGroupIds && comp.participatingGroupIds.length > 0
                ? comp.participatingGroupIds
                : groups.map((g) => g.id);

            return (
              <div
                key={comp.id}
                className="bg-white rounded-3xl border border-emerald-100 shadow-sm overflow-hidden flex flex-col"
              >
                {/* Card header */}
                <div
                  className={clsx(
                    'p-5 border-b flex items-start justify-between gap-3',
                    comp.active
                      ? 'bg-gradient-to-l from-emerald-50 to-teal-50 border-emerald-100'
                      : 'bg-slate-50 border-slate-200',
                  )}
                >
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-2 mb-1 flex-wrap">
                      <h3 className="font-black text-slate-800 text-base break-words">
                        {comp.name}
                      </h3>
                      <span
                        className={clsx(
                          'px-2 py-0.5 rounded-full text-[10px] font-black border',
                          comp.active
                            ? 'bg-emerald-100 text-emerald-700 border-emerald-300'
                            : 'bg-slate-200 text-slate-600 border-slate-300',
                        )}
                      >
                        {comp.active ? 'نشطة' : 'منتهية'}
                      </span>
                    </div>
                    {comp.description && (
                      <p className="text-xs text-slate-600 mb-1 break-words">
                        {comp.description}
                      </p>
                    )}
                    <div className="flex items-center gap-3 text-[10px] text-slate-500 mt-1 flex-wrap">
                      <span className="flex items-center gap-1">
                        <Calendar className="w-3 h-3" />
                        <span dir="ltr">
                          {comp.startDate} ← {comp.endDate}
                        </span>
                      </span>
                      <span className="flex items-center gap-1">
                        <Scale className="w-3 h-3" />
                        {comp.scoringMode === 'sum'
                          ? 'مجموع كلي'
                          : 'متوسط لكل شماس'}
                      </span>
                    </div>
                  </div>
                  {comp.active ? (
                    <Trophy className="w-5 h-5 text-emerald-500 flex-shrink-0" />
                  ) : (
                    <Lock className="w-5 h-5 text-slate-400 flex-shrink-0" />
                  )}
                </div>

                {/* Participating groups chips */}
                <div className="px-5 pt-4">
                  <div className="flex items-center gap-1.5 mb-2 text-[10px] font-bold text-slate-500">
                    <Users className="w-3 h-3" />
                    الخورسات المشاركة ({participatingGroups.length})
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {participatingGroups.map((gid) => (
                      <span
                        key={gid}
                        className={clsx(
                          'px-2 py-0.5 text-[10px] font-bold rounded-full border',
                          gid === activeGroupId
                            ? 'bg-emerald-100 text-emerald-700 border-emerald-300'
                            : 'bg-teal-50 text-teal-700 border-teal-100',
                        )}
                      >
                        {groupsMap[gid]?.name || gid}
                        {gid === activeGroupId && ' ★'}
                      </span>
                    ))}
                  </div>
                  {comp.includedCategories &&
                    comp.includedCategories.length > 0 && (
                      <div className="mt-2 flex items-center gap-1.5 text-[10px] text-slate-500 flex-wrap">
                        <Layers className="w-3 h-3" />
                        التصنيفات:
                        <div className="flex flex-wrap gap-1">
                          {comp.includedCategories.map((c) => (
                            <span
                              key={c}
                              className="px-1.5 py-0.5 bg-slate-100 text-slate-600 rounded"
                            >
                              {CATEGORY_LABELS[c] || c}
                            </span>
                          ))}
                        </div>
                      </div>
                    )}
                  {comp.categoryWeights &&
                    Object.keys(comp.categoryWeights).length > 0 && (
                      <div className="mt-2 flex items-center gap-1.5 text-[10px] text-slate-500 flex-wrap">
                        <Scale className="w-3 h-3" />
                        الأوزان:
                        {Object.entries(comp.categoryWeights).map(([k, v]) => (
                          <span
                            key={k}
                            className="px-1.5 py-0.5 bg-amber-50 text-amber-700 rounded border border-amber-200"
                          >
                            {CATEGORY_LABELS[k] || k}: ×{v}
                          </span>
                        ))}
                      </div>
                    )}
                </div>

                {/* Leaderboard */}
                <div className="p-5 flex-1">
                  <div className="flex items-center justify-between mb-3 flex-wrap gap-2">
                    <h4 className="text-xs font-bold text-slate-700 flex items-center gap-1">
                      <Crown className="w-3.5 h-3.5 text-amber-500" />
                      {comp.active ? 'الترتيب المباشر' : 'الترتيب النهائي'}
                    </h4>
                    {comp.finalizedAt && (
                      <span className="text-[10px] text-slate-400" dir="ltr">
                        أُنهيت: {new Date(comp.finalizedAt).toLocaleDateString('ar-EG')}
                      </span>
                    )}
                  </div>
                  {renderLeaderboard(comp)}
                </div>

                {/* Actions */}
                <div className="px-5 py-4 border-t border-slate-100 bg-slate-50/50 flex flex-wrap items-center gap-2">
                  {comp.active && (
                    <>
                      <button
                        type="button"
                        onClick={() => refreshScore(comp)}
                        disabled={
                          actionLoading[`refresh_${comp.id}`] ||
                          scoresLoading[comp.id]
                        }
                        className="flex items-center gap-1.5 px-3 py-2 bg-emerald-50 hover:bg-emerald-100 text-emerald-700 border border-emerald-200 rounded-xl text-xs font-bold transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                      >
                        {actionLoading[`refresh_${comp.id}`] ||
                        scoresLoading[comp.id] ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <RefreshCw className="w-3.5 h-3.5" />
                        )}
                        تحديث النتيجة
                      </button>
                      <button
                        type="button"
                        onClick={() => finalizeCompetition(comp)}
                        disabled={actionLoading[`finalize_${comp.id}`]}
                        className="flex items-center gap-1.5 px-3 py-2 bg-amber-50 hover:bg-amber-100 text-amber-700 border border-amber-200 rounded-xl text-xs font-bold transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                      >
                        {actionLoading[`finalize_${comp.id}`] ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <Lock className="w-3.5 h-3.5" />
                        )}
                        إنهاء وتثبيت الترتيب
                      </button>
                    </>
                  )}
                  <button
                    type="button"
                    onClick={() => handleDelete(comp)}
                    disabled={actionLoading[`delete_${comp.id}`]}
                    className="flex items-center gap-1.5 px-3 py-2 bg-red-50 hover:bg-red-100 text-red-700 border border-red-200 rounded-xl text-xs font-bold transition-colors disabled:opacity-50 disabled:cursor-not-allowed mr-auto"
                  >
                    {actionLoading[`delete_${comp.id}`] ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <Trash2 className="w-3.5 h-3.5" />
                    )}
                    حذف
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
