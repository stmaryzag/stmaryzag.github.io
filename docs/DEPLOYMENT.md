# DEPLOYMENT — دليل النشر

> **Arabic-first.** A short English summary follows at the end.
> المعمارية: الواجهة (wasm) على **GitHub Pages**، وخادم الإشعارات **Axum**
> على أي مزوّد يستضيف عمليات لينكس (Render / Fly.io / VPS)، ونفس قاعدة
> Firestore كما هي — صفر ترحيل.

---

## 1) نشر الواجهة — GitHub Pages (تلقائي عبر CI)

1. ادفع إلى فرع `main` — سير عمل `.github/workflows/deploy.yml` يعمل تلقائياً:
   **fmt + clippy (host+wasm) + tests ←** بناء `trunk build --release ←**
   رفع `crates/stmary-web/dist` كأرتيفكت Pages ← نشر Pages.
2. جهّز المستودع مرة واحدة: **Settings → Pages → Source: GitHub Actions**.
3. نتائج البناء في `dist/`: `index.html` + `sw.js` (كاش تشغيلي مكتوب يدوياً —
   §3.3 من الخطة) + `offline.html` + `manifest.webmanifest` + `assets/icons/`.
4. مهم: GitHub Pages **لا يستطيع** استضافة `/api` (سبب معروف §2#6 من الخطة)؛
   الواجهة تتدهور بلطف — الإشعارات الفورية تتعطل ويبقى البريد الداخلي يعمل —
   إلا عند استضافة الخادم في §2 أدناه.

### تشغيل محلي للواجهة

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk-cli wasm-bindgen-cli --version 0.2.130  # أو أحدث مطابق للقفل
cd crates/stmary-web && trunk serve          # وضع التجربة: افتح #/demo
```

---

## 2) نشر خادم الإشعارات (stmary-server)

الخادم يخدم: `POST /api/onesignal/push` (تحقق Firebase + إرسال OneSignal +
حد معدل 20/دقيقة لكل IP) و`GET /healthz`، واختيارياً ملفات SPA من `STATIC_DIR`
مع `index.html`/`sw.js` بـ `Cache-Control: no-cache`.

### جدول متغيّرات البيئة

| المتغيّر | إلزامي؟ | الوصف |
|---|---|---|
| `PORT` | لا (افتراضي 3000) | منفذ الاستماع |
| `ONESIGNAL_REST_API_KEY` | **نعم** (سرّي!) | مفتاح OneSignal REST — بدون يرفض الخادم الإرسال بـ 503 |
| `ONESIGNAL_APP_ID` | نعم | معرّف التطبيق — **عام بحكم التصميم** (انظر الملاحظة أدناه) |
| `FIREBASE_API_KEY` | نعم | مفتاح Firebase Web API للمشروع `stmary-5a276` — **عام بحكم التصميم** |
| `STATIC_DIR` | لا | مجلد `dist` لو أردت للخادم أن يستضيف الواجهة أيضاً |

> **ملاحظة ONESIGNAL_APP_ID (عام بحكم التصميم):** المعرّف `a38b4e47-…`
> مضمّن أصلاً في صفحة الموقع العمومية (سنيبت OneSignal في `index.html`)
> كأي معرّف تطبيق ويب؛ كشفه ليس ثغرة. أما `ONESIGNAL_REST_API_KEY` فسرّي
> فعلاً ويجب أن يبقى في بيئة الاستضافة فقط — **لا يوضع في المستودع أبداً**.

### Docker (موصى به)

```bash
docker build -t stmary-server .
docker run -p 3000:3000 \
  -e ONESIGNAL_REST_API_KEY=... \
  -e ONESIGNAL_APP_ID=a38b4e47-cdad-4c82-8382-62d2cf71ae98 \
  -e FIREBASE_API_KEY=... \
  stmary-server
```

