// ============================================================================
// GroupSwitcher — a small dropdown in the header (admin / assistant only)
// that lets the operator quickly switch which group's data they are
// viewing/editing. The choice is persisted to localStorage and broadcast
// to all subscribers via lib/groups.ts setActiveGroupId().
// ============================================================================

import React, { useEffect, useRef, useState } from 'react';
import { collection, onSnapshot } from 'firebase/firestore';
import { db } from '../lib/firebase';
import { useGroup } from '../contexts/GroupContext';
import { useAuth } from '../contexts/AuthContext';
import { setActiveGroupId } from '../lib/groups';
import { Group } from '../types';
import { ChevronDown, Users, Check, Layers } from 'lucide-react';
import clsx from 'clsx';

export const GroupSwitcher: React.FC = () => {
  const { userData } = useAuth();
  const { activeGroupId, activeGroup, switchGroup } = useGroup();
  const [groups, setGroups] = useState<Group[]>([]);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  // Only admins / assistants get the switcher.
  if (userData?.role !== 'admin' && userData?.role !== 'assistant') return null;

  useEffect(() => {
    // Chorus groups (الخوارس الحادية/الثانية/الثالثة عشر) live in
    // `chorus_groups`; legacy/sandbox groups live in `groups`. The choruses
    // are ALSO mirrored into `groups` (same ids) — so we subscribe to both
    // and dedupe by id, with the chorus_groups copy taking precedence.
    let chorusList: Group[] = [];
    let legacyList: Group[] = [];

    const rebuild = () => {
      const seen = new Set<string>();
      const chorus = chorusList
        .filter(g => g.active !== false)
        .sort((a, b) => (a.order ?? 999) - (b.order ?? 999));
      const legacy = legacyList
        .filter(g => g.active !== false)
        .sort((a, b) => (a.name || '').localeCompare(b.name || '', 'ar'));

      const merged: Group[] = [];
      for (const g of chorus) {
        if (!seen.has(g.id)) { seen.add(g.id); merged.push(g); }
      }
      for (const g of legacy) {
        if (!seen.has(g.id)) { seen.add(g.id); merged.push(g); }
      }

      // Hide the legacy "main" sandbox whenever the real choruses exist —
      // the user's division is the three khoruses (11/12/13). "main" stays
      // reachable from ManageGroups and remains the data fallback for
      // users that have not been assigned to a khorus yet.
      const realGroups = merged.filter(g => g.id !== 'main');
      const fallback: Group[] = realGroups.length > 0 ? realGroups : [{
        id: 'main', name: 'الخورس الرئيسي', active: true, createdAt: new Date().toISOString()
      }];
      setGroups(fallback);
    };

    const unsub1 = onSnapshot(collection(db, 'chorus_groups'), (snap) => {
      chorusList = snap.docs.map(d => ({ id: d.id, ...(d.data() as Omit<Group, 'id'>) }));
      rebuild();
    });
    const unsub2 = onSnapshot(collection(db, 'groups'), (snap) => {
      legacyList = snap.docs.map(d => ({ id: d.id, ...(d.data() as Omit<Group, 'id'>) }));
      rebuild();
    });
    return () => { unsub1(); unsub2(); };
  }, []);

  useEffect(() => {
    const handler = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener('mousedown', handler);
    return () => document.removeEventListener('mousedown', handler);
  }, []);

  const current = groups.find(g => g.id === activeGroupId) || activeGroup;

  const handleSelect = (g: Group) => {
    switchGroup(g.id);
    setActiveGroupId(g.id); // broadcast globally (also persists to localStorage)
    setOpen(false);
  };

  return (
    <div ref={ref} className="relative">
      <button
        type="button"
        onClick={() => setOpen(o => !o)}
        className="flex items-center gap-2 px-3 py-2 rounded-xl bg-slate-100/80 hover:bg-slate-200/80 border border-slate-200/60 text-xs font-bold text-slate-700 transition-colors"
        title="تبديل المجموعة (الخورس) النشطة"
      >
        <Layers className="w-4 h-4 text-indigo-600" />
        <span className="truncate max-w-[110px]">{current?.name || 'المجموعة'}</span>
        <ChevronDown className={clsx('w-3.5 h-3.5 transition-transform', open && 'rotate-180')} />
      </button>

      {open && (
        <div className="absolute left-0 mt-2 w-64 bg-white rounded-2xl shadow-xl border border-slate-200 z-50 overflow-hidden">
          <div className="px-3 py-2 bg-slate-50 border-b border-slate-100 flex items-center gap-2">
            <Users className="w-4 h-4 text-slate-500" />
            <span className="text-[11px] font-bold text-slate-600">المجاميع (الخوارس)</span>
          </div>
          <div className="max-h-72 overflow-y-auto py-1">
            {groups.map(g => {
              const isActive = g.id === activeGroupId;
              return (
                <button
                  key={g.id}
                  type="button"
                  onClick={() => handleSelect(g)}
                  className={clsx(
                    'w-full flex items-center justify-between px-3 py-2 text-xs font-bold transition-colors',
                    isActive ? 'bg-indigo-50 text-indigo-700' : 'text-slate-700 hover:bg-slate-50'
                  )}
                >
                  <span className="flex items-center gap-2 truncate">
                    {g.icon && <span className="text-sm">{g.icon}</span>}
                    <span className="truncate">{g.name}</span>
                  </span>
                  {isActive && <Check className="w-4 h-4 text-indigo-600 shrink-0" />}
                </button>
              );
            })}
            {groups.length === 0 && (
              <div className="px-3 py-4 text-center text-[11px] text-slate-400">
                لا توجد مجاميع. أضف مجموعة من لوحة الإدارة.
              </div>
            )}
          </div>
          <div className="px-3 py-2 border-t border-slate-100 bg-slate-50">
            <span className="text-[10px] text-slate-400">
              القواعد والنقاط معزولة بالكامل لكل مجموعة.
            </span>
          </div>
        </div>
      )}
    </div>
  );
};
