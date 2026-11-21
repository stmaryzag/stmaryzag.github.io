# تحديثات النسخة الجديدة — نظام المجاميع المتعددة (Multi-Group PWA)

تم تحديث تطبيق الشمامسة ليدعم **عدة مجاميع (خوارس) منفصلة** داخل نفس الـ PWA، مع إصلاح شامل للأخطاء وإضافة ميزات إدارية جديدة.

---

## ما الجديد في هذه النسخة

### 1. دعم المجاميع المتعددة (Multi-Group / Multi-Khors)
- إضافة مجموعة `groups` لتسجيل كل خورس على حدة (اسم، وصف، لون، أيقونة، إعدادات).
- كل مجموعة لها قواعدها الخاصة: الأنشطة، الفرق، المناطق، المستويات، الاشتراكات، النقاط، الإشعارات.
- **عزل كامل**: لا تتسرب بيانات مجموعة إلى أخرى (يتم الفلترة بـ `groupId` في كل استعلام Firestore).
- مُبدّل المجموعة (Group Switcher) في الهيدر يسمح للإدمن/الخادم بالتبديل السريع بين المجاميع.
- زر "ترحيل البيانات القديمة" في صفحة `إدارة المجاميع` يُحدّث السجلات الموجودة ليُسند لها `groupId = main` تلقائياً.
- المستخدمون القدامى الذين ليس لديهم `groupId` يُسند لهم `'main'` تلقائياً عند تسجيل الدخول.

### 2. المسابقات الجماعية بين الخوارس (Inter-Group Competitions)
- صفحة جديدة `إدارة المسابقات الجماعية` (`/admin/competitions`).
- إنشاء مسابقة بنطاق تاريخ، مجموعات مشاركة، أنشطة محددة، وضع احتساب (sum / average_per_deacon).
- لوحة ترتيب حية لكل مسابقة مع أزرار "تحديث النتيجة" و"إنهاء وتثبيت الترتيب".
- المسابقة الجماعية **مستقلة تماماً** عن ترتيب الشمامسة داخل كل مجموعة (لا تعارض).
- تظهر بطاقة "المسابقات الجماعية" في لوحات الشماس وولي الأمر بشكل للقراءة فقط.

### 3. إصلاح شامل للأخطاء
- إزالة قاعدة Firestore catch-all (ثغرة أمنية حرجة سابقة).
- إضافة عزل group-based في `firestore.rules` + مجموعة `group_competitions` و`group_competition_participants`.
- إصلاح أخطاء silent catch في كل صفحات الإدارة (أصبحت تُظهر رسائل خطأ عربية واضحة).
- إصلاح تكرار البيانات في `AdminDashboard` (إزالة التكرار في قوائم الشمامسة، أعياد الميلاد، خريطة النقاط).
- إصلاح `selectedActivity` stale closure في `FastAttendance` عند تبديل المجموعة.
- إصلاح منع تكرار سجلات الحضور (deterministic IDs `${deaconId}_${activityId}_${date}`).
- إضافة `ErrorBoundary` للأخطاء غير المتوقعة.
- إصلاح تقرير `Subscribers` → `Subscribed Users` في إشعارات OneSignal المجدولة.
- إصلاح Promise rejections الصامتة في `ManageNotifications` (إظهار رسائل الفشل).

### 4. تحسينات لوحة الإدارة (Admin Dashboard)
- **عرض اسم المستخدم + كلمة المرور لكل حساب** في بطاقة "حسابات المجموعة" (متطلب صريح).
  - زر نسخ لكل من username وكلمة المرور.
  - زر إظهار/إخفاء لكلمة المرور.
  - زر "إعادة تعيين كلمة المرور" يُولّد كلمة مرور عشوائية جديدة ويُحدّث Firestore.
- بطاقة "آخر النشاطات" (timeline) لآخر 10 إجراءات في المجموعة.
- لوحة "تنبيهات" (شمامسة غائبون، اشتراكات غير مدفوعة، طلبات معلقة، أعياد ميلاد).
- لوحة "إجراءات سريعة" للوصول السريع لأهم الصفحات.
- بطاقات تنقل جديدة: "إدارة المجموعات" و"المسابقات الجماعية".
- إحصائيات المجموعة النشطة (عدد الحسابات، الشمامسة النشطون، الاشتراكات المدفوعة).

