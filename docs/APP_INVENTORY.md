# APP INVENTORY — تطبيق الشمامسة (stmaryzag.github.io) — Requirements Ground Truth

Source of truth extracted from the live React codebase at `/home/z/my-project/repo/stmaryzag.github.io`.
This document is binding for the Rust rebuild: every collection, field, doc-id convention, route, role and behavior listed here must be preserved unless the Rebuild Plan explicitly overrides it.

**Stack (actual):** React 19 + TypeScript + Vite 6 + react-router-dom 7 (HashRouter) + Tailwind 4 + Firebase JS SDK 12 (Auth/Firestore/Storage/Analytics/Messaging) + OneSignal Web SDK v16 + Express server (`server.ts`) + vite-plugin-pwa. UI: Arabic, `dir="rtl"`, dark "cosmic" theme. GH Pages deploy (frontend only; Express server not hosted on Pages).

## 1. Feature surface (file map, lines)

| Area | Files (LN) |
|---|---|
| Core app | App.tsx 91, main.tsx 18, types.ts 431, index.css 489 |
| Libs | firebase.ts 38, groups.ts 185, chorusHelper.ts 120, gamification.ts 263, adminAuth.ts 12, levels.ts 119, defaultActivities.ts 39 |
| Contexts | AuthContext 216, GroupContext 89 |
| Shell/components | AppLayout 645, GroupSwitcher 175, ProtectedRoute 135, AdminRoute 99, ErrorBoundary 57, PushNotificationBanner 136 |
| Public pages | Home 164, Login 245, Notifications 324, Profile 529, StudyMaterials 1081 |
| Dashboards | AdminDashboard 840, ChorusAdminDashboard 2396, DeaconDashboard 1847, AssistantDashboard 1390, ParentDashboard 1171 |
| Admin tools | ManageUsers 1755, ManageNotifications 1229, ManageGroups 831, ManageAfetqad 1160, ManageGroupCompetitions 1169, ManageLevels 755, ManageSubscriptions 761, FastAttendance 690, ManageRequests 641, HallOfFame 578, ManualPoints 498, ManageActivities 472, ManageTeams 444, ManageAreas 201, ComprehensiveReports 401 |
| Quiz suite | QuizManager 614, QuizBuilder 948, QuizTaker 1051, QuizResults 802 |
| Utils | onesignal 200, notificationHelper 177, afetqadHelper 190, systemSettings 75, parentGenerator 135, excelImport 198, image 63 |
| Server & rules | server.ts 150, firestore.rules 266, vite.config.ts 56, index.html 49 |

## 2. Routes (HashRouter)

| Route | Component | Purpose |
|---|---|---|
| /login | Login | username-or-email + password login |
| / | Home → role dispatcher | admin→AdminDashboard, chorus_admin→ChorusAdminDashboard, assistant→AssistantDashboard, deacon→DeaconDashboard, parent→ParentDashboard |
| /notifications | Notifications | personal inbox, filters, mark read/delete |
| /profile | Profile | own profile edit (photo→base64, phones); `?userId=` view-others; JSON data export |
| /study | StudyMaterials | 7-subject library (hymns/rituals/coptic/bible/creed/patrology/spiritual), audio, CRUD by staff |
| /quizzes, /quizzes/create, /quizzes/:quizId, /quizzes/:quizId/results | QuizManager/Builder/Taker/Results | list, authoring, taking, results |
| /admin/attendance | FastAttendance | one-tap attendance grid |
| /admin/users | ManageUsers | user CRUD, Excel import, parent generator |
| /admin/requests | ManageRequests | approve/reject signup requests |
| /admin/subscriptions | ManageSubscriptions | monthly 30 EGP tracking, CSV export |
| /admin/points | ManualPoints | ±points, keypad, undo |
| /admin/notifications | ManageNotifications | instant + scheduled + recurring |
| /admin/groups | ManageGroups | khorus CRUD |
| /admin/activities | ManageActivities | activity_types CRUD |
| /admin/levels | ManageLevels | per-group ladder CRUD |
| /admin/teams | ManageTeams | teams CRUD |
| /admin/areas | ManageAreas | areas CRUD |
| /admin/competitions | ManageGroupCompetitions | inter-khorus competitions + finalize |
| /admin/chorus | ChorusAdminDashboard | chorus_admin panel (8 tabs) |
| /admin/hall-of-fame | HallOfFame | monthly top-3, mass congratulate |
| /admin/afetqad | ManageAfetqad | weekly calling assignments + home visits |
| /admin/reports | ComprehensiveReports | per-activity & per-deacon reports |

