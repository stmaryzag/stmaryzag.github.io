// ============================================================================
// firebase-shim.js — the thin, sanctioned Firebase integration layer (plan §3.1).
// Plain ESM, no build step. Installs window.__FB:
//   Auth:     init(), signIn(user, pass), signUpSecondary(email, pass), signOut(),
//             onAuthChange(cb), getIdToken()
//   Firestore: get(coll, {wheres, orderBy, limit}), sub(coll, opts, cb) -> unsubId,
//             subDoc(docPath, cb) -> unsubId, unsub(id), getDoc(path),
//             setDoc(path, data, merge), addDoc(path, data), delDoc(path),
//             batch(ops), updateFields(path, fields)
// Contract (binding): values cross the wasm boundary as JSON strings; errors are
// {code, message}; Firestore Timestamps become ISO strings. Demo mode (hash
// '#/demo' or ?demo=1) boots the in-memory demo-shim.js instead — no demo code
// paths exist in Rust. The __DELETE__ sentinel inside set-op data / updateFields
// values translates to deleteField() (transfer clears — DIFFERENCES.md
// §batch-delete-sentinel).
// ============================================================================
(() => {
  const g = typeof window !== 'undefined' ? window : globalThis;
  // Exact-version pin (DIFFERENCES.md §firebase-pin) — matches the live app.
  const SDK_VERSION = '12.18.0';
  const params = new URLSearchParams(g.location.search);
  const demo = g.location.hash.indexOf('#/demo') === 0 || params.get('demo') === '1';

  let seq = 0;
  let inner = null; // booted api (real firebase or demo)
  const unsubs = new Map(); // outer unsubId -> inner unsubscribe fn
  const pendingSubs = []; // pre-boot sub/subDoc registrations
  const pendingDocSubs = [];
  const authWatchers = new Set(); // onAuthChange callbacks (pre- and post-boot)
  const canceled = new Set(); // ids unsubscribed before boot finished

  const boot = demo
    ? import('./demo-shim.js').then((m) => m.createDemoApi())
    : bootReal();

  async function bootReal() {
    const [appM, authM, fsM] = await Promise.all([
      import('https://www.gstatic.com/firebasejs/' + SDK_VERSION + '/firebase-app.js'),
      import('https://www.gstatic.com/firebasejs/' + SDK_VERSION + '/firebase-auth.js'),
      import('https://www.gstatic.com/firebasejs/' + SDK_VERSION + '/firebase-firestore.js'),
    ]);
    const config = await fetch('firebase-config.json').then((r) => {
      if (!r.ok) throw fbErr('shim/config', 'HTTP ' + r.status);
      return r.json();
    });
    const app = appM.initializeApp(config);
    const auth = authM.getAuth(app);
    // Explicit local persistence (fixes mobile login loops — live firebase.ts).
    authM.setPersistence(auth, authM.browserLocalPersistence).catch(() => {});
    const db = fsM.getFirestore(app);
    let secondaryAuth = null;

    const buildQuery = (collPath, opts) => {
      const parts = [fsM.collection(db, collPath)];
      for (const w of (opts && opts.wheres) || []) parts.push(fsM.where(w[0], w[1], w[2]));
      if (opts && opts.orderBy) parts.push(fsM.orderBy(opts.orderBy[0], opts.orderBy[1] || 'asc'));
      if (opts && opts.limit != null) parts.push(fsM.limit(opts.limit));
      return fsM.query.apply(null, parts);
    };
    const docsJson = (snap) =>
      JSON.stringify({ docs: snap.docs.map((d) => ({ id: d.id, data: toPlain(d.data()) })) });

    return {
      async signIn(user, pass) {
        const cred = await authM
          .signInWithEmailAndPassword(auth, toEmail(user), pass)
          .catch(tag);
        return JSON.stringify({ uid: cred.user.uid, email: cred.user.email });
      },
      async signUpSecondary(email, pass) {
        if (!secondaryAuth) {
          const secApp = appM.initializeApp(config, 'stmary-secondary');
          secondaryAuth = authM.getAuth(secApp);
        }
        const cred = await authM
          .createUserWithEmailAndPassword(secondaryAuth, email, pass)
          .catch(tag);
        await authM.signOut(secondaryAuth).catch(() => {});
        return JSON.stringify({ uid: cred.user.uid, email: cred.user.email });
      },
      async signOut() { await authM.signOut(auth); },
      onAuthChange(cb) {
        return authM.onAuthStateChanged(auth, (u) =>
          cb(JSON.stringify(u ? { uid: u.uid, email: u.email } : null)));
      },
      async getIdToken() {
        const u = auth.currentUser;
        return u ? await u.getIdToken() : null;
      },
      async get(collPath, optsJson) { return docsJson(await fsM.getDocs(buildQuery(collPath, parse(optsJson)))); },
      sub(collPath, optsJson, cb, errCb) {
        const q = buildQuery(collPath, parse(optsJson));
        const next = (s) => cb(docsJson(s));
        // Optional listener-error callback (4th arg): the shim surfaces
        // onSnapshot errors (e.g. FAILED_PRECONDITION composite-index) so the
        // Rust layer can retry without the groupId filter (plan §5.2).
        if (errCb) {
          return fsM.onSnapshot(q, next, (e) =>
            errCb(JSON.stringify({ code: (e && e.code) || 'firestore/unknown', message: String((e && e.message) || e) })));
        }
        return fsM.onSnapshot(q, next);
      },
      subDoc(docPath, cb) {
        return fsM.onSnapshot(fsM.doc(db, docPath), (s) =>
          cb(JSON.stringify({ id: s.id, data: s.exists() ? toPlain(s.data()) : null })));
      },
      async getDoc(docPath) {
        const s = await fsM.getDoc(fsM.doc(db, docPath));
        return JSON.stringify({ id: s.id, data: s.exists() ? toPlain(s.data()) : null });
      },
      async setDoc(path, dataJson, merge) {
        await fsM.setDoc(fsM.doc(db, path), parse(dataJson), merge ? { merge: true } : undefined);
      },
      async addDoc(collPath, dataJson) {
        const ref = await fsM.addDoc(fsM.collection(db, collPath), parse(dataJson));
        return JSON.stringify({ id: ref.id });
      },
      async delDoc(path) { await fsM.deleteDoc(fsM.doc(db, path)); },
      async batch(opsJson) {
        const b = fsM.writeBatch(db);
        for (const op of parse(opsJson) || []) {
          if (op.type === 'set') {
            // '__DELETE__' sentinel → deleteField() (§3.1 transfer clears;
            // batch parity with updateFields — DIFFERENCES.md §batch-delete-sentinel).
            for (const k of Object.keys(op.data || {})) {
              if (op.data[k] === '__DELETE__') op.data[k] = fsM.deleteField();
            }
            b.set(fsM.doc(db, op.path), op.data, op.merge ? { merge: true } : undefined);
          } else if (op.type === 'del') {
            b.delete(fsM.doc(db, op.path));
          }
        }
        await b.commit();
      },
      async updateFields(path, fieldsJson) {
        const fields = parse(fieldsJson) || {};
        for (const k of Object.keys(fields)) {
          if (fields[k] === '__DELETE__') fields[k] = fsM.deleteField();
        }
        await fsM.updateDoc(fsM.doc(db, path), fields);
      },
    };
  }

  // ---- helpers shared by the outer adapter ---------------------------------
  function parse(json) { return json ? JSON.parse(json) : {}; }
  function toEmail(user) { return String(user).indexOf('@') === -1 ? user + '@deacons-app.local' : user; }
  function fbErr(code, message) { const e = new Error(String(message)); e.code = code; return e; }
  function tag(err) { throw err && err.code ? err : fbErr('shim/unknown', err); }
  // Firestore Timestamp -> ISO string; deep for arrays/objects.
  function toPlain(v) {
    if (v == null || typeof v !== 'object') return v === undefined ? null : v;
    if (typeof v.toMillis === 'function') return v.toDate().toISOString();
    if (Array.isArray(v)) return v.map(toPlain);
    const out = {};
    for (const k of Object.keys(v)) out[k] = toPlain(v[k]);
    return out;
  }
  function resolve(name, args) { return boot.then((api) => api[name].apply(null, args)); }

  // ---- outer adapter: stable sync surface installed immediately --------------
  const api = {
    mode: demo ? 'demo' : 'live',
    init: () => boot.then(() => true),
    signIn: (...a) => resolve('signIn', a),
    signUpSecondary: (...a) => resolve('signUpSecondary', a),
    signOut: (...a) => resolve('signOut', a),
    getIdToken: (...a) => resolve('getIdToken', a),
    get: (...a) => resolve('get', a),
    getDoc: (...a) => resolve('getDoc', a),
    setDoc: (...a) => resolve('setDoc', a),
    addDoc: (...a) => resolve('addDoc', a),
    delDoc: (...a) => resolve('delDoc', a),
    batch: (...a) => resolve('batch', a),
    updateFields: (...a) => resolve('updateFields', a),
    sub(collPath, optsJson, cb, errCb) {
      const id = 's' + ++seq;
      if (inner) unsubs.set(id, inner.sub(collPath, optsJson, cb, errCb));
      else pendingSubs.push({ id, collPath, optsJson, cb, errCb });
      return id;
    },
    subDoc(docPath, cb) {
      const id = 'd' + ++seq;
      if (inner) unsubs.set(id, inner.subDoc(docPath, cb));
      else pendingDocSubs.push({ id, docPath, cb });
      return id;
    },
    unsub(id) {
      const fn = unsubs.get(id);
      if (fn) { unsubs.delete(id); fn(); return; }
      canceled.add(id); // not yet bound: drop it when boot completes
    },
    onAuthChange(cb) {
      authWatchers.add(cb);
      if (inner) unsubs.set('a' + ++seq, inner.onAuthChange(cb));
      return () => { authWatchers.delete(cb); };
    },
  };

  boot.then((booted) => {
    inner = booted;
    for (const p of pendingSubs.splice(0)) {
      if (canceled.has(p.id)) continue;
      unsubs.set(p.id, inner.sub(p.collPath, p.optsJson, p.cb, p.errCb));
    }
    for (const p of pendingDocSubs.splice(0)) {
      if (canceled.has(p.id)) continue;
      unsubs.set(p.id, inner.subDoc(p.docPath, p.cb));
    }
    for (const cb of authWatchers) unsubs.set('a' + ++seq, inner.onAuthChange(cb));
  }).catch((err) => { g.__FB_ERROR = String(err && err.message || err); });

  g.__FB = api;
})();

// ============================================================================
// Media helper (B2, plan §8.2 FileUpload): window.__FB.compressImage(file,
// maxSide=280, quality=0.75) -> Promise<base64 JPEG data URL>.
// Canvas downscale keeps avatar photos tiny; lives here so ALL hand-authored
// JS stays in the one sanctioned shim file (≤300 LN budget).
// ============================================================================
(() => {
  const g = typeof window !== 'undefined' ? window : globalThis;
  g.__FB = g.__FB || {};
  g.__FB.compressImage = async (file, maxSide, quality) => {
    maxSide = maxSide || 280;
    quality = quality || 0.75;
    const bitmap = await createImageBitmap(file);
    const scale = Math.min(1, maxSide / Math.max(bitmap.width, bitmap.height));
    const w = Math.max(1, Math.round(bitmap.width * scale));
    const h = Math.max(1, Math.round(bitmap.height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    canvas.getContext('2d').drawImage(bitmap, 0, 0, w, h);
    bitmap.close();
    return canvas.toDataURL('image/jpeg', quality);
  };
})();