### 5. تحسينات إضافية
- **ManageGroups** (`/admin/groups`): إنشاء/تعديل/حذف المجاميع، إعدادات لكل مجموعة، إدارة صلاحيات المجموعات للمدراء.
- **ManageUsers**: فلترة بالمجموعة، فحص تفرد username عبر كل المجموعات، ربط `groupId` بالأهالي تلقائياً.
- **ManageTeams / ManageAreas**: فلترة بالمجموعة، نقل الأعضاء عند حذف فريق، تعديل inline، إصلاح حالات فارغة.
- **ManageActivities / ManageLevels**: فلترة بالمجموعة، نسخ الأنشطة/المستويات من مجموعة أخرى، ترتيب تلقائي للمستويات.
- **ManageNotifications**: فلترة بالمجموعة، توجيه الإشعارات لمستخدمي المجموعة فقط، معاينة قبل الإرسال.
- **ManageSubscriptions**: قراءة المبلغ/النقاط من إعدادات المجموعة، تصدير Excel، بطاقة ملخص.
- **ManageRequests**: موافقة/رفض جماعي، سبب الرفض، رابط WhatsApp، فلترة بالحالة.
- **ManageAfetqad**: نسخ جدول الأسبوع الماضي، إعادة تعيين المكالمات، شريط تقدم.
- **ManualPoints**: نقاط سريعة بنقرات، تراجع، سجل آخر النقاط.
- **FastAttendance**: تحديد الكل/إلغاء الكل، وضع سريع، sparkline لآخر 4 أسابيع لكل شماس.
- **HallOfFame**: وضع "كل المجموعات" للقراءة فقط، تهنئة جماعية، عرض الفائزين السابقين جنباً إلى جنب.
- **ComprehensiveReports**: 3 أوضاع (هذه المجموعة / كل المجموعات / مقارنة)، فلتر تاريخ، تصدير PDF/Excel.
- **DeaconDashboard / ParentDashboard**: بطاقة ترتيب في المجموعة، بطاقة المسابقات الجماعية.
- **AssistantDashboard**: إحصائيات المجموعة، تذكير دفع لكل شماس، فلترة بفريق.
- **Profile**: عرض اسم المجموعة، قائمة مجموعات المدراء، تنزيل بياناتي.
- **Notifications**: فلترة باللون/الحالة، تعليم الكل كمقروء، حذف المقروء، عرض عمر الإشعار.

---

## بنية المجموعات (Data Model)

```
groups/{groupId}                       ← مستند المجموعة نفسها
  ├─ name, description, color, icon, active, settings
  └─ settings: { monthlySubscriptionAmount, subscriptionPoints, afteqadCallPoints, enableInterGroupCompetitions }

users/{userId}                          ← groupId?: string, adminOfGroupIds?: string[]
teams/{teamId}                          ← groupId?: string
areas/{areaId}                          ← groupId?: string
activity_types/{activityId}             ← groupId?: string
levels/{levelId}                        ← groupId?: string (id = `${groupId}_level_${n}`)
subscriptions/{subId}                    ← groupId?: string
attendance_records/{recordId}           ← groupId?: string
points_log/{logId}                      ← groupId?: string, competitionId?: string
recurring_notifications/{notifId}       ← groupId?: string
afetqad_assignments/{assignmentId}      ← groupId?: string
registration_requests/{requestId}       ← groupId?: string
home_visits/{visitId}                   ← groupId?: string
monthly_winners/{winnerId}              ← groupId?: string (id = `${groupId}_${monthKey}`)
system_settings/{settingId}             ← groupId?: string
notifications_inbox/{inboxId}           ← groupId?: string

group_competitions/{competitionId}      ← مسابقة جماعية (نطاقات متعددة)
  ├─ name, description, startDate, endDate
  ├─ participatingGroupIds: string[]    (فارغ = كل المجموعات)
  ├─ scoringMode: 'sum' | 'average_per_deacon'
  ├─ includedCategories: string[]       (فارغ = كل الفئات)
  ├─ active, finalizedRankings, finalizedAt

group_competition_participants/{id}      ← id = `${competitionId}_${groupId}`
  └─ competitionId, groupId, score, lastUpdated
```

---

## نشر التحديث

### 1. نشر الكود على GitHub Pages
```bash
cd stmaryzag.github.io
git add -A
git commit -m "feat: multi-group support + inter-group competitions + admin enhancements + bug fixes"
git push origin main
```

### 2. نشر قواعد Firestore
```bash
firebase deploy --only firestore:rules
```
ملف القواعد محدّث في `firestore.rules` مع عزل group-based.

### 3. ترحيل البيانات الموجودة (مرة واحدة)
بعد نشر الكود، سجّل دخول كإدمن ثم:
1. اذهب إلى `إدارة المجموعات` (`/admin/groups`).
2. ستجد مجموعة افتراضية "الخورس الرئيسي" (id = `main`).
3. اضغط "ترحيل البيانات القديمة" على المجموعة الافتراضية.
4. سيتم إسناد `groupId: 'main'` لكل السجلات القديمة.
5. أضف المجاميع الجديدة حسب الحاجة.

### 4. إعدادات Firebase Composite Indexes
بعد النشر، عند فتح بعض الصفحات (مثل `ManageUsers`, `AssistantDashboard`, `Notifications`) قد تظهر رسالة في console تطلب إنشاء composite index. اتبع الرابط المُقدَّم في console لإنشاءه تلقائياً.

الفهارس المطلوبة:
- `users`: `(role, groupId)`, `(groupId, role)`
- `activity_types`: `(active, groupId)`
- `subscriptions`: `(monthKey, groupId)`
- `attendance_records`: `(activityId, groupId)`, `(groupId, date)`
- `points_log`: `(groupId, monthKey)`, `(deaconId, groupId)`
- `notifications_inbox`: `(userId, groupId)`

