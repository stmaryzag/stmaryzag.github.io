// ============================================================================
// GroupContext — exposes the currently active group to the React tree.
//
// Why a dedicated context (and not just the helpers in lib/groups.ts)?
// Many components need both the id AND the Group document (name, color…)
// and we want them to re-render atomically when the admin switches group
// via the header switcher. The context owns a single live subscription
// to the active group document so UI badges / titles stay in sync.
// ============================================================================

import React, { createContext, useContext, useEffect, useState, useCallback } from 'react';
import {
  getActiveGroupId, setActiveGroupId, fetchActiveGroup,
  ensureDefaultGroupExists,
} from '../lib/groups';
import { useAuth } from './AuthContext';
import { Group, DEFAULT_GROUP_ID } from '../types';

interface GroupContextValue {
  activeGroupId: string;
  activeGroup: Group | null;
  loadingGroup: boolean;
  switchGroup: (id: string) => void;
  refreshGroup: () => Promise<void>;
}

const GroupContext = createContext<GroupContextValue | null>(null);

export const useGroup = () => {
  const ctx = useContext(GroupContext);
  if (!ctx) throw new Error('useGroup must be used within a GroupProvider');
  return ctx;
};

export const GroupProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const { userData } = useAuth();
  const [activeGroupId, setActiveGroupIdState] = useState<string>(() => getActiveGroupId());
  const [activeGroup, setActiveGroup] = useState<Group | null>(null);
  const [loadingGroup, setLoadingGroup] = useState(true);

  const refreshGroup = useCallback(async () => {
    setLoadingGroup(true);
    try {
      const g = await fetchActiveGroup();
      setActiveGroup(g);
    } finally {
      setLoadingGroup(false);
    }
  }, []);

  // Bootstrap default group once admin/assistant logs in.
  useEffect(() => {
    if (userData?.role === 'admin' || userData?.role === 'assistant') {
      ensureDefaultGroupExists(userData.id || userData.username).catch(() => {});
    }
  }, [userData?.id, userData?.role]);

  // Listen for active group changes (e.g. from header switcher).
  useEffect(() => {
    const handler = (e: Event) => {
      const detail = (e as CustomEvent<string>).detail;
      setActiveGroupIdState(detail || DEFAULT_GROUP_ID);
    };
    window.addEventListener('active-group-changed', handler);
    return () => window.removeEventListener('active-group-changed', handler);
  }, []);

  // Whenever the active group id changes, refetch the Group doc.
  useEffect(() => {
    refreshGroup();
  }, [activeGroupId, refreshGroup]);

  const switchGroup = useCallback((id: string) => {
    setActiveGroupId(id);
    setActiveGroupIdState(id || DEFAULT_GROUP_ID);
  }, []);

  return (
    <GroupContext.Provider value={{
      activeGroupId,
      activeGroup,
      loadingGroup,
      switchGroup,
      refreshGroup,
    }}>
      {children}
    </GroupContext.Provider>
  );
};