Navigation shell: desktop sidebar (260px) + top bar; mobile sticky header + bottom nav + slide-up sheet; unread inbox badge; GroupSwitcher chips (admin/assistant only); admin section grouped (الخدمة اليومية / إعداد الخورس / أدوات إضافية). Guards: ProtectedRoute (auth gate + auto-assign missing groupId→`main`), AdminRoute (admin/assistant/chorus_admin) with forbidden toast → redirect.

## 3. Roles

`Role = 'deacon' | 'parent' | 'admin' | 'chorus_admin' | 'assistant'`
- **admin** (مدير النظام): everything; verified additionally via `admin` collection (doc id = username or email-prefix, `role:'admin'`).
- **chorus_admin** (أدمن الخورس): admin-like powers ONLY over assigned khoruses (`user.assignedGroupIds` / `groups.adminIds`); no GroupSwitcher.
- **assistant** (خادم): attendance, subscriptions, points, requests, notifications, study/quiz authoring — within active group.
- **deacon** (شماس): own dashboard (points, attendance history, quizzes, study, leaderboard, competitions, afetqad tasks); can submit activity requests.
- **parent** (ولي أمر): read-only view of linked child via `parentOfDeaconId` (or `p_<username>` convention).

## 4. Firestore data model (binding doc-id conventions)

- **groups** (khorus registry, single source of truth): `id,name,code,order,description,color,icon,active,createdAt,createdBy,adminIds[],adminNames[],servantIds[],servantNames[],settings{monthlySubscriptionAmount,subscriptionPoints,afteqadCallPoints,enableInterGroupCompetitions,defaultAudience}`.
- **users**: `id,username,role,fullName,photoUrl(base64),birthDate,grade,parentPhone,dadPhone,momPhone,ownPhone,address,areaId,assignedAssistantId,serviceStartDate,teamId,parentOfDeaconId,lastHomeVisitDate,createdAt,tempPassword,groupId,adminOfGroupIds[],assignedGroupIds[],email,totalXP,currentLevel,badges[],longestStreak,currentStreak,lastActiveDate`.
- **admin**: `{role:'admin', createdAt}` keyed by username/email-prefix.
- **subscriptions**: `deaconId,deaconName,groupId,monthKey("YYYY-MM"),year,month,amount,paid,paidAt,recordedBy(Name),notes`.
- **activity_types**: `name,defaultPoints,requiresApproval,active,icon,category('liturgy'|'confession'|'hymns'|'service'|'study'|'quiz'|'other'),groupId`. Defaults: القداس 100، الحصة 80، العشية 50، التسبحة 50، نشاط آخر 10 (requires approval).
- **levels**: `levelNumber,title,minPoints,badgeColor,icon,description,groupId`.
- **system_settings** (`general_config`): `subscriptionPoints(300),afteqadCallPoints(50),subscriptionAmount(30),updatedAt,updatedBy` (legacy fallback; group settings preferred).
- **areas** / **teams**: `name,description,groupId` / `name,memberIds[],teamMonthlyPoints,groupId`.
- **attendance_records**: doc id `${deaconId}_${activityTypeId}_${date}`; fields `deaconId,activityTypeId,activityName,date("YYYY-MM-DDTHH:mm:ssZ"),monthKey,recordedByName,recordedBy,status:'confirmed',timestamp,groupId`.
- **points_log**: doc ids `att_pt_${deaconId}_${activityId}_${date}`, `sub_points_${deaconId}_${monthKey}`, `afteqad_reward_${assignmentId}_${deaconId}` (+ manual: unique); fields `deaconId,reason,points(±),date,addedBy,monthKey,activityTypeId,groupId,competitionId,source,afetqadAssignmentId,...`.
- **registration_requests**: activity requests `deaconId,deaconName,activityTypeId,activityName,notes,date,status('pending'|'approved'|'rejected'),groupId,reviewed(At/By)`; ALSO public-signup shape `fullName,phone,grade,birthDate,area,notes`.
- **afetqad_assignments**: ACTUAL fields = `deaconId(caller),deaconName,weekKey(Friday-based "YYYY-MM-DD"),task,targetId,status('completed'),completedAt,callNotes,pointsAwarded,pointsAwardedAt,pointsLogId,awardedPoints,attendanceDate,groupId` (types.ts definition is stale — use these).
- **home_visits**: `deaconId,deaconName,visitDate,visitorId(Name),notes,groupId`.
- **monthly_winners**: `monthKey,deaconId,deaconName,groupId,totalPoints,rank,declaredAt`.
- **notifications_inbox**: `userId,title,body,colorTag('blue'|'green'|'red'|'yellow'),read,createdAt,groupId,data,isAward,isRecurring`.
- **notifications_scheduled**: `{title,body,sendAt,sent,actualSentAt,audience('all'|'deacons'|'parents'|'specific_user'),specificUserId,colorTag,groupId}`.
- **recurring_notifications**: `{title,body,dayOfWeek(0-6),time"HH:mm",audience,colorTag,active,lastDispatchedWeekKey("YYYY-Wnn"),lastDispatchedAt,createdAt,createdBy,groupId}`.
- **notifications**: broadcast log written by ChorusAdminDashboard.
- **study_materials**: `groupId('all'|gid),subject(7 values),title,description,audioUrl,attachmentUrl,videoUrl,content,targetStage,createdBy(Name),createdAt,order`.
- **quizzes**: incl. `questions[]` (types: single/multiple choice, true_false, audio_identify, text_short; options, correctOptionIds, points, timerSeconds, explanation), `passingPercentage,pointsReward,startDate,endDate,timeLimitMinutes,shuffleQuestions,showResultsImmediately,showCorrectAnswers,allowRetake,totalPoints,active`.
- **quiz_submissions**: id `${quizId}_${deaconId}`; `score,totalPoints,percentage,passed,pointsAwarded,submittedAt,answers{}`.
- **group_competitions** / **group_competition_participants**: `name,startDate,endDate,participatingGroupIds[],scoringMode('sum'|'average_per_deacon'),includedCategories,categoryWeights,active,finalizedRankings[],finalizedAt` / `{competitionId,groupId,score,lastUpdated}`.
- **chorus_groups**: legacy mirror — DROPPED in rebuild (read-compat not needed).

