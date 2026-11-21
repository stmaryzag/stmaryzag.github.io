// ============================================================================
// CORE TYPES — Multi-Group (Multi-Khors) PWA for Deacons
// Every collection record carries a `groupId` so multiple independent
// groups (خورس) can coexist inside the same PWA without any data leakage.
// `groupId === DEFAULT_GROUP_ID` ("main") is used as the fallback for any
// legacy record that was created before multi-group support landed.
// ============================================================================

export type Role = 'deacon' | 'parent' | 'admin' | 'assistant';

/** Stable id used for the legacy / default group. */
export const DEFAULT_GROUP_ID = 'main';

// ---------------------------------------------------------------------------
// Group (خورس) — a self-contained choir unit with its own users, teams,
// activities, levels, points, subscriptions, etc.
// ---------------------------------------------------------------------------
export interface Group {
  id: string;
  name: string;                  // e.g. "خورس الكاتدرائية"
  description?: string;
  color?: string;                // tailwind-friendly hex, e.g. "#0ea5e9"
  icon?: string;                 // emoji or lucide icon name
  active: boolean;
  createdAt: string;
  createdBy?: string;
  /** Optional limits per group (e.g. max deacons). */
  settings?: {
    monthlySubscriptionAmount?: number; // EGP (default 30)
    subscriptionPoints?: number;        // points awarded on payment (default 300)
    afteqadCallPoints?: number;         // points per afetqad call (default 50)
    enableInterGroupCompetitions?: boolean;
  };
}

// ---------------------------------------------------------------------------
// Inter-Group Competition — runs ALONGSIDE per-group competitions but is
// completely separate. A competition can include one or many groups; the
// points aggregated for each group are computed from `points_log` documents
// whose `monthKey`/`date` fall inside the competition window.
// ---------------------------------------------------------------------------
export interface GroupCompetition {
  id?: string;
  name: string;                  // e.g. "مسابقة أنبا كاراس الرمضانية"
  description?: string;
  startDate: string;             // ISO date (inclusive)
  endDate: string;               // ISO date (inclusive)
  /** Groups allowed to participate. Empty array = all groups. */
  participatingGroupIds: string[];
  /** "sum" of points or "average_per_deacon". */
  scoringMode: 'sum' | 'average_per_deacon';
  /** Which activity categories count (empty = all categories). */
  includedCategories?: string[];
  /** Optional per-competition bonus point weights, e.g. {liturgy: 1.5}. */
  categoryWeights?: Record<string, number>;
  active: boolean;
  createdAt: string;
  createdBy?: string;
  /** Snapshot of rankings when admin closed the competition. */
  finalizedRankings?: Array<{ groupId: string; groupName: string; score: number; rank: number }>;
  finalizedAt?: string;
}

export interface GroupCompetitionParticipant {
  id?: string;
  competitionId: string;
  groupId: string;
  /** Live aggregate score (denormalised for fast listing). */
  score: number;
  lastUpdated: string;
}

// ---------------------------------------------------------------------------
// User
// ---------------------------------------------------------------------------
export interface UserData {
  id: string;
  username: string;
  role: Role;
  fullName: string;
  photoUrl?: string;
  birthDate?: string;
  grade?: string;
  parentPhone?: string;
  dadPhone?: string;
  momPhone?: string;
  ownPhone?: string;
  address?: string;
  areaId?: string;
  assignedAssistantId?: string;
  serviceStartDate?: string;
  teamId?: string;
  parentOfDeaconId?: string;
  lastHomeVisitDate?: string;
  createdAt: string;
  isFirstLogin?: boolean;
  /** Plaintext password shown to admin (for account recovery / onboarding). */
  tempPassword?: string;
  /** Group (خورس) this user belongs to. Admins can belong to many groups. */
  groupId?: string;
  /** For admins: groups they can manage. */
  adminOfGroupIds?: string[];
  email?: string;
}

