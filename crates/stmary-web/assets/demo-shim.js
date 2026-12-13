// ============================================================================
// demo-shim.js — in-memory implementation of the shim's INNER api (plan §3.1).
// Same contract as the real firebase adapter in firebase-shim.js:
//   JSON strings in/out, {code, message} errors, Timestamp-free ISO dates.
// Listeners fire (coalesced on a macrotask) after every write.
// Seeded by demo-data.js; password is 123456 for every account.
// ============================================================================
import { buildDataset } from './demo-data.js';

export function createDemoApi() {
  const D = buildDataset();
  const subs = new Map(); // id -> {coll, opts, cb}
  const docSubs = new Map(); // id -> {coll, docId, cb}
  const authWatchers = new Set();
  let uid = null;
  let autoId = 0;
  let flushScheduled = false;

  const clone = (v) => JSON.parse(JSON.stringify(v));
  const demoErr = (code, message) => ({ code, message: message || code });

  function runQuery(coll, opts = {}) {
    const store = D.collections[coll] || {};
    let docs = Object.keys(store).map((id) => ({ id, data: clone(store[id]) }));
    for (const [field, op, val] of opts.wheres || []) {
      docs = docs.filter(({ data }) => {
        const v = data[field];
        switch (op) {
          case '==': return v === val;
          case '!=': return v !== val;
          case '<': return v != null && v < val;
          case '<=': return v != null && v <= val;
          case '>': return v != null && v > val;
          case '>=': return v != null && v >= val;
          case 'in': return Array.isArray(val) && val.indexOf(v) !== -1;
          case 'array-contains': return Array.isArray(v) && v.indexOf(val) !== -1;
          case 'array-contains-any': return Array.isArray(v) && Array.isArray(val) && val.some((x) => v.indexOf(x) !== -1);
          default: return false;
        }
      });
    }
    if (opts.orderBy) {
      const [f, dir] = opts.orderBy;
      const mul = dir === 'desc' ? -1 : 1;
      docs.sort((a, b) => (a.data[f] > b.data[f] ? mul : a.data[f] < b.data[f] ? -mul : 0));
    }
    if (opts.limit != null) docs = docs.slice(0, opts.limit);
    return docs;
  }

  function flush() {
    if (flushScheduled) return;
    flushScheduled = true;
    setTimeout(() => {
      flushScheduled = false;
      for (const s of subs.values()) s.cb(JSON.stringify({ docs: runQuery(s.coll, s.opts) }));
      for (const s of docSubs.values()) deliverDoc(s.coll, s.docId, s.cb);
    }, 0);
  }
  const deliverDoc = (coll, docId, cb) => {
    const data = D.collections[coll] && D.collections[coll][docId];
    cb(JSON.stringify({ id: docId, data: data ? clone(data) : null }));
  };
  const splitPath = (path) => {
    const parts = String(path).split('/');
    return [parts[0], parts.slice(1).join('/')];
  };
  function notifyAuth() {
    const json = JSON.stringify(uid ? { uid, email: accountEmail(uid) } : null);
    for (const cb of authWatchers) cb(json);
  }
  function accountEmail(id) {
    const u = D.collections.users[id];
    return (u && u.email) || '';
  }

  return {
    async signIn(user, pass) {
      const email = String(user).indexOf('@') === -1 ? user + '@deacons-app.local' : user;
      const found = D.authUsers.find((a) => a.email === email);
      if (!found || pass !== found.password) throw demoErr('auth/invalid-credential', 'بيانات الدخول غير صحيحة');
      uid = found.uid;
      notifyAuth();
      return JSON.stringify({ uid, email });
    },
    async signUpSecondary(email, pass) {
      const exists = D.authUsers.some((a) => a.email === email);
      if (exists) throw demoErr('auth/email-already-in-use', 'البريد مستخدم بالفعل');
      const id = 'u_new' + ++autoId;
      D.authUsers.push({ uid: id, email, password: pass });
      return JSON.stringify({ uid: id, email });
    },
    async signOut() { uid = null; notifyAuth(); },
    onAuthChange(cb) {
      authWatchers.add(cb);
      cb(JSON.stringify(uid ? { uid, email: accountEmail(uid) } : null));
      return () => authWatchers.delete(cb);
    },
    async getIdToken() { return uid ? 'demo-id-token' : null; },
    async get(coll, optsJson) { return JSON.stringify({ docs: runQuery(coll, optsJson ? JSON.parse(optsJson) : {}) }); },
    sub(coll, optsJson, cb) {
      const id = 'sub' + ++autoId;
      subs.set(id, { coll, opts: optsJson ? JSON.parse(optsJson) : {}, cb });
      setTimeout(() => cb(JSON.stringify({ docs: runQuery(coll, optsJson ? JSON.parse(optsJson) : {}) })), 0);
      return () => subs.delete(id);
    },
    subDoc(path, cb) {
      const [coll, docId] = splitPath(path);
      const id = 'doc' + ++autoId;
      docSubs.set(id, { coll, docId, cb });
      setTimeout(() => deliverDoc(coll, docId, cb), 0);
      return () => docSubs.delete(id);
    },
    async getDoc(path) {
      const [coll, docId] = splitPath(path);
      const data = D.collections[coll] && D.collections[coll][docId];
      return JSON.stringify({ id: docId, data: data ? clone(data) : null });
    },
    async setDoc(path, dataJson, merge) {
      const [coll, docId] = splitPath(path);
      const store = (D.collections[coll] = D.collections[coll] || {});
      const data = JSON.parse(dataJson);
      store[docId] = merge && store[docId] ? Object.assign({}, store[docId], data) : data;
      flush();
    },
    async addDoc(path, dataJson) {
      const coll = String(path).split('/')[0];
      const store = (D.collections[coll] = D.collections[coll] || {});
      const id = 'auto_' + Date.now().toString(36) + '_' + ++autoId;
      store[id] = JSON.parse(dataJson);
      flush();
      return JSON.stringify({ id });
    },
    async delDoc(path) {
      const [coll, docId] = splitPath(path);
      if (D.collections[coll]) delete D.collections[coll][docId];
      flush();
    },
    async batch(opsJson) {
      for (const op of JSON.parse(opsJson) || []) {
        const [coll, docId] = splitPath(op.path);
        const store = (D.collections[coll] = D.collections[coll] || {});
        if (op.type === 'set') {
          // '__DELETE__' sentinel → key removal (mirrors the live shim's
          // deleteField translation — DIFFERENCES.md §batch-delete-sentinel).
          if (op.merge && store[docId]) {
            const merged = Object.assign({}, store[docId], op.data);
            for (const k of Object.keys(op.data || {})) {
              if (op.data[k] === '__DELETE__') delete merged[k];
            }
            store[docId] = merged;
          } else {
            const data = Object.assign({}, op.data);
            for (const k of Object.keys(data)) {
              if (data[k] === '__DELETE__') delete data[k];
            }
            store[docId] = data;
          }
        } else if (op.type === 'del') {
          delete store[docId];
        }
      }
      flush();
    },
    async updateFields(path, fieldsJson) {
      const [coll, docId] = splitPath(path);
      const store = D.collections[coll] = D.collections[coll] || {};
      const fields = JSON.parse(fieldsJson) || {};
      for (const k of Object.keys(fields)) {
        if (fields[k] === '__DELETE__') {
          if (store[docId]) delete store[docId][k];
        } else if (store[docId]) {
          store[docId][k] = fields[k];
        }
      }
      flush();
    },
  };
}
