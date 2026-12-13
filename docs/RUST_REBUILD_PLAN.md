# RUST REBUILD PLAN — تطبيق الشمامسة (Surgical-Grade, v2.1-FINAL)
**Project:** StMary Deacons Choir Management System → full Rust rebuild
**Companion binding document:** `APP_INVENTORY.md` (feature ground truth extracted from the live React app)
**Changelog:** v1.0 → v2.0 integrated ALL findings from 5 parallel reviewers (R1 architecture/R-risk, R2 data/security, R3 UX/gamification, R4 parity, R5 quality/simplicity). v2.0 → v2.1 integrated all re-review findings (RR1 integration, RR2 executability, RR3 completeness: DONE-WHEN fixes, enumerated B1 controls, DIFFERENCES.md ownership, demo dataset manifest, conformance harness ownership, Dioxus contingency procedure, 15-screen visual gate, afteqad revert field-fix, line-gate scope, port sources, push banner + 8 parity micro-gaps).

---

## ملخص تنفيذي (Arabic Executive Summary)

إعادة بناء كاملة لتطبيق الشمامسة بلغة Rust: واجهة **Leptos** (WebAssembly)، خادم إشعارات **Axum**، ونواة منطق **stmary-core** باختبارات كاملة. تكاملات Firebase وOneSignal تبقى طبقة JavaScript رقيقة مُصرَّح بها. نفس قاعدة Firestore (صفر ترحيل)، نفس الأدوار والاصطلاحات. موروث حرفياً: سلّم المستويات الـ12 الحالي بألقابه وألوانه، فهرس الشارات الـ12، الرُتب (برونزي→ماسي)، وخوارزمية الالتزام. مضاف للإبهار: مراسم ترقية ذهبية، ثيم أعياد قبطية موسمية، حلقات إتقان الألحان، هدف خورس جماعي، ومسار تقدم الشارات — فوق قشرة "Cosmic Glass" الزجاجية. كل الأخطاء المعروفة الـ14 معالجة في جدول الإبادة §2. تسليم: مستودع `stmary-rs` نظيف + ZIP.

---

## 0. Mission & Success Criteria (binding)

Rebuild the ENTIRE application in Rust with three crates (core / web / server), keeping only a thin, sanctioned JS integration layer for Firebase (Auth + Firestore) and OneSignal Web SDK, plus the PWA service worker (infrastructure).

**Definition of 100/100 (all must be true at delivery):**
1. `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (host) AND `cargo clippy -p stmary-web --all-targets --target wasm32-unknown-unknown -- -D warnings` clean (wasm).
2. `cargo test --workspace` green (core logic coverage: 100% of pub fns in gamification/timeutil/ids/points/translit/passwords/csv/validate/roles have ≥1 assertion; model/strings are data — covered by §11.5 parity audit).
3. `trunk build --release` produces working `dist/` (wasm ≤ 3 MB raw / ≤ 1 MB gz); `scripts/verify.sh` exits 0 end-to-end.
4. Route-parity table (§7) fully green vs APP_INVENTORY §2; Firestore conventions §5 byte-compatible.
5. All 14 known issues (APP_INVENTORY §9) eliminated per §2 (each row verifiable, artifact-named).
6. UI: Arabic RTL "Cosmic Glass" (§8) + gamification (§9) implemented; demo-mode visual verification passes screenshot review of exactly the 15 screens listed in §11.4.
7. Zero unwrap/expect anywhere outside tests: enforced by crate-level `#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::unimplemented))]` in each crate root (no exceptions — init included). Zero TODO/FIXME/XXX. Zero secrets (`ONESIGNAL_REST_API_KEY` env-only).
8. Terminology: zero "مجموعة" in all Rust/JS sources (gate = `rg` over `crates/` + `assets/` per §11.6 — docs copies of this plan exempt).
9. Khorus preset: chorus_11/12/13 with per-khorus admin + خدام editable at runtime, bootstrap NEVER overwrites existing docs (§6).
10. Delivered: clean ZIP (no target/, no .env, no secrets) + README (Arabic-first) + docs + CI workflow.

## 1. Architecture

### 1.1 Workspace layout (directory `stmary-rs/`)

```
stmary-rs/
├── Cargo.toml                    # workspace members = crates/*; resolver = "2"
├── rust-toolchain.toml            # pin stable 1.100.x; targets = ["wasm32-unknown-unknown"]
├── .gitignore, .env.example, README.md (Arabic-first), scripts/{build.sh, verify.sh, serve-demo.sh}
├── docs/                          # RUST_REBUILD_PLAN.md, APP_INVENTORY.md, DEPLOYMENT.md, DIFFERENCES.md,
│                                 # shim-conformance.html (dev-only; gate = demo-shim run), screenshots/
├── firestore.rules               # byte-identical port of current rules (deployable)
├── firestore.rules.proposal       # documented hardening proposal (NOT auto-deployed)
├── .github/workflows/deploy.yml  # on push main: checkout → Swatinem/rust-cache → fmt+clippy(host+wasm)+test →
│                                 # prebuilt trunk build → upload-pages-artifact → deploy-pages
├── crates/
│   ├── stmary-core/              # PURE domain logic; std only; no I/O, no async, no wasm deps
│   │   └── src/{lib.rs, roles.rs, gamification.rs, timeutil.rs, ids.rs, translit.rs, passwords.rs,
│   │             csv.rs, points.rs, strings.rs, validate.rs, model/ (mod.rs + per-domain modules)}
│   ├── stmary-web/               # Leptos CSR → wasm32-unknown-unknown
│   │   ├── Cargo.toml (crate-type cdylib+rlib; leptos default-features=false, features=["csr"])
│   │   ├── index.html            # critical CSS + Arabic splash, fonts preconnect+preload, OneSignal snippet, SW registration, shim load, #app root
│   │   ├── Trunk.toml
│   │   ├── assets/               # firebase-shim.js (≤300 LN), demo-shim.js + demo-data.js (≤500 LN combined),
│   │   │                         # firebase-config.json, manifest.webmanifest, sw.js (placeholder in B1, real in F),
│   │   │                         # offline.html, icons/ (192/512/maskable), favicon.svg
│   │   └── src/
│   │       ├── main.rs           # mount + global error boundary + splash removal
│   │       ├── app.rs            # App component: providers + router + shell
│   │       ├── router.rs         # leptos_router hash mode (mandated; §3.4)
│   │       ├── layout.rs         # nav shell (§7 shell row): desktop sidebar + mobile bottom-nav + sheet + bell badge
│   │       ├── interop/{mod.rs, onesignal.rs}   # §3
│   │       ├── store/{auth.rs, group.rs, toasts.rs, notifications.rs}
│   │       ├── ui/               # §8.2 kit: button, card, stat_card, table (windowed), modal, confirm_dialog,
│   │       │    toast, tabs, chip, badge, progress_ring, progress_bar, empty_state, error_state, skeleton,
│   │       │    search_input, select, date_input, avatar, icon, confetti, medals, xp_bar, level_badge,
│   │       │    streak_flame, leaderboard_row, khorus_switcher, number_display, audio_player, file_upload,
│   │       │    accordion, dropdown_menu, tooltip, sparkline, quiz_stepper, nav_shell, bottom_nav,
│   │       │    action_sheet, bell_badge, push_banner, moment overlays (rank_up.rs, welcome.rs)
│   │       ├── pages/             # §7 route map
│   │       └── styles/            # tokens.css, base.css (incl. print.css section), components.css, animations.css, utilities.css
│   └── stmary-server/           # Axum native server
│       └── src/{main.rs, routes.rs, auth_verify.rs, onesignal.rs, state.rs, config.rs, error.rs}
```