// ---------------------------------------------------------------------------
// Subscriptions
// ---------------------------------------------------------------------------
export interface SubscriptionRecord {
  id?: string;
  deaconId: string;
  deaconName?: string;
  groupId?: string;
  monthKey: string; // e.g. "2026-08"
  year: number;
  month: number;
  amount: number; // 30 EGP
  paid: boolean;
  paidAt?: string;
  recordedBy?: string;
  recordedByName?: string;
  notes?: string;
}

// ---------------------------------------------------------------------------
// Activities
// ---------------------------------------------------------------------------
export interface ActivityType {
  id: string;
  name: string;
  defaultPoints: number;
  requiresApproval: boolean;
  active: boolean;
  icon?: string;
  category?: 'liturgy' | 'confession' | 'hymns' | 'service' | 'other';
  groupId?: string;
}

// ---------------------------------------------------------------------------
// Levels
// ---------------------------------------------------------------------------
export interface UserLevel {
  id?: string;
  levelNumber: number;
  title: string;
  minPoints: number;
  badgeColor?: string;
  icon?: string;
  description?: string;
  groupId?: string;
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------
export interface RecurringNotification {
  id?: string;
  title: string;
  body: string;
  dayOfWeek: number; // 0 = Sunday ... 6 = Saturday
  time: string; // "HH:MM" 24h
  audience: 'all' | 'deacons' | 'parents';
  colorTag: 'blue' | 'green' | 'red' | 'yellow';
  active: boolean;
  lastDispatchedWeekKey?: string;
  createdAt: string;
  createdBy?: string;
  groupId?: string;
}

// ---------------------------------------------------------------------------
// Points & Attendance audit logs
// ---------------------------------------------------------------------------
export interface PointLog {
  id?: string;
  deaconId: string;
  reason: string;
  points: number;
  date: string;
  addedBy: string;
  monthKey: string;
  activityTypeId?: string;
  groupId?: string;
  /** Optional link to a GroupCompetition so points can be tagged. */
  competitionId?: string;
}

// ---------------------------------------------------------------------------
// Areas / Teams / Afetqad (all group-scoped)
// ---------------------------------------------------------------------------
export interface Area {
  id?: string;
  name: string;
  description?: string;
  groupId?: string;
  createdAt?: string;
}

export interface Team {
  id?: string;
  name: string;
  memberIds: string[];
  teamMonthlyPoints: number;
  groupId?: string;
  createdAt?: string;
}

export interface AfetqadAssignment {
  id?: string;
  deaconId: string;
  deaconName?: string;
  weekKey: string;
  task: string;
  completed: boolean;
  completedAt?: string;
  callNotes?: string;
  groupId?: string;
  createdAt?: string;
}

export interface AttendanceRecord {
  id?: string;
  deaconId: string;
  deaconName?: string;
  activityId: string;
  activityName?: string;
  date: string;
  monthKey: string;
  recordedBy: string;
  recordedByName?: string;
  groupId?: string;
  createdAt?: string;
}

export interface RegistrationRequest {
  id?: string;
  fullName: string;
  phone: string;
  grade?: string;
  birthDate?: string;
  area?: string;
  notes?: string;
  status: 'pending' | 'approved' | 'rejected';
  createdAt: string;
  reviewedBy?: string;
  reviewedAt?: string;
  groupId?: string;
}

export interface HomeVisit {
  id?: string;
  deaconId: string;
  deaconName?: string;
  visitDate: string;
  visitorId?: string;
  visitorName?: string;
  notes?: string;
  groupId?: string;
  createdAt?: string;
}

export interface MonthlyWinner {
  id?: string;
  monthKey: string;
  deaconId: string;
  deaconName?: string;
  groupId?: string;
  totalPoints: number;
  rank: number;
  declaredAt: string;
}

export interface SystemSettings {
  id?: string;
  subscriptionPoints?: number;
  subscriptionAmount?: number;
  afteqadCallPoints?: number;
  groupId?: string;
  updatedAt?: string;
  updatedBy?: string;
}

export interface NotificationInbox {
  id?: string;
  userId: string;
  title: string;
  body: string;
  colorTag?: 'blue' | 'green' | 'red' | 'yellow';
  read: boolean;
  createdAt: string;
  groupId?: string;
  data?: Record<string, any>;
}
