// ============================================================================
// CORE TYPES — Multi-Chorus (Multi-Group) PWA for Deacons
// Merged from: multi-group foundation + oppo (Quiz + Study + ChorusAdmin)
// ============================================================================

export type Role = 'deacon' | 'parent' | 'admin' | 'chorus_admin' | 'assistant';

/** Stable id used for the legacy / default group. */
export const DEFAULT_GROUP_ID = 'main';

// ---------------------------------------------------------------------------
// ChorusGroup (خورس) — a self-contained choir unit.
// Combines the original Group (settings) with oppo's ChorusGroup
// (code, order, adminIds, servantIds).
// ---------------------------------------------------------------------------
export interface ChorusGroup {
  id: string;
  name: string;                  // e.g. "الخورس الحادي عشر"
  code?: string;                 // e.g. "chorus_11" (machine-friendly)
  order?: number;                // 9, 10, 11, 12, 13, 14 ...
  description?: string;
  color?: string;               // hex theme accent for the chorus
  icon?: string;                 // emoji or lucide icon name
  active: boolean;
  createdAt?: string;
  createdBy?: string;
  /** IDs of assigned Chorus Admins (أدمن الخورس) for this group. */
  adminIds?: string[];
  adminNames?: string[];
  /** IDs of assigned servants (خدام) for this group. */
  servantIds?: string[];
  servantNames?: string[];
  /** Per-group configurable settings (gamification + subscriptions). */
  settings?: {
    monthlySubscriptionAmount?: number;  // EGP (default 30)
    subscriptionPoints?: number;         // points awarded on payment (default 300)
    afteqadCallPoints?: number;          // points per afetqad call (default 50)
    enableInterGroupCompetitions?: boolean;
    defaultAudience?: 'all' | 'deacons' | 'parents';
  };
}

// Backwards-compat alias. New code should use ChorusGroup.
export type Group = ChorusGroup;

// ---------------------------------------------------------------------------
// Inter-Group Competition — runs alongside per-group competitions.
// ---------------------------------------------------------------------------
export interface GroupCompetition {
  id?: string;
  name: string;
  description?: string;
  startDate: string;
  endDate: string;
  participatingGroupIds: string[];   // empty = all groups
  scoringMode: 'sum' | 'average_per_deacon';
  includedCategories?: string[];
  categoryWeights?: Record<string, number>;
  active: boolean;
  createdAt: string;
  createdBy?: string;
  finalizedRankings?: Array<{ groupId: string; groupName: string; score: number; rank: number }>;
  finalizedAt?: string;
}

export interface GroupCompetitionParticipant {
  id?: string;
  competitionId: string;
  groupId: string;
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
  tempPassword?: string;
  /** Group (خورس) this user belongs to. */
  groupId?: string;
  /** For admins/assistants: groups they can manage. */
  adminOfGroupIds?: string[];
  /** For chorus_admins: groups they directly administer. */
  assignedGroupIds?: string[];
  email?: string;
  /** Gamification: total XP (separate from points_log sum). */
  totalXP?: number;
  /** Gamification: current level (cached). */
  currentLevel?: number;
  /** Gamification: badges earned (array of badge ids). */
  badges?: string[];
  /** Gamification: longest attendance streak. */
  longestStreak?: number;
  /** Gamification: current attendance streak. */
  currentStreak?: number;
  /** Gamification: last active date (ISO date). */
  lastActiveDate?: string;
}

// ---------------------------------------------------------------------------
// Subscriptions
// ---------------------------------------------------------------------------
export interface SubscriptionRecord {
  id?: string;
  deaconId: string;
  deaconName?: string;
  groupId?: string;
  monthKey: string;
  year: number;
  month: number;
  amount: number;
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
  category?: 'liturgy' | 'confession' | 'hymns' | 'service' | 'study' | 'quiz' | 'other';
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
  dayOfWeek: number;
  time: string;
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

// ============================================================================
// Study Materials (المواد الدراسية والألحان والطقس) — from oppo
// ============================================================================
export type StudySubject = 'hymns' | 'rituals' | 'coptic' | 'bible' | 'creed' | 'patrology' | 'spiritual';

export interface StudyMaterial {
  id: string;
  groupId: string;            // 'all' or specific group id
  subject: StudySubject;
  title: string;
  description?: string;
  audioUrl?: string;         // MP3 recording URL for hymns
  attachmentUrl?: string;    // PDF / doc / slides
  videoUrl?: string;         // YouTube or video lesson
  content?: string;          // Textual notes, coptic lyrics, هزات اللحن
  targetStage?: string;
  createdBy: string;
  createdByName?: string;
  createdAt: string;
  order?: number;
}

// ============================================================================
// Advanced Quizzes & Google Forms-Grade Engine — from oppo
// ============================================================================
export type QuestionType =
  | 'single_choice'
  | 'multiple_choice'
  | 'true_false'
  | 'audio_identify'
  | 'text_short';

export interface QuizQuestionOption {
  id: string;
  text: string;
}

export interface QuizQuestion {
  id: string;
  type: QuestionType;
  prompt: string;
  imageUrl?: string;
  audioUrl?: string;
  options?: QuizQuestionOption[];
  correctOptionIds?: string[];
  correctTextAnswer?: string;
  points: number;
  timerSeconds?: number;
  explanation?: string;
  required?: boolean;
}

export interface Quiz {
  id: string;
  groupId: string;            // 'all' or specific group id
  subject: StudySubject;
  title: string;
  description?: string;
  instructions?: string;
  startDate?: string;
  endDate?: string;
  timeLimitMinutes?: number;  // 0 = unlimited
  passingPercentage: number;
  pointsReward: number;
  shuffleQuestions?: boolean;
  showResultsImmediately?: boolean;
  showCorrectAnswers?: boolean;
  allowRetake?: boolean;
  questions: QuizQuestion[];
  totalPoints: number;
  active: boolean;
  createdBy: string;
  createdByName?: string;
  createdAt: string;
}

export interface QuizSubmissionAnswer {
  questionId: string;
  selectedOptionIds?: string[];
  textAnswer?: string;
  isCorrect?: boolean;
  awardedPoints: number;
  timeSpentSeconds?: number;
}

export interface QuizSubmission {
  id: string;                 // `${quizId}_${deaconId}` to prevent duplicates
  quizId: string;
  quizTitle: string;
  deaconId: string;
  deaconName: string;
  groupId: string;
  score: number;
  totalPoints: number;
  percentage: number;
  passed: boolean;
  pointsAwarded: number;
  submittedAt: string;
  answers: Record<string, QuizSubmissionAnswer>;
  reviewedBy?: string;
}

// ============================================================================
// Gamification Engine Types
// ============================================================================
export interface Badge {
  id: string;
  name: string;
  description: string;
  icon: string;               // emoji or lucide icon name
  color: string;              // hex
  requirement: string;        // human-readable
  xpReward?: number;
  /** programmatic check key, e.g. 'first_attendance', 'streak_7', 'perfect_quiz' */
  checkKey: string;
}

export interface LevelProgression {
  level: number;
  title: string;
  minXp: number;
  color: string;
  icon: string;               // emoji
  perks?: string[];
}