---

## الاختبار

تم اختبار الكود:
- ✅ `tsc --noEmit` (TypeScript typecheck) — صفر أخطاء
- ✅ `vite build` — نجح بدون أخطاء، PWA precache 12 entries
- ✅ Service worker مُولّد (`sw.js`)
- ✅ تشغيل خادم التطوير على المنفذ 3000
- ✅ صفحة تسجيل الدخول تُحمّل بشكل صحيح بالعربية و RTL
- ✅ كل الاستيرادات الجديدة مُسجّلة في `App.tsx`
- ✅ مسارات `/admin/groups` و`/admin/competitions` مُضافة

---

## الملفات الجديدة

```
src/lib/groups.ts                              — Helpers للمجموعات
src/contexts/GroupContext.tsx                  — React context للمجموعة النشطة
src/components/GroupSwitcher.tsx               — مُبدّل المجموعة في الهيدر
src/pages/admin/ManageGroups.tsx               — إدارة المجاميع
src/pages/admin/ManageGroupCompetitions.tsx    — إدارة المسابقات الجماعية
```

## الملفات المُعدّلة (25 ملف، +6502 سطر)

```
firestore.rules                                — عزل group-based + collection جديدة
src/types.ts                                   — إضافة Group, GroupCompetition, groupId على كل الكيانات
src/App.tsx                                    — استيراد الصفحات الجديدة + GroupProvider wrapper
src/components/AdminRoute.tsx                  — رسالة "ليس لديك صلاحية" + loading state
src/components/ProtectedRoute.tsx              — auto-assign groupId للlegacy users + retry button
src/components/layout/AppLayout.tsx            — GroupSwitcher + badge اسم المجموعة
src/pages/Home.tsx                             — GroupAwareHome + loading/error states
src/pages/Profile.tsx                          — عرض المجموعة + قائمة مجموعات المدراء + download my data
src/pages/Notifications.tsx                    — فلترة بالمجموعة + filters + bulk actions
src/pages/admin/AdminDashboard.tsx             — عرض credentials + تنبيهات + إجراءات سريعة + إصلاح تكرار
src/pages/admin/FastAttendance.tsx             — فلترة بالمجموعة + bulk + quick mode + sparkline
src/pages/admin/HallOfFame.tsx                 — inter-group mode + تهنئة جماعية
src/pages/admin/ManageActivities.tsx          — فلترة + نسخ من مجموعة أخرى + inline edit
src/pages/admin/ManageAfetqad.tsx              — فلترة + clone last week + reset calls
src/pages/admin/ManageLevels.tsx              — فلترة + auto-sort + ladder preview + validation
src/pages/admin/ManageNotifications.tsx        — إصلاح Subscribed Users + preview + per-group audience
src/pages/admin/ManageRequests.tsx             — فلترة + bulk approve/reject + WhatsApp
src/pages/admin/ManageSubscriptions.tsx        — قراءة من group settings + Excel export + summary
src/pages/admin/ManageTeams.tsx                — فلترة + inline edit + member reassignment
src/pages/admin/ManageUsers.tsx                — عرض credentials + group filter + uniqueness check
src/pages/admin/ManualPoints.tsx               — فلترة + quick keypad + undo + recent log
src/pages/admin/ComprehensiveReports.tsx      — 3 modes + date range + PDF/Excel export
src/pages/dashboard/AssistantDashboard.tsx     — group stats + reminder push + team filter
src/pages/dashboard/DeaconDashboard.tsx        — group-aware + competitions card + rank card
src/pages/dashboard/ParentDashboard.tsx        — group-aware via child + competitions card + rank card
```

---

## الافتراضات والمحدوديات

1. **إعادة تعيين كلمة المرور في Firebase Auth**: التحديث يكتب `tempPassword` في Firestore فقط (للعرض على الإدمن). إعادة تعيين كلمة المرور في Firebase Auth يتطلب Cloud Function باستخدام `admin.auth().updateUser(uid, { password })`. يُنصح بإضافة Cloud Function منفصلة لهذا الغرض.
2. **تجميع نقاط المسابقات الجماعية**: يتم client-side عبر قراءة `points_log` ضمن نطاق التاريخ. للأحجام الكبيرة (آلاف السجلات)، يُنصح بـ Cloud Function تجمّعية.
3. **الإشعارات المجدولة**: تعتمد على حلقة schedule في الخادم (`server.ts`) — يجب أن يظل خادم الإنتاج يعمل.
4. **OneSignal Web Push**: يعمل فقط على نطاق `stmaryzag.github.io` المُسجَّل في إعدادات OneSignal.

---

## تشغيل محلي

```bash
cd stmaryzag.github.io
bun install
bun run dev          # تشغيل على http://localhost:3000
bun run lint         # فحص TypeScript
bun run build        # بناء الإنتاج إلى dist/
```

متغيرات البيئة المطلوبة (في `.env`):
```
ONESIGNAL_REST_API_KEY=<your-key-here>
```
(لا تضع المفتاح في الكود المُرسل للعميل — يُستخدم فقط في `server.ts`.)