### 1.2 Crate contracts
- **stmary-core**: pure functions only (std). Level math, badges, streaks, ranks, week/month keys, doc-ID builders, username/password generators, Arabic month/weekday names, transliteration (incl. ported Coptic name dictionary from excelImport.ts), CSV parse, validation, permission matrix `can(role, Action) -> bool`. Compiles on host AND wasm (zero platform deps). Every pub fn in gamification/timeutil/ids/points/translit/passwords/csv/validate/roles has ≥1 test.
- **stmary-web**: UI + interop + stores. NO business math — imports from core.
- **stmary-server**: notification server; tests with `httpmock` (dev-dep, exempt from runtime budget).

### 1.3 Dependency budget (EXACT; any change = logged plan amendment in DIFFERENCES.md)
- core → (none).
- web → `leptos` (default-features=false, features=["csr"]), `leptos_router`, `serde`, `serde_json`, `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `web-sys`, `gloo-timers`.
- server → `axum`, `tower`, `tower-http`, `reqwest` (rustls, no default features), `serde`, `serde_json`, `tracing`, `tracing-subscriber`, `thiserror`, `tokio`. Dev-deps (exempt): `httpmock`.
- `cargo tree -d` advisory-only (printed in CI, does not fail).

### 1.4 Build & tooling
- Rust stable pinned via rust-toolchain.toml + wasm32 target.
- `trunk` + `wasm-bindgen-cli`: pinned CLI versions matching the `wasm-bindgen` crate; locally preinstalled; CI uses prebuilt release binaries + `Swatinem/rust-cache`.
- `scripts/build.sh`: `cargo fmt --all -- --check` (non-mutating) → clippy (host + wasm) → tests → trunk build --release → `cargo build --release -p stmary-server`. `scripts/serve-demo.sh`: `trunk serve` (fallback `python3 -m http.server dist -p 8080`).
- `scripts/verify.sh`: one-command PASS/FAIL (§11.6).

## 2. Known-issue annihilation table (binding; each fix verifiable, artifact-named)

| # | Known issue | Rebuild fix | Verified by |
|---|---|---|---|
| 1 | Two parallel level systems | ONE `core::gamification` binding the LIVE catalog verbatim (§9.1); legacy global `level_N` docs never read; per-khorus `${groupId}_level_${n}` overrides | grep: no second level module; tests |
| 2 | Stale type defs | `core::model.rs` matches ACTUAL fields (afetqad: deaconId=caller, targetId, status, pointsAwarded…; attendance uses activityTypeId; settings incl. defaultAudience); nested-shape modeling per §5.3 | parity audit vs code |
| 3 | Firebase web API key ×3 | single `assets/firebase-config.json` (public-by-design, documented) | grep |
| 4 | alert()/confirm() | unified toast + confirm_dialog | verify.sh grep-gate |
| 5 | Scheduler client-side only | one-time scheduled → server `send_after`; client marks `sent:true, actualSentAt` on server 2xx; recurring stays client-side (artifact: DIFFERENCES.md §scheduled) | code + DIFFERENCES grep |
| 6 | GH Pages can't host /api | typed push-send error → Arabic toast + inbox-only fallback | §11.5 parity audit |
| 7 | Monoliths + dup helpers | ≤400 lines per `*.rs` file counting all lines except `#[cfg(test)]` bodies (whole test files exempt; comments count); `assets/*.js` per-file ≤400 with firebase-shim ≤300 and demo pair ≤500 combined; single MONTH_NAMES_AR/password/relative-time | verify.sh |
| 8 | No-op forgot-password | honest modal (reset-by-staff) + real staff reset actions | §11.4 login-screen checklist |
| 9 | Rules not group-scoped | deployable rules = BYTE-IDENTICAL port; all hardening in `firestore.rules.proposal` (artifact) incl. enumerated holes: points_log self-serve create, afteqad update by any signed-in, notifications_inbox spoofed isAward, users read exposes tempPassword/phones, email-prefix re-link takeover | diff vs current rules |
| 10 | Unused deps | §1.3 budget; tree advisory | CI |
| 11 | chorus_groups mirror | dropped (never written) | grep |
| 12 | Stale @ts-ignore | clippy deny lints (§0.7) | CI |
| 13 | registration_requests dual shape | typed untagged enum + two UI tabs | §11.5 parity audit |
| 14 | remember-me cosmetic | removed | §11.4 login-screen checklist |

## 3. Interop layer (the surgical boundary)