**Rules summary:** helper chain isSignedIn → isAdmin → isChorusAdmin(≥admin) → isAssistant(≥chorus_admin). Read: sign-in required. Writes: staff/admin per collection (see plan §2 for known gap: rules not groupId-scoped).

## 5. Auth flow

- Login accepts username OR email; username → `${username}@deacons-app.local`; Arabic error mapping (incl. too-many-requests, unauthorized-domain).
- fetchUserData(uid): users/{uid}; if missing, search by username==emailPrefix and re-link (copy legacy doc to uid); if no doc AND users empty → bootstrap first user as admin (+ admin/{username} doc).
- Admin status cross-checked against `admin` collection; silent role upgrade to admin if registered there.
- Persistence browserLocal. OneSignal: on userData.id change → login + tags {role,username,fullName,grade?,teamId?,assignedAssistantId?}; logout → OneSignal logout + Firebase signOut.
- Staff user creation uses SECONDARY Firebase app (create auth user, sign out immediately, session preserved). Parent accounts: username `p_<deaconUsername>`, password = deacon's tempPassword or `123456`, linked via `parentOfDeaconId`. Excel import transliterates Arabic names → usernames.
- No self-signup; no password-reset UI (button is a no-op — to be fixed in rebuild).

## 6. Khorus preset (current correct state)

