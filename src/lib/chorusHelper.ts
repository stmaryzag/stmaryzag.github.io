// ============================================================================
// ChorusGroup helpers — defaults, bootstrap, and conversions.
// Default choruses requested by the user: 9 through 14.
// ============================================================================

import { collection, doc, getDocs, setDoc, query, orderBy } from 'firebase/firestore';
import { db } from './firebase';
import { ChorusGroup } from '../types';

// Default initial choruses requested: Chorus 9 through 14
export const DEFAULT_CHORUS_GROUPS: Omit<ChorusGroup, 'createdAt'>[] = [
  { id: 'chorus_9',  name: 'الخورس التاسع',        code: 'chorus_9',  order: 9,  description: 'مجموعة خورس 9 - خدمة القداسات والألحان والتسبحة', active: true, color: '#3B82F6', icon: '🕊️' },
  { id: 'chorus_10', name: 'الخورس العاشر',        code: 'chorus_10', order: 10, description: 'مجموعة خورس 10 - خدمة القداسات والألحان والتسبحة', active: true, color: '#8B5CF6', icon: '⛪' },
  { id: 'chorus_11', name: 'الخورس الحادي عشر',    code: 'chorus_11', order: 11, description: 'مجموعة خورس 11 - خدمة القداسات والألحان والتسبحة', active: true, color: '#EC4899', icon: '🎵' },
  { id: 'chorus_12', name: 'الخورس الثاني عشر',    code: 'chorus_12', order: 12, description: 'مجموعة خورس 12 - خدمة القداسات والألحان والتسبحة', active: true, color: '#F59E0B', icon: '🕯️' },
  { id: 'chorus_13', name: 'الخورس الثالث عشر',    code: 'chorus_13', order: 13, description: 'مجموعة خورس 13 - خدمة القداسات والألحان والتسبحة', active: true, color: '#10B981', icon: '📖' },
  { id: 'chorus_14', name: 'الخورس الرابع عشر',    code: 'chorus_14', order: 14, description: 'مجموعة خورس 14 - خدمة القداسات والألحان والتسبحة', active: true, color: '#06B6D4', icon: '✨' },
];

/**
 * Initialize default choruses in Firestore if collection is empty.
 * Returns the list of choruses (either from Firestore or the defaults).
 */
export const initDefaultChoruses = async (): Promise<ChorusGroup[]> => {
  try {
    const q = query(collection(db, 'chorus_groups'), orderBy('order', 'asc'));
    const snapshot = await getDocs(q);
    if (!snapshot.empty) {
      return snapshot.docs.map(d => ({ id: d.id, ...d.data() } as ChorusGroup));
    }
    const seeded: ChorusGroup[] = [];
    const now = new Date().toISOString();
    for (const chorus of DEFAULT_CHORUS_GROUPS) {
      const item: ChorusGroup = { ...chorus, createdAt: now };
      await setDoc(doc(db, 'chorus_groups', chorus.id), item);
      seeded.push(item);
    }
    return seeded;
  } catch (error) {
    console.warn('Error fetching or bootstrapping chorus groups:', error);
    return DEFAULT_CHORUS_GROUPS.map(c => ({ ...c, createdAt: new Date().toISOString() }));
  }
};

/** Maps a numeric chorus order to its color (used for dynamic theming). */
export const getChorusColor = (order?: number): string => {
  const colors = ['#3B82F6', '#8B5CF6', '#EC4899', '#F59E0B', '#10B981', '#06B6D4'];
  if (typeof order !== 'number') return colors[0];
  return colors[(order - 9) % colors.length] || colors[0];
};

/** Maps a numeric chorus order to its emoji icon. */
export const getChorusIcon = (order?: number): string => {
  const icons = ['🕊️', '⛪', '🎵', '🕯️', '📖', '✨'];
  if (typeof order !== 'number') return icons[0];
  return icons[(order - 9) % icons.length] || icons[0];
};
