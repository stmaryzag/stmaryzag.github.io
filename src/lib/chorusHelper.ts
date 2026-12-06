// ============================================================================
// ChorusGroup helpers — defaults, bootstrap, and conversions.
// Default choruses requested by the user (updated 2/12/2026):
//   الخورس الحادي عشر (11), الخورس الثاني عشر (12), الخورس الثالث عشر (13).
// The same three choruses are seeded into BOTH collections with identical ids:
//   - `chorus_groups` — oppo features (ChorusAdminDashboard, StudyMaterials,
//     Quizzes …)
//   - `groups`        — foundation pages (GroupSwitcher, ManageUsers,
//     ManageLevels, ManageActivities, HallOfFame, Competitions …)
// ============================================================================

import { collection, doc, getDocs, setDoc, query, orderBy, where, deleteDoc } from 'firebase/firestore';
import { db } from './firebase';
import { ChorusGroup } from '../types';

/** The choruses the church actually uses — exactly these three. */
export const DEFAULT_CHORUS_GROUPS: Omit<ChorusGroup, 'createdAt'>[] = [
  {
    id: 'chorus_11', name: 'الخورس الحادي عشر', code: 'chorus_11', order: 11,
    description: 'خورس الحادي عشر — خدمة القداسات والألحان والتسبحة',
    active: true, color: '#3B82F6', icon: '🕊️',
    settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true },
  },
  {
    id: 'chorus_12', name: 'الخورس الثاني عشر', code: 'chorus_12', order: 12,
    description: 'خورس الثاني عشر — خدمة القداسات والألحان والتسبحة',
    active: true, color: '#8B5CF6', icon: '⛪',
    settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true },
  },
  {
    id: 'chorus_13', name: 'الخورس الثالث عشر', code: 'chorus_13', order: 13,
    description: 'خورس الثالث عشر — خدمة القداسات والألحان والتسبحة',
    active: true, color: '#EC4899', icon: '🎵',
    settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true },
  },
];

/** Old defaults (خورس 9-14) that are no longer wanted. Removed automatically
 *  ONLY when no user is assigned to them — data is never destroyed. */
export const DEPRECATED_DEFAULT_CHORUS_IDS = ['chorus_9', 'chorus_10', 'chorus_14'];

/** True when no user document references this groupId (safe to remove). */
const isGroupUnused = async (groupId: string): Promise<boolean> => {
  try {
    const usersSnap = await getDocs(query(collection(db, 'users'), where('groupId', '==', groupId)));
    return usersSnap.empty;
  } catch {
    // If the check itself fails, treat the group as used (safe default).
    return false;
  }
};

/**
 * Initialize the three default choruses (11 / 12 / 13) in Firestore.
 * Idempotent and migration-aware:
 *   1. Creates any missing default chorus in `chorus_groups`.
 *   2. Mirrors the same docs into the `groups` collection (same ids) so the
 *      foundation pages (switcher, users, levels, activities…) see them.
 *   3. Removes the deprecated defaults (chorus_9 / 10 / 14) from BOTH
 *      collections — but only when no user is assigned to them.
 * Returns the final chorus list from `chorus_groups`.
 */
export const initDefaultChoruses = async (): Promise<ChorusGroup[]> => {
  const now = new Date().toISOString();

  // Read-first: even callers without write permission (regular deacons on
  // StudyMaterials / Quizzes pages) still get the REAL chorus list.
  const readChoruses = async (): Promise<ChorusGroup[] | null> => {
    try {
      const q = query(collection(db, 'chorus_groups'), orderBy('order', 'asc'));
      const snapshot = await getDocs(q);
      return snapshot.docs.map(d => ({ id: d.id, ...d.data() } as ChorusGroup));
    } catch {
      return null;
    }
  };

  try {
    // --- 1. upsert the three defaults into chorus_groups (merge keeps any
    //        adminIds / servantIds an admin may already have configured). ---
    for (const chorus of DEFAULT_CHORUS_GROUPS) {
      try {
        await setDoc(doc(db, 'chorus_groups', chorus.id), { ...chorus, createdAt: now }, { merge: true });
        // --- 2. mirror into `groups` with the SAME id so foundation pages
        //        (GroupSwitcher, ManageUsers, HallOfFame, …) resolve the name. ---
        await setDoc(doc(db, 'groups', chorus.id), { ...chorus, createdAt: now }, { merge: true });
      } catch { /* caller lacks write permission — read-only below */ }
    }

    // --- 3. cleanup deprecated defaults (only when unused by any user). ---
    for (const oldId of DEPRECATED_DEFAULT_CHORUS_IDS) {
      try {
        if (await isGroupUnused(oldId)) {
          try { await deleteDoc(doc(db, 'chorus_groups', oldId)); } catch { /* permission or missing */ }
          try { await deleteDoc(doc(db, 'groups', oldId)); } catch { /* permission or missing */ }
        } else {
          console.warn(`initDefaultChoruses: khorus "${oldId}" still has members — kept as-is (assign its members elsewhere, then delete it from ManageGroups).`);
        }
      } catch { /* skip cleanup on failure */ }
    }

    const fresh = await readChoruses();
    return fresh ?? DEFAULT_CHORUS_GROUPS.map(c => ({ ...c, createdAt: new Date().toISOString() }));
  } catch (error) {
    console.warn('Error bootstrapping chorus groups:', error);
    const fallback = await readChoruses();
    return fallback ?? DEFAULT_CHORUS_GROUPS.map(c => ({ ...c, createdAt: new Date().toISOString() }));
  }
};

/** Maps a numeric chorus order to its color (used for dynamic theming). */
export const getChorusColor = (order?: number): string => {
  const colors = ['#3B82F6', '#8B5CF6', '#EC4899', '#F59E0B', '#10B981', '#06B6D4'];
  if (typeof order !== 'number') return colors[0];
  return colors[(order - 11) % colors.length] || colors[0];
};

/** Maps a numeric chorus order to its emoji icon. */
export const getChorusIcon = (order?: number): string => {
  const icons = ['🕊️', '⛪', '🎵', '🕯️', '📖', '✨'];
  if (typeof order !== 'number') return icons[0];
  return icons[(order - 11) % icons.length] || icons[0];
};