### 3.1 `assets/firebase-shim.js` (~300 lines, plain ESM, no build step)
- Boot: `fetch('./firebase-config.json')` → initializeApp modular SDK **pinned exact version** (e.g. `12.x.y` — pin recorded in DIFFERENCES.md) → exposes `window.__FB`.
- API (all promise-based; **values cross the boundary as JSON strings** — `JSON.stringify` in JS, `serde_json::from_str` in Rust; errors are `{code, message}` objects so Rust maps `auth/*` codes to Arabic):
  - Auth: `init()`, `signIn(email,pass)`, `signUpSecondary(email,pass)` (second app instance + immediate signOut), `signOut()`, `onAuthChange(cb)`, `getIdToken()`.
  - Firestore **one-shot**: `get(collPath, opts) → {docs:[{id,data}], error}` where opts = `{wheres:[[field,op,value],…], orderBy:[field,dir], limit}` — ops passed verbatim so `'in'`/`'array-contains'` work.
  - Firestore **listeners**: `sub(collPath, opts, cb) → unsubId` AND `subDoc(docPath, cb) → unsubId` (doc-level live updates: subscription doc, watched child user doc, profile). Callbacks deliver JSON-stringified snapshots.
  - Writes: `getDoc(path)`, `setDoc(path,data,merge)`, `addDoc(path,data)` (auto-ID), `delDoc(path)`, `batch(ops:[{type:'set'|'del',path,data,merge}])`, `updateFields(path, {field: deleteSentinel…})` — deleteField supported for transfer clears.
  - Timestamps: shim converts Firestore `Timestamp` → ISO strings before crossing to Rust; all model date fields are strings (as in the live app).
- **Demo mode**: if `location.hash` starts `#/demo` or `?demo=1`, the shim boots the in-memory `demo-shim.js` seeded by `demo-data.js` (≤500 LN combined; covers edge states: empty khorus, locked badges, finalized competition, unread/recurring notifications); a demo login page offers one-click role login (password `123456`) and `#/demo?role=X` auto-login for scripted verification. No demo code paths in Rust — shim-level only. **Demo dataset manifest (binding):** 3 khoruses + `main`; 5 role users + ≥8 deacons (≥2 per khorus; one in empty khorus; one all-badges-locked; one birthday-today); ≥30 points_log over 4 weeks; ≥20 attendance_records; 3 quizzes (one already submitted); ≥1 study material × 7 subjects; subscriptions paid+unpaid; inbox unread/award/recurring; one afteqad assignment; one finalized competition; monthly_winners; registration_requests in both shapes; password `123456` for all.
- **Shim conformance harness** (`docs/shim-conformance.html`, dev-only): identical assertions (API surface, opts handling incl. `in` + orderBy+limit, error shape, unsub timing) — **gate = demo-shim run only**, authored + green as part of Stage B1 DONE-WHEN; real-shim assertions optional/read-only, only if config+network available.

### 3.2 Rust interop (`web/src/interop/mod.rs`)
- Typed wrappers returning `Result<T, InteropError>`; Arabic error map keyed on `code`. Listener guard: `Drop` → unsub (leak-proof). Async via `wasm_bindgen_futures` + `spawn_local`; callbacks update Leptos `RwSignal`s.
- Docs ↔ `core::model` via serde camelCase; unknown fields ignored; `#[serde(default)]` + `Option` everywhere (legacy-safe).