Exactly 3 khoruses in `groups`: `chorus_11` الخورس الحادي عشر (#3B82F6, dove icon), `chorus_12` الثاني عشر (#8B5CF6), `chorus_13` الثالث عشر (#EC4899); `order` 11/12/13; settings {30 EGP monthly, 300 pts subscription, 50 pts afteqad call, competitions on, defaultAudience}. Deprecated `chorus_9/10/14` auto-deleted when unused; legacy sandbox `main` ("الخورس الرئيسي") kept as hidden fallback. Idempotent bootstrap triggered by ensureDefaultGroupExists on staff login (also backfills missing groupId on users).
Terminology in UI is uniformly خورس/الخوارس (مجموعة = 0 matches in src/**). English identifiers keep "Group" naming internally.

## 7. Attendance & afetqad semantics

- Attendance toggle ON → attendance_records doc + points_log `att_pt_...` (activity defaultPoints) + afetqad caller reward (50 pts, once, revertable); toggle OFF → deletes record + points + reverts afetqad reward.
- Liturgical week key = Friday→Thursday (afetqadHelper). Afetqad weekly assignments: auto-import absentees, clone last week, reset week, toggle call status, save call points, home visits.
- FastAttendance: pick activity + date (default today; quick mode = قداس الأحد), assistant filter, search, one-tap toggle, bulk mark/unmark, 4-week sparkline per deacon.

## 8. OneSignal integration

- Web SDK v16 via index.html (`OneSignalSDK.page.js`), App ID `a38b4e47-cdad-4c82-8382-62d2cf71ae98`, safari_web_id set, notifyButton enabled, serviceWorkerPath `/sw.js` (single Workbox SW importScripts OneSignal SDK worker), autoResubscribe:false, allowLocalhostAsSecureOrigin:true.
- Client: waits readiness; identifyOneSignalUser (login + tags); requestPushPermission; isPushPermissionGranted; logoutOneSignalUser; sendOneSignalPush → POST /api/onesignal/push with Firebase ID-token Bearer.
- server.ts (Express, port 3000): helmet (CSP off), cors, JSON, rate limit 20/min/IP on push route. POST /api/onesignal/push: verify Firebase ID token via identitytoolkit accounts:lookup (API key); 503 if ONESIGNAL_REST_API_KEY unset; payload {app_id, headings/contents {ar,en}, ios_badgeType Increase, ios_badgeCount 1, url, data, targeting}; targeting priority filters > include_external_user_ids + channel 'push' > included_segments > ['Subscribed Users']; OneSignal REST v1 with retries (Basic fallback). Dev: Vite middleware; prod: static dist + SPA fallback.
- Scheduled/recurring dispatch is CLIENT-side (ManageNotifications on load/manual; weekly dedupe by ISO week key) — known limitation.

## 9. Known issues to eliminate (binding)

1. Two parallel level systems: utils/levels.ts (5 tiers, points-based) vs lib/gamification.ts (12 tiers, XP-based); duplicated ComputedLevelInfo + calculateDeaconLevel exports.
2. Stale type defs: AfetqadAssignment, AttendanceRecord.activityId vs activityTypeId, groups.settings.defaultAudience missing ("types.ts is frozen" comment, `as any` casts).
3. Firebase Web API key hardcoded in 3 files.
4. alert()/confirm() mixed with toast pattern.
5. Scheduler client-side only.
6. GH Pages cannot host /api → push silently unavailable on Pages-hosting (needs separate server host).
7. Monolith components (ChorusAdminDashboard 2396 LN etc.) + duplicated helpers (MONTH_NAMES_AR, role labels, password gen, relative time) across files.
8. No-op "forgot password" button.
9. Firestore rules not groupId-scoped (client-side isolation only).
10. Unused deps: react-onesignal, @google/genai, getAnalytics unconditional, messaging imported-but-unused, motion/recharts sparse.
11. chorus_groups legacy mirror kept read-only.
12. Stale @ts-ignore on ChorusAdminDashboard import in Home.tsx.
13. RegistrationRequest collection doubles as activity-request AND public-signup shapes.
14. Login remember-me is cosmetic only.

## 10. Config

- Firebase projectId `stmary-5a276`; config in src/lib/firebase.ts (+ mirrored in firebase-applet-config.json / firebase-blueprint.json).
- .env: ONESIGNAL_REST_API_KEY (gitignored; never print/commit). .env.example keys: GEMINI_API_KEY, APP_URL, ONESIGNAL_REST_API_KEY.
- PWA: VitePWA registerType 'prompt', manifest (تطبيق الشمامسة, standalone, rtl, ar, 192/512 icons), Workbox importScripts OneSignal SW, navigateFallbackDenylist /api, max cache 5MB, base './', registerSW immediate:false, theme-color #4338ca.
- Deploy: .github/workflows/deploy.yml → GH Pages from ./dist on push main/master.
