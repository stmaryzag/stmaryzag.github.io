// ============================================================================
// Multi-Group helpers — single source of truth for "current group" lookups.
//
// Every Firestore query that lists group-scoped data MUST filter by
// `groupId`. This module provides:
//   - getActiveGroupId()       — read the current group id from localStorage
//   - setActiveGroupId(id)     — persist + dispatch change event
//   - useActiveGroupId()       — React hook that re-renders on change
//   - groupScopedQuery(ref,..) — builds a Firestore query with groupId filter
//   - ensureDefaultGroupExists() — bootstrap "main" group on first run
// ============================================================================

import { useEffect, useState } from 'react';
import {
  collection, query, where, doc, getDoc, getDocs, setDoc, onSnapshot,
  QueryConstraint, Unsubscribe
} from 'firebase/firestore';
import { db } from './firebase';
import { DEFAULT_GROUP_ID, Group, UserData } from '../types';
import { initDefaultChoruses } from './chorusHelper';

const STORAGE_KEY = 'deacons.activeGroupId';

/** Returns the active group id (defaults to DEFAULT_GROUP_ID). */
export const getActiveGroupId = (): string => {
  try {
    if (typeof localStorage !== 'undefined') {
      const v = localStorage.getItem(STORAGE_KEY);
      if (v && v.trim()) return v;
    }
  } catch { /* ignore */ }
  return DEFAULT_GROUP_ID;
};

/** Persists the active group id and notifies all subscribers. */
export const setActiveGroupId = (id: string) => {
  const safe = (id || '').trim() || DEFAULT_GROUP_ID;
  try { localStorage.setItem(STORAGE_KEY, safe); } catch { /* ignore */ }
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new CustomEvent('active-group-changed', { detail: safe }));
  }
};

/**
 * React hook that returns the current active group id and re-renders
 * whenever it changes (via the GroupSwitcher component, for example).
 */
export const useActiveGroupId = (): string => {
  const [groupId, setGroupId] = useState<string>(() => getActiveGroupId());
  useEffect(() => {
    const handler = (e: Event) => {
      const detail = (e as CustomEvent<string>).detail;
      setGroupId(detail || DEFAULT_GROUP_ID);
    };
    const storageHandler = (e: StorageEvent) => {
      if (e.key === STORAGE_KEY) setGroupId(e.newValue || DEFAULT_GROUP_ID);
    };
    window.addEventListener('active-group-changed', handler);
    window.addEventListener('storage', storageHandler);
    return () => {
      window.removeEventListener('active-group-changed', handler);
      window.removeEventListener('storage', storageHandler);
    };
  }, []);
  return groupId;
};

/**
 * Build a group-scoped query. Always pass through this so we never forget
 * the filter — prevents leakage between groups.
 */
export const groupScopedQuery = (
  collectionName: string,
  ...constraints: QueryConstraint[]
) => {
  const gid = getActiveGroupId();
  return query(
    collection(db, collectionName),
    where('groupId', '==', gid),
    ...constraints
  );
};

/**
 * Convenience wrapper for the common pattern of subscribing to a
 * group-scoped collection. Returns an unsubscribe function.
 */
export const subscribeToGroupCollection = <T = any>(
  collectionName: string,
  constraints: QueryConstraint[],
  cb: (docs: (T & { id: string })[]) => void
): Unsubscribe => {
  const q = groupScopedQuery(collectionName, ...constraints);
  return onSnapshot(q, (snap) => {
    cb(snap.docs.map(d => ({ id: d.id, ...(d.data() as any) })));
  });
};

/**
 * Returns the active Group document (with name, color, settings…).
 * Tries the active id against both `groups` and `chorus_groups` collections
 * (we support both — oppo uses `chorus_groups`, our foundation uses `groups`).
 * Falls back to a synthetic "main" group object if neither is found.
 */