### 3.3 OneSignal & service worker
- `index.html` keeps the v16 `OneSignalDeferred` init snippet verbatim (appId, safari_web_id, notifyButton, `serviceWorkerPath:'/sw.js'`, autoResubscribe:false, allowLocalhostAsSecureOrigin:true).
- **sw.js is hand-authored runtime caching** (vite-plugin-pwa does not exist in trunk world): stale-while-revalidate same-origin assets, cache-first for `fonts.(gstatic|googleapis).com` (opaque-response tolerant), network-first navigations + offline fallback page, `importScripts('https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js')`, NO hashed-asset precache (trunk hashes are unknowable at authoring time). Explicit registration snippet in index.html (prompt-style, `immediate:false` parity).
- Rust wrapper: `login(external_id)`, `logout()`, `send_tags(map)` (tag set replicated: role, username, fullName, grade, teamId, assignedAssistantId — PII sharing with OneSignal documented in DIFFERENCES.md §onesignal-pii), `prompt_permission()`, `permission()`. Push SEND goes via OUR Axum server with graceful degradation (§2 #6).

### 3.4 Routing
- **Mandated: `leptos_router` hash mode** (`HashMatching`/hash routing supported across stable Leptos). Contingency only: if hash mode fails to compile within the first 30 minutes of Stage B1, log one amendment in DIFFERENCES.md and implement the documented fallback: `hashchange` event → `RwSignal<Route>` with param extraction (`/quizzes/:quizId`, `?add=1` query parsing for AdminDashboard deep-links), guard redirects, active-link state, initial-load resolution.
- Route table = §7 (identical paths to React app incl. `/admin/*` guards).

## 4. Auth & roles (semantics preserved exactly)

Per APP_INVENTORY §5: username-or-email login with `@deacons-app.local` suffix; Arabic error mapping (invalid-credential / too-many-requests / unauthorized-domain / network); fetchUserData with legacy re-link (username==emailPrefix → copy doc to uid); first-user bootstrap admin (empty users + `admin/{username}` doc); admin cross-check keyed by **lowercased** username or email-prefix (rules' `admin/{uid}` exists-check is dead code — keep rules byte-identical); silent admin upgrade when registered; secondary-app staff creation; parent accounts `p_<username>` + `parentOfDeaconId` + tempPassword default `123456`; browserLocal persistence.
- **Preserved verbatim with known holes documented** (DIFFERENCES.md §security-holes): email-prefix re-link + admin-collection collision ⇒ potential takeover path; OneSignal tags PII.
- Route guards: ProtectedRoute (auth + auto-assign missing `groupId`→`main`), AdminRoute (admin|assistant|chorus_admin, forbidden toast→redirect); permission matrix centralized `core::roles::can(role, Action)`.

## 5. Data & compat rules (binding)

### 5.1 Conventions
- Zero schema changes: collections, fields, camelCase, doc-ID builders exactly as APP_INVENTORY §4. `core::ids.rs` builds ONLY the five deterministic conventions: `${deaconId}_${activityTypeId}_${date}` (attendance), `att_pt_${deaconId}_${activityId}_${date}`, `sub_points_${deaconId}_${monthKey}`, `afteqad_reward_${assignmentId}_${TARGETDeaconId}` (doc's `deaconId` = caller; revert via stored `pointsLogId` + write `pointsAwarded:false; pointsAwardedAt/pointsLogId/awardedPoints/attendanceDate:null`), `${quizId}_${deaconId}` (submissions). **Auto-ID collections** (notifications_inbox, notifications, notifications_scheduled, recurring_notifications, registration_requests, study_materials, home_visits, monthly_winners, manual points_log, quiz-reward points_log, group_competitions, group_competition_participants, teams, areas, activity_types creation as in live app) use Firestore `addDoc` random IDs — core never generates IDs for these.
- Manual points_log entries: `{deaconId, reason, points±, date, addedBy, monthKey, source:'manual', activityTypeId:'manual', groupId}` via addDoc; undo = delete doc.
- All dates from `core::timeutil` (local "YYYY-MM-DD", ISO-Z datetime, monthKey "YYYY-MM", Friday-based liturgical weekKey, ISO week key "YYYY-Wnn" for recurring dedupe). Tests: leap years, year boundary, Fri/Sat/Sun anchors, tz-free math.
- Reads tolerate legacy: `#[serde(default)]`, Option, unknown-ignored. `main` fallback + deprecated chorus_9/10/14 cleanup preserved (idempotent, §6).

### 5.2 Write-path semantics (byte-parity)
- **Points write**: award → write points_log doc + refresh user.totalXP/currentLevel cache (computed from points_log, see §9.1). **Revert = pure deletion** of the deterministic points_log doc (+ afetqad field-nulls); compensating negative entries are NEVER written.
- **notifications_inbox write shapes replicate per-source field sets exactly** (notificationHelper/scheduler/recurring writes historically omit `groupId` — existing visibility quirk preserved and documented in DIFFERENCES.md §inbox-groupid; unread badge subscribes `userId+read` only; inbox page queries `userId+groupId` — on composite-index-missing error, **improvement (marked, DIFFERENCES.md §inbox-retry):** retry without groupId filter).
- **registration_requests approval write-back** (verbatim): `{status:'approved', approvedUserId, reviewedAt, reviewedBy, groupId}` + provisioned auth account with 6-digit temp password; username = sanitized-ASCII fullName else `deacon`+phone-suffix; reject = `{status:'rejected', reviewedAt/By}` + optional WhatsApp `wa.me` deep-link message incl. reason.
- **users.totalXP/currentLevel are derived cache**: reads never trust them for the viewed self — XP computed from points_log (`computeTotalXP` parity: sum of positive entries); cache used only as fallback for other deacons whose logs aren't loaded; cache refreshed on dashboard render (legacy users missing the field ⇒ computed).

### 5.3 Nested-shape modeling (serde)
- `quizzes.questions[]`: `#[serde(tag="type", rename_all="snake_case")]` enum with per-variant fields (single_choice/multiple_choice/true_false/audio_identify/text_short; options, correctOptionIds, points, timerSeconds, explanation).
- `quiz_submissions.answers`: `HashMap<String, serde_json::Value>` (loose, matching live `{}` map).
- `groups.settings`, `group_competitions.categoryWeights`, `finalizedRankings[]`: explicit typed Rust structs.
- afetqad fields per ACTUAL doc (caller `deaconId` etc.) — never the stale types.ts shape.

## 6. Khorus preset (binding)

- **Bootstrap (idempotent, staff login) — CREATE-IF-MISSING ONLY**: `getDoc` first; `setDoc(merge)` ONLY when the doc is absent (then full doc incl. empty adminIds/servantIds/adminNames/servantNames); **existing chorus_11/12/13 docs are NEVER overwritten** (name/color/settings/adminIds/servantIds edits by admins survive). Preset content: chorus_11 الخورس الحادي عشر #3B82F6 dove, chorus_12 الثاني عشر #8B5CF6, chorus_13 الثالث عشر #EC4899; order 11/12/13; settings {30 EGP, 300, 50, competitions on}; `defaultAudience` NOT written at bootstrap (lazy 'all' default parity). Deprecated chorus_9/10/14 deleted when unreferenced. `main` ensured, hidden unless sole group. (Intentional deviation from live initDefaultChoruses merge-overwrite — recorded in DIFFERENCES.md §bootstrap.)
- **Staff assignment — one core fn `assign_khorus_staff()`** used by BOTH UIs (ManageGroups admin editor + ChorusAdminDashboard servants tab, chorus_admin limited to own khoruses): atomically batch-writes group `adminIds/servantIds` + denormalized `adminNames/servantNames` + user `assignedGroupIds`/`adminOfGroupIds`. (Unification of the two live divergent paths — DIFFERENCES.md §staff-assign.)
- ManageGroups: per-khorus editor (rename, color, icon, settings), two multi-selects (أدمن الخورس / الخدام), bootstrap-3 button, per-khorus derived member counts (live queries, no stored counts), deactivate, new-khorus creation.
- KhorusSwitcher: colored chips + derived counts (enhancement, marked), hides `main` unless sole group.

## 7. Route parity table (screen map → Leptos components; behaviors binding)

**Shell (parity-binding, most-used surface):** desktop 260px sidebar (3 collapsible admin groups: الخدمة اليومية / إعداد الخورس / أدوات إضافية, auto-open when sub-route active) + top bar (unread bell badge cap "9+", role badge, logout); mobile sticky header + 5-item bottom nav (incl. notifications w/ badge) + slide-up full-nav sheet (max-h 80vh, safe-area aware); ProtectedRoute + AdminRoute guards.

| Route | Page module(s) | Key behaviors (binding) |
|---|---|---|
| /login | login.rs | username/email+password, Arabic errors, forgot-password modal (§2#8) |
| / | home.rs → role dispatch | per §4 |
| /notifications | notifications.rs | live sub userId+groupId (+ composite-index fallback retry), filters all/unread+color, mark read/mark-all (batch), delete read/single (confirm), award-styled cards |
| /profile | profile.rs | own edit (photo → 280×280 @0.75 JPEG base64, phones), `?userId=` view-others, JSON export = `{exportedAt, exportedBy, profile, inbox, points_log}` (own data only), filename `my-data_<name>_<date>.json` |
| /study | study.rs | 7 subjects (+targetStage field & per-item stage chip), filter chips, audio player (Arabic labels, seek/speed), CRUD staff, inline content accordion, order |
| /quizzes (+/create, /:id, /:id/results) | quiz/*.rs | manager list; builder (5 question types, timerSeconds, options grid, shuffle/showResults/showCorrectAnswers/allowRetake/startDate-endDate window, passingPercentage default 60, timeLimitMinutes default 15, auto totalPoints, active:true, createdBy, pointsReward); taker (timer, quiz_stepper progress dots, jumps-to-results if submitted & !allowRetake); results (mine vs staff-all views, sortable table, pass-rate & avg, CSV; NO histogram — removed) |
| /admin/attendance | admin/attendance.rs | FastAttendance parity: activity+date pickers (quick mode قداس الأحد), assistant filter, search, **optimistic one-tap toggle** (instant visual, batch resolve, revert+shake+toast on error, 300ms undo snackbar), toggle semantics per inventory §7 (record+points+afteqad reward; off = revert all), bulk, 4-week sparkline |
| /admin/users | admin/users.rs | CRUD all roles, secondary-app creation, reveal/copy credentials, reset password (random 10-char), parent generator (ALL), CSV/paste import with ported Coptic transliteration dictionary (~80 entries), skip-taken/skip-auth-exists/import-log/download-credentials, username uniqueness, role/group filters |
| /admin/requests | admin/requests.rs | two tabs (activity/join); approve → credentials banner (10s) + provisioned account (6-digit pw, WhatsApp share); reject w/ reason + optional wa.me link; bulk |
| /admin/subscriptions | admin/subscriptions.rs | month grid, toggle paid (+points award +notifications; writes `recordedBy`(uid)+`recordedByName`), notes, CSV (BOM + Arabic filename, column مسجل الدفع), group-scoped amount/points editor (writes settings + system-settings fallback) |
| /admin/points | admin/points.rs | ±points w/ reason, quick keypad, live log, undo (= delete doc) |
| /admin/notifications | admin/notifications.rs | instant/scheduled/recurring tabs; targeting (all/deacons/parents/specific); **scheduled → server send_after + client writes sent:true/actualSentAt on 2xx** (§2#5); recurring weekly dedupe (client) |
| /admin/groups | admin/groups.rs | §6 |
| /admin/activities, /levels, /teams, /areas | respective | activities: CRUD + seed-defaults button (القداس 100/الحصة 80/العشية 50/التسبحة 50/نشاط آخر 10+approval) + copy-from-group modal (skips same-name); levels = per-khorus `${groupId}_level_${n}` ladder editor (minPoints→XP threshold; empty ⇒ default 12-tier); teams: CRUD + delete-with-members → member-relocation dialog (batch `users.teamId` rewrite to destination + destination `memberIds` update, or clear); areas: CRUD + inline rename |
| /admin/competitions | admin/competitions.rs | create/edit, scoringMode sum\|average_per_deacon, live standings bars (CSS, khorus accents), finalize rankings |
| /admin/chorus | dashboard/chorus_admin.rs | 8 tabs parity (deacons/attendance/subscriptions/servants/study/quizzes/leaderboard/broadcast) ≤400 LN/component via shared kit; broadcast: audience resolve deacons/parents (parentOfDeaconId + legacy `p_<username>` fallback)/all=union; push data `{type:'chorus_broadcast',groupId,audience}`; per-recipient notifications_inbox writes; partial-failure count message; log to `notifications` collection |
| /admin/hall-of-fame | admin/hall_of_fame.rs | compute monthly top-3 (`monthly_winners` doc: top3[], declaredBy=group name), podium+medals, mass congratulate = **push-only parity** (inbox optional enhancement, DIFFERENCES), inter-group mode reads all monthly_winners without groupId filter |
| /admin/afetqad | admin/afetqad.rs | Friday weekKey; auto-import absentees, clone week, reset, toggle call done, call points award, home visits log |
| /admin/reports | admin/reports.rs | per-activity & per-deacon monthly, print stylesheet, CSV |
| dashboards | dashboard/*.rs | **DeaconDashboard = 6 tabs parity** (نقاطي hero / الحضور / الاختبارات / المواد / المتصدرون podium+top-10 / المسابقات read-only standings) + afetqad mark-done + activity-request submit. **ParentDashboard = 5 tabs parity** (نقاط ابنك month-filter / الحضور 8-week rate / الاشتراك history / الاختبارات / المتصدرون) + hero stats. **AssistantDashboard = 4 tabs parity** (attendance bulk/subscriptions/points/stats) + reminder push. **AdminDashboard = SIMPLIFIED per user request**: 4 stat cards, 6 quick actions (incl. `?add=1` deep-link), alert row (unpaid / 14-day inactive / pending — each deep-linked), header khorus chips, members table (attendance-today & paid columns, role filter default deacon, search, 100-row cap, per-row: khorus transfer select + reveal/copy + reset + edit), birthdays (today/upcoming-7, inbox doc type 'birthday' Cake + **25 pts** + once-per-session guard), recent activity feed, top-3 XP |

**Transfer feature (explicit user requirement):** one-click khorus `<select>` per member row + in edit dialog. Batch: `user.groupId` = new; deleteField() clears teamId/areaId (+ assignedAssistantId — improvement, marked); move all `parentOfDeaconId` docs; transfer inbox notification to member (khorus-colored, content w/ khorus name); if member is staff: remove from old `groups.adminIds/servantIds`, rewrite `assignedGroupIds`. History (points_log/attendance/subscriptions rows) intentionally keeps original groupId (documented). NO group-doc count writes (counts always derived). Router parses `?add=1` (§3.4).

## 8. UI/UX design system (the wow — target 100/100)

### 8.1 Design language: "Cosmic Glass" (evolution of the live dark cosmic)
- Palette (tokens.css): bg gradient `#0b1026→#141031→#1a1035`; glass surface `rgba(255,255,255,.05)` + `backdrop-blur(14px)` + 1px `rgba(255,255,255,.09)` border; text `#eef0ff` / muted `#a9b1d6`; accent indigo `#6366f1`→violet `#8b5cf6` gradient; success `#34d399`, gold `#f5c242`, danger `#f87171`; per-khorus accent = khorus.color drives `--khorus` var (chips, gradients, glows). Signature identity bits preserved: gold focus ring (2px), gold `::selection`, violet gradient scrollbar.
- Type: Tajawal 400/500 body + Cairo 600/800 headings, Google Fonts **preconnected + preloaded woff2** (arabic,latin subsets), fallback `"Tajawal","Cairo","Noto Sans Arabic",system-ui`; Western digits + `font-variant-numeric: tabular-nums` on all numeric displays; type scale 12/14/16/20/24/32/40px.
- Background FX: 2 slow aurora blobs (30s) + 3-layer starfield; `prefers-reduced-motion` off switch.
- Motion: RTL-logical geometry only — logical properties (`inset-inline-start`, `margin-inline`) everywhere; direction-agnostic keyframes (scale/opacity) or documented `.rtl-flip`; progress/standing bars fill from inline-start; toasts slide in from inline-end; staggered reveal 30ms/item (first 10); card hover lift 2px; button ripple; modal scale-fade 150ms; count-up 600ms ease-out (rAF; instant snap under reduced-motion).
- Bidi: all LTR tokens (emails, usernames, phones, dates) render with `dir="ltr"` + `unicode-bidi:isolate` utility (template convention in strings.rs); verified in §11.4.

### 8.2 Component kit (Leptos `ui/`; all RTL-first, focus-visible rings, ≥44×44 touch targets)
Button (primary gradient/soft/ghost/danger/icon; ripple), Card, StatCard (icon, count-up, delta chip), Table (sticky header, row hover, windowed/paginated for 100+ rows), Modal (focus trap, mobile full-bleed sheet ≤480px), ConfirmDialog, Toast (4 colors, queue max 3, dedupe, award-toasts sticky), Tabs (animated underline), Chip, Badge, ProgressRing, ProgressBar, EmptyState (SVG + Arabic hint + action), ErrorState (failed load → retry card), Skeleton (shimmer — which screens: every list/table first-load), SearchInput (debounced 300ms), Select, DateInput (Arabic weekdays), Avatar (initials on khorus gradient / base64), Icon (~40 inline SVGs, currentColor), Confetti (CSS particles, colors from live fireConfetti), Medal (gold/silver/bronze + shine sweep), LevelBadge (shield + level color), StreakFlame, XPBar, LeaderboardRow (rank medal, me-highlight), KhorusSwitcher, NumberDisplay (tabular-nums, thin grouping `10,000`), AudioPlayer (Arabic labels, seek/speed), FileUpload (photo→base64, audio/attachments), Accordion, DropdownMenu (row actions), Tooltip, Sparkline (4-week), QuizStepper (answered dots), NavShell/BottomNav/ActionSheet, BellBadge (count pop animation), PushBanner (opt-in prompt: hidden if permission granted; dismiss → localStorage `push_banner_dismissed_at`, 48h suppression; re-eval on permission change; iOS home-screen guidance), moment overlays (RankUp golden ceremony, Welcome).

### 8.3 CSS architecture (~1400 lines, zero frameworks)
tokens.css, base.css (reset, RTL, type, scrollbar, selection, print section: white bg, `.no-print`), components.css, animations.css (incl. reduced-motion overrides), utilities.css. Loaded via index.html `<link>`; trunk copies.

### 8.4 PWA & devices
viewport `width=device-width, initial-scale=1` (zoomable — fixes live a11y bug); `env(safe-area-inset-*)` on bottom-nav/toasts/modals; `black-translucent` status bar; per-khorus `theme-color` meta; splash: inline critical CSS + static Arabic splash "جارٍ تحميل تطبيق الشمامسة…" + CSS spinner, removed on mount; TTI budget ≤ 3s on 2× throttle, no-FOIT (§11.2); manifest.webmanifest (name تطبيق الشمامسة, standalone, rtl, ar, 192/512/maskable icons); hand-authored sw.js per §3.3; tablets ≥768px keep sidebar, hide bottom-nav; landscape ≥640px height note.

### 8.5 State matrix (per component)
default / hover / active / focus-visible (gold ring 2px) / disabled (opacity .45, no shadow) / loading (skeleton) / error — table maintained in components.css comments; contrast rule: khorus accents never used for body text <18px bold (AA); automated AA spot-check of 5 token pairs in §11.4.

## 9. Gamification (unified — legacy-bound, 100/100)

### 9.1 Core model (binds the LIVE catalog VERBATIM — legacy progress is sacred)
- `LEVEL_PROGRESSION` ported exactly: 12 tiers — مبتدئ 0 #94A3B8, طالب 100 #10B981, متعلم 300 #0EA5E9, خادم صغير 600 #06B6D4, مرتل 1000 #8B5CF6, قارئ 1500 #A855F7, إبسلمس 2200 #D946EF, أغنسطس 3000 #EC4899, إشمعن رشاهد 4000 #F43F5E, شماس 5500 #F59E0B, شماس رئيسي 7500 #F5C242 (هالة ذهبية), كاهن فخري 10000 #FFD700 (هالة ملكية) — with icons+perks.
- `BADGES` ported exactly (12): first_attendance البداية المباركة +50 / streak_7 أسبوع الإلتزام +100 / streak_30 شهر الوفاء +300 / perfect_quiz العقل المستنير +150 / quiz_master فقيه الكنيسة +250 / subscription_3m المتشبع بالروح +100 / top_3_month منصة الشرف +200 / help_others الراعي الأمين +150 / hymns_master مرنم الكنيسة +200 / level_5 المرتل الصاعد +100 / level_10 الشماس الكامل +500 / birthday_greeted القلب الدافئ +25 — each w/ description, requirement, color, icon; `checkUnlockedBadges(ctx)` ported with same thresholds.
- Ranks: bronze(≤3)/silver(≤5)/gold(≤7)/platinum(≤9)/diamond + getRankInfo (برونزي/فضي/ذهبي/بلاتيني/ماسي + glow colors) — LevelBadge aura detail.
- Streaks: `computeStreak` ported (unique sorted dates, 14-day TOLERANCE, current-from-latest, longest run, reset if stale >14d).
- XP: computed from points_log positives (computeTotalXP parity) — §5.2; one-time login backfill: user.totalXP missing → compute & cache write.
- Per-khorus override: query `levels` where groupId==; ids `${groupId}_level_${n}`; empty ⇒ default ladder; legacy global `level_N` docs never read/written.
- ONE write path: `core::points::plan_award/plan_revert` + web writes per §5.2; badge unlock check on every award; notifications to deacon AND linked parent (notificationHelper parity).

### 9.2 DeaconDashboard hero (wow centerpiece — must EXCEED the live app)
Live parity layer (avatar w/ rank-glow orb + pulse rings, gradient stat tiles, badge grid locked/unlocked, podium, staggered reveals, confetti, birthday banner) PLUS five upgrades: (a) **rank-up ceremony** — 2.5s golden overlay, level title reveal, halo particles, replayable from profile; (b) **seasonal Coptic theming** — feast/fast computed in `core::timeutil` (Nativity/Resurrection/fast tint on aurora + icon + greeting); (c) **hymn-mastery progress rings** per the 7 study subjects; (d) **khorus collective monthly goal bar** — khorus attendance % target, shared celebration; (e) **badge-progress tracker** — locked badges show requirement + live % progress + "next badge" widget + 12-tier roadmap timeline.

### 9.3 Moment scripts (emotional design)
first login → welcome hero overlay + first-badge teaser; rank-up → ceremony (a); transfer → next-view banner "أهلاً بك في خورس X" (khorus gradient); monthly winner → podium landing from push; badge unlock → confetti + gold toast + inbox award.

## 10. Server (stmary-server, Axum) spec

### 10.1 Endpoints
- `POST /api/onesignal/push` — contract identical to live server.ts: body {headings?, contents, url?, data?, targeting?, send_after? (ISO — one-time scheduled; passes to OneSignal)}; auth Bearer firebase-id-token → identitytoolkit `accounts:lookup` (FIREBASE_API_KEY env; 401 on fail); 503 JSON Arabic error if ONESIGNAL_REST_API_KEY unset; OneSignal REST v1 Basic auth, app_id from env; targeting priority filters > include_external_user_ids+channel 'push' > included_segments > ['Subscribed Users']; ios_badgeType Increase/1; 2 retries backoff; 429/5xx → 502 Arabic JSON.
- `GET /healthz`. Static: `--static` flag, SPA fallback, `/api` excluded, no-cache index/sw.js.
- Rate limit: **fixed-window counter**, `HashMap<IpAddr,(count,u64 minute)>` behind Mutex, prune-on-tick, 20/min/IP on push route; client IP = first hop of `X-Forwarded-For` (reverse-proxy aware) else socket addr; forwarded-header test included.
- Config env: PORT, ONESIGNAL_REST_API_KEY, ONESIGNAL_APP_ID, FIREBASE_API_KEY, STATIC_DIR. tracing-subscriber; never logs tokens/keys.
- Tests (httpmock dev-dep): valid push, invalid token, missing key, OneSignal failure, send_after pass-through, rate limit + XFF.

### 10.2 Dockerfile (multi-stage cargo build) + docs/DEPLOYMENT.md (Arabic/English: Pages frontend + Render/Fly/VPS server, ONESIGNAL_APP_ID public note, .env table).

### 10.3 Rules
Deployable `firestore.rules` = **byte-identical** port of current rules. `firestore.rules.proposal` = documented hardening (group scoping analysis, N-reads cost warnings, enumerated holes: points_log self-serve create by deacons (quiz path), afteqad update by any signed-in, notifications_inbox spoofed isAward, users read exposes tempPassword/phones to all signed-in, email-prefix re-link takeover). Manual deploy only — DEPLOYMENT.md §rules-deploy.

## 11. Verification & quality gates

### 11.1 Static gates
fmt; clippy -D warnings host + wasm; `cargo test --workspace`; crate-level lint denies (§0.7); every stage touching stmary-web ends with `cargo check -p stmary-web --target wasm32-unknown-unknown`; each stage ends with a git commit tagged `stage-<id>` per §12 labels (stage-b1, stage-d2, …) (handoff = committed repo state).

### 11.2 WASM & load gates
trunk build --release; dist complete; wasm ≤3MB/≤1MB gz; SW registers & controls `/`; splash + TTI ≤3s (2× throttle), no-FOIT.

### 11.3 Server gates
release build; tests green; /healthz 200; Dockerfile builds.

### 11.4 Visual verification (mandatory; tool = headless browser screenshots via sandbox `agent-browser`)
Demo-mode served locally; demo login page (5 role buttons) + `#/demo?role=X` auto-login. Exactly these 15 screens: /login, deacon dashboard hero, parent dashboard, assistant dashboard, chorus-admin dashboard, notifications, profile, study, quiz list, quiz taker, admin dashboard, admin attendance, admin users, admin groups (khorus editor), hall-of-fame podium. (Optional: leaderboard/competitions screenshots may be added; they are never part of the 15-screen gate.) Pass = zero console errors + checklist per screen (RTL, fonts, no overflow, no tofu, bidi tokens, animations present, AA spot-check 5 pairs, print render of reports page). Screenshots → docs/screenshots/.

### 11.5 Parity audit
Dedicated agent diffs §7 + §5/§6 + shell vs APP_INVENTORY + live code; zero drift outside DIFFERENCES.md entries; annihilation rows artifact-grepped.

### 11.6 `scripts/verify.sh` (single PASS/FAIL; exact checks)
fmt-check; clippy host+wasm; test; trunk build; wasm size; dist completeness (= index.html, wasm, assets/, manifest, sw.js, offline.html present); `rg -n "مجموعة" crates assets` → zero; `rg -n "\balert\(|\bconfirm\(" crates/stmary-web/src assets` → zero; secret scan `ONESIGNAL_REST_API_KEY\s*=\s*['\"]?[A-Za-z0-9_\-]{20,}` minus .env.example → zero; `TODO|FIXME|XXX` → zero; file-size gate: every `*.rs` ≤400 lines excluding `#[cfg(test)]` bodies (whole test files exempt; comments count); `assets/*.js` per-file ≤400 with demo pair ≤500 combined and firebase-shim ≤300; pub-fn test coverage list (core modules) via 30-line checker; demo-shim conformance harness: harness sets `window.__HARNESS_RESULT='PASS'`, verify.sh drives it headlessly (same tool as §11.4) and greps the value.

## 12. Execution workflow (multi-agent pipeline; no mid-run user check-ins)

**Phase R (this plan):** v1.0 → 5 reviewers → v2.0 → 3 re-reviewers (integration/executability/completeness) → v2.1 fixes (this) → final purifier (GREEN LIGHT memo) → **PLAN-FINAL (frozen)**.
**Pre-flight (before PLAN-FINAL):** Leptos smoke test in sandbox — minimal Leptos CSR app + hash routing + trunk build compiles; one retry with previous pinned leptos minor; ≤60 minutes total. If still failing: STOP and publish findings; a Dioxus switch = plan revision (§1.3/§3.4/tooling) requiring a new plan version — never an executor decision.

**Phase E (sequential execution agents; each receives PLAN-FINAL + APP_INVENTORY + committed repo; each ends with stage gates §11.1 + git tag; report ≤300 words):**
- A: workspace scaffold + rust-toolchain + scripts + **stmary-core COMPLETE** (model/ incl. §5.3 shapes, gamification §9.1 verbatim, timeutil, ids, translit dictionary, passwords, csv, points, strings, roles, validate) + full tests + create `docs/DIFFERENCES.md` (table: stage | anchor | change | reason — every stage appends on deviation; F finalizes with anchors: scheduled, inbox-groupid, inbox-retry, bootstrap, staff-assign, onesignal-pii, security-holes, firebase-pin, quiz-histogram) + copy PLAN/INVENTORY into `docs/`. **Port sources (binding):** firestore.rules ← `/home/z/my-project/repo/stmaryzag.github.io/firestore.rules` (source reference only; the deployable file is authored in stage F) — byte-identical incl. trailing newline; translit dictionary ← `src/utils/excelImport.ts` (~80 entries); Arabic login/auth-error strings + `@deacons-app.local` suffix ← `src/pages/Login.tsx` verbatim; icons = lucide-react names used in `src/**` → inline SVGs (currentColor).
- B1: firebase-shim + demo-shim/demo-data + `firebase-config.json` + interop + stores + router (hash mode decision; §3.4 contingency only) + app shell + layout (nav shell) + demo login page (5 role buttons) + placeholder `sw.js` (registration deferred to F) + `tokens.css`+`base.css` + core controls **enumerated: Button, Card, Toast, Modal, ConfirmDialog, Tabs, SearchInput, Select, EmptyState, Skeleton, NavShell, BottomNav, ActionSheet, BellBadge, Icon (nav subset)** + shim-conformance harness authored & green on demo shim.
- B2: remaining kit (all other §8.2 components incl. PushBanner + moment overlays) + `components.css`+`animations.css`+`utilities.css` + gamification widgets (Confetti/Medal/XPBar/LevelBadge/StreakFlame/LeaderboardRow/KhorusSwitcher) + splash + dev-only style-guide route `#/demo/kit` rendering the full kit.
- C: login/home dispatch + **DeaconDashboard 6-tab hero (§9.2) + moments** + ParentDashboard 5 tabs + notifications + profile.
- D1: AdminDashboard (simplified, incl. transfer + alerts + birthdays) + users (incl. import) + requests + subscriptions + points.
- D2: AssistantDashboard + ChorusAdminDashboard (8 tabs) + FastAttendance (optimistic) + notifications mgmt (scheduled server path — coded against the §10.1 contract; degradation path verified here; end-to-end verified in G) + groups (staff assignment) + activities + levels + teams + areas.
- D3: competitions + hall-of-fame + afetqad + reports + remaining admin glue.
- E1: study materials + quiz suite.
- E2: polish pass — empty/error/skeleton states audit, moment scripts wiring, seasonal theming, print styles.
- F: stmary-server + PWA assets (manifest/sw/icons) + CI workflow + README + DEPLOYMENT/DIFFERENCES + firestore.rules (+proposal).
- G: full gate loop to green (§11 all) + shim conformance + demo visual verification §11.4 + parity audit §11.5.

**Phase P (post):** post-execution purifier (runs verify.sh, audits vs plan, fixes or escalates) → delivery agent (final checks, ZIP: clean source + docs + screenshots; no target/, no .env) → last-round verify agent (fresh unzip → rebuild → gates re-run) → hand to user.

**DONE-WHEN (per stage):** A: `cargo test -p stmary-core` green, all modules compile, docs/DIFFERENCES.md exists; B1: app boots in demo mode to nav shell + demo login (trunk serve, browser check) + conformance green on demo shim; B2: `#/demo/kit` renders full kit with zero console errors; C: login, DeaconDashboard (6 tabs), ParentDashboard (5 tabs), notifications, profile all render with demo data; D1–D3: respective admin routes render under demo data + wasm check; E1: quiz flow completable in demo; E2: states audit checklist green; F: server tests green + healthz + real sw.js + offline.html + CI; G: §11.6 verify.sh PASS + 15 screenshots archived.

## 13. Risks & mitigations
| Risk | Mitigation |
|---|---|
| Leptos API drift / hash routing | pre-flight smoke test (§12); pinned leptos csr features; fallback contingency documented |
| wasm compile time (2 cores) | background builds, incremental, cargo check per stage |
| Shim API gaps | §3.1 completeness (get/sub/subDoc/batch/addDoc/deleteField) + conformance harness |
| SW regeneration (no vite-plugin-pwa) | hand-authored runtime-caching sw.js (§3.3); SW-control gate |
| CI tool cost | prebuilt trunk/wasm-bindgen-cli + rust-cache |
| Data compat drift | §5 conventions + parity audit §11.5 |
| GH Pages /api | §2#6 graceful degradation + DEPLOYMENT.md |
| Oversized stages | re-split A→G with DONE-WHEN (§12) |
| Legacy gamification regression | verbatim catalog binding §9.1 + tests |
| Rules change breaking live app | byte-identical deployable + proposal-only |
| Demo-shim divergence | conformance harness §11.6 |

## 14. Out of scope / honest differences (recorded in DIFFERENCES.md)
No data migration (same project); xlsx import → CSV + paste (dictionary ported); no analytics; no react-onesignal/Gemini/messaging analogs; recurring push stays client-triggered; remember-me removed; rules improvements proposal-only; notifications_inbox groupId write-shape quirk preserved; scheduled-push server-side one-time only; tempPassword plaintext + email-prefix re-link + OneSignal tags PII documented as known holes (rules proposal); transfer adds assignedAssistantId-clearing + staff-array cleanup + inbox notification (improvements, marked); unified staff-assign fn (improvement, marked); KhorusSwitcher counts (enhancement, marked); bootstrap create-if-missing only (intentional deviation); HallOfFame push-only parity; quiz-results histogram removed (v1 plan artifact — live has none); inbox composite-index retry (improvement); Firebase SDK exact-version pin recorded at B1; JS retained only as: firebase-shim.js, demo-shim.js, demo-data.js, sw.js, offline.html, OneSignal snippet, index.html — all hand-authored, no bundler, no Node.

## 15. Deliverables
1. `stmary-rs/` complete workspace (verify.sh PASS).
2. `stmaryzag-rust-rebuild.zip` (source + docs + workflows + screenshots; no target/, no .env, no secrets).
3. docs/: PLAN (final), INVENTORY, DEPLOYMENT (Arabic/English), DIFFERENCES (honest), plus README Arabic-first (outline: مقدمة / تشغيل سريع — `cargo install trunk-cli wasm-bindgen-cli` → `trunk serve` → افتح وضع التجربة #/demo / السكربتات: build.sh وverify.sh وserve-demo.sh / خادم الإشعارات → DEPLOYMENT.md / هيكل المستودع).
4. In-chat Arabic executive summary with links.
