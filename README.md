# تطبيق الشمامسة — إعادة البناء بلغة Rust (stmary-rs)

نظام إدارة خورس الشمامسة مُعاد بناؤه بالكامل بلغة Rust وفق خطة
`docs/RUST_REBUILD_PLAN.md` (v2.1-FINAL) ومصدر المتطلبات `docs/APP_INVENTORY.md`:
واجهة **Leptos** (WebAssembly) + خادم إشعارات **Axum** + نواة منطق **stmary-core**
(نقية، بلا أي اعتماديات منصّية) + طبقة تكامل JavaScript رقيقة ومُصرَّح بها
(Firebase + OneSignal + Service Worker). نفس قاعدة Firestore — صفر ترحيل للبيانات.

## مقدمة

- `crates/stmary-core`: نواة منطق الأعمال النقية — المستويات الـ12، الشارات الـ12،
  الرُتب، الالتزام (عتبة 14 يوماً)، مفاتيح الأسبوع/الشهر، مولّدات معرفات
  المستندات الخمسة، التحويل الصوتي للأسماء (قاموس الأقباط ~80 مدخل)، كلمات المرور،
  CSV، مصفوفة الصلاحيات، ونماذج بيانات Firestore كاملة.
- `crates/stmary-web`: واجهة Leptos بوضع CSR وتوجيه hash — كل الشاشات
  (الرئيسية، الداشبوردات الخمسة، الإدارة، الاختبارات، المواد…)
  + وضع تجربة كامل بلا شبكة (`#/demo`).
- `crates/stmary-server`: خادم Axum للإشعارات — وكيل OneSignal مع تحقق
  Firebase ID-token، حد معدل 20/دقيقة/IP، و(اختيارياً) استضافة SPA للملفات
  الثابتة (`POST /api/onesignal/push`, `GET /healthz`).
- PWA كاملة: `manifest.webmanifest` + `sw.js` (كاش تشغيلي مكتوب يدوياً)
  + `offline.html` + أيقونات 192/512/maskable.
- `firestore.rules` = نسخة **مطابقة بايت-ببايت** للقواعد الحية؛ التحصين المقترح
  في `firestore.rules.proposal` (يدوي النشر فقط).

## تشغيل سريع

```bash
# المتطلبات: Rust stable + target wasm32-unknown-unknown
rustup target add wasm32-unknown-unknown
cargo install trunk-cli wasm-bindgen-cli --version 0.2.130

# تطوير الواجهة (وضع حي/تجربة)
cd crates/stmary-web && trunk serve

# وضع التجربة (بلا شبكة ولا Firebase): افتح ثم أضف
#   #/demo            صفحة دخول التجربة بأزرار الأدوار (كلمة المرور 123456)
#   #/demo?role=X     دخول تلقائي لدور X

# خادم الإشعارات محلياً
cargo build --release -p stmary-server
PORT=3000 ONESIGNAL_APP_ID=… FIREBASE_API_KEY=… ONESIGNAL_REST_API_KEY=… \
  ./target/release/stmary-server     # جرّب: curl localhost:3000/healthz
```

## السكربتات

| السكربت | الغرض |
|---|---|
| `scripts/build.sh` | fmt-check → clippy (host + wasm) → tests → trunk release → server release |
| `scripts/verify.sh` | بوابة الجودة الكاملة (PASS/FAIL) — تتكامل تدريجياً حتى المرحلة G: `verify.sh <fmt\|clippy\|test\|trunk\|wasm-size\|dist\|grep-gates\|file-size\|pub-fn-coverage\|conformance\|all>` |
| `scripts/serve-demo.sh` | `trunk serve` مع بديل `python3 -m http.server dist -p 8080` |
| `scripts/gen_pwa_icons.py` | توليد أيقونات PWA (192/512/maskable) — cross + dove على #4338ca |

## خادم الإشعارات والنشر

راجع `docs/DEPLOYMENT.md`: نشر الواجهة على **GitHub Pages** عبر
`.github/workflows/deploy.yml`، وخادم Axum على **Render / Fly.io / VPS / Docker**
مع جدول متغيّرات البيئة الخمسة (`.env.example`)، ونشر قواعد Firestore يدوياً.
`ONESIGNAL_REST_API_KEY` سرّي ولا يُكتب أبداً في المستودع؛ أما
`ONESIGNAL_APP_ID` و`FIREBASE_API_KEY` فقيمتان عامتان بحكم التصميم.

## هيكل المستودع

```
stmary-rs/
├── Cargo.toml / rust-toolchain.toml   # workspace (crates/*) + stable + wasm32
├── Dockerfile                        # بناء متعدد المراحل لخادم الإشعارات
├── .github/workflows/deploy.yml      # CI: جودة + بناء Pages + وظيفة الخادم
├── firestore.rules(.proposal)        # القواعد القابلة للنشر (+ التحصين المقترح)
├── .env.example                      # مفاتيح خادم الإشعارات الخمسة
├── scripts/                          # build.sh / verify.sh / serve-demo.sh / gen_pwa_icons.py
├── docs/                             # الخطة + الجرد + DEPLOYMENT + DIFFERENCES + لقطات
└── crates/
    ├── stmary-core/                  # النواة النقية (المرحلة A — مكتملة)
    ├── stmary-web/                   # الواجهة Leptos CSR (B1→E2 — مكتملة)
    └── stmary-server/                # خادم Axum (المرحلة F — مكتمل)
```

> المرحلة القادمة (G): بوابة `scripts/verify.sh` كاملة + التحقق البصري
> للشاشات الـ15 + تدقيق التطابق — راجع `docs/RUST_REBUILD_PLAN.md` §12.