الملف `Dockerfile` بناء متعدد المراحل (rust:1.100 → debian:bookworm-slim)؛
لا يعتمد على OpenSSL (rustls بجذور webpki مضمّنة).

### Render

- **New → Web Service** من مستودع GitHub → بيئة **Docker**.
- أضف متغيّرات الجدول أعلاه في *Environment* (وضع `secret` للمفتاح REST).
- الصحة: نقطة `/healthz` (Health Check Path) — المنفذ 3000.

### Fly.io

```bash
fly launch --dockerfile Dockerfile --name stmary-server
fly secrets set ONESIGNAL_REST_API_KEY=... ONESIGNAL_APP_ID=... FIREBASE_API_KEY=...
fly deploy
```

### VPS (systemd مباشرة بلا Docker)

```bash
cargo build --release -p stmary-server
sudo setcap 'cap_net_bind_service=+ep' target/release/stmary-server
# وحدة systemd مثال:
# [Service]
# Environment=PORT=3000
# EnvironmentFile=/etc/stmary/server.env   (chmod 600)
# ExecStart=/opt/stmary/stmary-server
# Restart=always
```

وضع `STATIC_DIR` مفيد هنا: لو استضفت الواجهة والخادم معاً على نفس النطاق
(بلا CORS نهائياً)، اضبط `STATIC_DIR=/var/www/stmary/dist`.

---

## 3) نشر قواعد Firestore (يدوي فقط — §rules-deploy)

المستودع يحمل ملفّين:

| الملف | الدور |
|---|---|
| `firestore.rules` | **نسخة مطابقة بايت-ببايت** للقواعد الحالية — هذه هي القابلة للنشر |
| `firestore.rules.proposal` | تصليب موثّق للثغرات المعروفة — للقراءة فقط، لا يُنشر تلقائياً أبداً |

للنشر اليدوي (بعد مراجعة التغيير بعناية لأن نفس القواعد تخدم تطبيق React
القائم أيضاً):

```bash
npm i -g firebase-tools && firebase login
firebase deploy --only firestore:rules --project stmary-5a276
```

> تحذير: القواعد **ليست مقصورة على الخورس** (نطاق groupId غير مطبّق) — هذا
> قرار مقصود للحفاظ على التطابق مع الواقع الحالي؛ الثغرات الخمس الموثّقة
> (نقاط ذاتية، تحديث أفطاد مفتوح، تزييف isAward، قراءة tempPassword/الهواتف،
> إعادة ربط بادئة البريد) موجودة في `firestore.rules.proposal` مع تحليل
> تكلفة القراءات (N-reads) — أي اعتماد لها يكون قراراً يدوياً بعد اختباره.

---

## 4) فحوصات ما بعد النشر

```bash
curl -s https://<server-host>/healthz          # {"status":"ok"}
curl -s -X POST https://<server-host>/api/onesignal/push \
     -H 'content-type: application/json' -d '{}'   # بدون توكن ← 401 عربي
```

---

## English summary (short)

- **Frontend:** GitHub Pages via `.github/workflows/deploy.yml` (fmt+clippy+tests
  → trunk 0.22.2 + wasm-bindgen-cli 0.2.130 prebuilt → upload → deploy). Pages
  cannot host `/api`; push degrades gracefully until the server below is live.
- **Server (Axum):** Dockerfile (multi-stage rust:1.100 → bookworm-slim) works
  on Render (Docker env), Fly.io (`fly launch --dockerfile`), or a VPS
  (`cargo build --release -p stmary-server` + systemd). Required env:
  `ONESIGNAL_REST_API_KEY` (SECRET — never committed), `ONESIGNAL_APP_ID`
  (public by design, already embedded in the site), `FIREBASE_API_KEY` (public
  by design); optional `PORT` (3000), `STATIC_DIR` (serve dist/ + SPA).
- **Firestore rules:** deployable file is the byte-identical port; the
  hardening proposal is manual-deploy-only after review.
- **Health probe:** `GET /healthz`.