export const fetchActiveGroup = async (): Promise<Group> => {
  const gid = getActiveGroupId();
  try {
    // Try `chorus_groups` first (oppo-style).
    const chorusSnap = await getDoc(doc(db, 'chorus_groups', gid));
    if (chorusSnap.exists()) {
      return { id: chorusSnap.id, ...(chorusSnap.data() as Omit<Group, 'id'>) };
    }
    // Then `groups` (foundation-style).
    const groupSnap = await getDoc(doc(db, 'groups', gid));
    if (groupSnap.exists()) {
      return { id: groupSnap.id, ...(groupSnap.data() as Omit<Group, 'id'>) };
    }
  } catch (e) {
    console.warn('fetchActiveGroup: lookup failed', e);
  }
  return {
    id: DEFAULT_GROUP_ID,
    name: 'الخورس الرئيسي',
    active: true,
    createdAt: new Date().toISOString(),
  };
};

/**
 * Auto-create the default "main" group on first run. Also bootstraps the
 * three default choruses (الخورس الحادي عشر / الثاني عشر / الثالث عشر —
 * chorus_11 … chorus_13) so the user can pick from a pre-seeded list.
 * Idempotent — safe to call from any client.
 * Also backfills `groupId` for legacy user docs.
 */
export const ensureDefaultGroupExists = async (adminId: string): Promise<void> => {
  try {
    // Bootstrap default chorus_groups (chorus_11 .. chorus_13) if missing.
    await initDefaultChoruses();

    // Also create the legacy "main" group for backwards-compat (it serves
    // as a sandbox for users that have no chorus assigned yet).
    const ref = doc(db, 'groups', DEFAULT_GROUP_ID);
    const snap = await getDoc(ref);
    if (!snap.exists()) {
      await setDoc(ref, {
        name: 'الخورس الرئيسي',
        description: 'المجموعة الافتراضية (الخورس الحالي قبل التحديث)',
        color: '#4f46e5',
        icon: '🕊️',
        active: true,
        createdAt: new Date().toISOString(),
        createdBy: adminId,
        settings: {
          monthlySubscriptionAmount: 30,
          subscriptionPoints: 300,
          afteqadCallPoints: 50,
          enableInterGroupCompetitions: true,
        }
      });
    }

    // Backfill groupId on legacy users that belong to no group.
    const usersSnap = await getDocs(collection(db, 'users'));
    const batch: Promise<void>[] = [];
    usersSnap.forEach((d) => {
      const data = d.data() as any;
      if (!data.groupId) {
        batch.push(setDoc(doc(db, 'users', d.id), { groupId: DEFAULT_GROUP_ID }, { merge: true }));
      }
    });
    if (batch.length > 0) {
      await Promise.all(batch);
    }
  } catch (e) {
    console.warn('ensureDefaultGroupExists: failed (likely permissions)', e);
  }
};

/**
 * Backfill `groupId` on a single collection for the active group.
 * Used by the admin "data migration" panel.
 */
export const backfillGroupOnCollection = async (
  collectionName: string,
  groupId: string = DEFAULT_GROUP_ID
): Promise<number> => {
  try {
    const snap = await getDocs(collection(db, collectionName));
    const tasks: Promise<void>[] = [];
    snap.forEach((d) => {
      const data = d.data() as any;
      if (!data.groupId) {
        tasks.push(setDoc(doc(db, collectionName, d.id), { groupId }, { merge: true }));
      }
    });
    await Promise.all(tasks);
    return tasks.length;
  } catch (e) {
    console.error(`backfillGroupOnCollection(${collectionName}) failed`, e);
    return 0;
  }
};

/**
 * Decide which group id applies to a user.
 *  - admins / assistants / chorus_admins use the active group from the
 *    switcher (they can manage multiple groups, but only one at a time).
 *  - deacons/parents always use their own assigned groupId.
 */
export const resolveEffectiveGroupId = (user: UserData | null): string => {
  if (!user) return DEFAULT_GROUP_ID;
  if (user.role === 'admin' || user.role === 'assistant' || user.role === 'chorus_admin') {
    return getActiveGroupId();
  }
  return user.groupId || DEFAULT_GROUP_ID;
};
