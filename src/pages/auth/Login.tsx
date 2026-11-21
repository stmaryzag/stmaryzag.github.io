import React, { useState, useEffect, useRef } from 'react';
import { useAuth } from '../../contexts/AuthContext';
import { useNavigate } from 'react-router-dom';
import { Loader2, User, Lock, Eye, EyeOff, AlertCircle, Crown, Sparkles } from 'lucide-react';

export const Login = () => {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [rememberMe, setRememberMe] = useState(false);

  const { login } = useAuth();
  const navigate = useNavigate();
  const usernameRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    // Auto-focus the username input on mount
    usernameRef.current?.focus();
    // Restore cosmetic "remember me" preference
    setRememberMe(localStorage.getItem('rememberMe') === 'true');
  }, []);

  const toggleRememberMe = () => {
    const next = !rememberMe;
    setRememberMe(next);
    localStorage.setItem('rememberMe', String(next));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);

    try {
      await login(username, password);
      navigate('/');
    } catch (err: any) {
      console.error('Firebase Auth Error:', err);
      if (
        err.code === 'auth/user-not-found' ||
        err.code === 'auth/wrong-password' ||
        err.code === 'auth/invalid-credential'
      ) {
        setError('اسم المستخدم / البريد أو كلمة المرور غير صحيحة');
      } else if (err.code === 'auth/too-many-requests') {
        setError('تم حظر المحاولات مؤقتاً بسبب كثرة المحاولات الخاطئة. يرجى المحاولة لاحقاً.');
      } else if (err.code === 'auth/unauthorized-domain') {
        setError('النطاق (Domain) غير مصرح به في Firebase Authentication.');
      } else if (err.code === 'auth/invalid-email') {
        setError('صيغة البريد الإلكتروني غير صحيحة.');
      } else if (err.code === 'auth/network-request-failed') {
        setError('تعذّر الاتصال بالخادم. تحقّق من الإنترنت ثم حاول مجدداً.');
      } else {
        setError(err.message || 'حدث خطأ أثناء تسجيل الدخول');
      }
    } finally {
      setLoading(false);
    }
  };

  const onPasswordKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.currentTarget.form?.requestSubmit();
    }
  };

  // Shared floating-label class string for both inputs.
  // Default state = "down" (centered inside the input, slate color).
  // When input is focused OR has content -> "up" (above border, smaller, gold, with bg cut-through).
  const floatLabelBase =
    'absolute left-11 top-1/2 -translate-y-1/2 text-sm text-slate-400 transition-all duration-200 pointer-events-none ' +
    'peer-focus:left-3 peer-focus:top-2 peer-focus:-translate-y-1/2 peer-focus:text-[11px] peer-focus:text-amber-400 peer-focus:bg-slate-900 peer-focus:px-1.5 peer-focus:rounded-md ' +
    'peer-[:not(:placeholder-shown)]:left-3 peer-[:not(:placeholder-shown)]:top-2 peer-[:not(:placeholder-shown)]:-translate-y-1/2 peer-[:not(:placeholder-shown)]:text-[11px] peer-[:not(:placeholder-shown)]:text-amber-400 peer-[:not(:placeholder-shown)]:bg-slate-900 peer-[:not(:placeholder-shown)]:px-1.5 peer-[:not(:placeholder-shown)]:rounded-md';

  return (
    <div className="min-h-screen w-full relative overflow-hidden flex flex-col items-center justify-center px-4 py-12 safe-top safe-bottom">
      {/* ---------- Cosmic mesh background ---------- */}
      <div
        className="fixed inset-0 -z-30"
        style={{ background: 'var(--gradient-mesh)' }}
        aria-hidden="true"
      />

      {/* ---------- Floating golden orbs ---------- */}
      <div className="fixed inset-0 -z-20 overflow-hidden pointer-events-none" aria-hidden="true">
        <div className="absolute top-[8%] left-[6%] w-72 h-72 bg-gradient-to-br from-amber-400/20 to-purple-600/20 rounded-full blur-3xl animate-float" />
        <div
          className="absolute top-[55%] right-[8%] w-96 h-96 bg-gradient-to-br from-purple-500/20 to-rose-500/20 rounded-full blur-3xl animate-float"
          style={{ animationDelay: '1.5s' }}
        />
        <div
          className="absolute bottom-[6%] left-[18%] w-64 h-64 bg-gradient-to-br from-emerald-400/15 to-sky-500/15 rounded-full blur-3xl animate-float"
          style={{ animationDelay: '3s' }}
        />
        <div
          className="absolute top-[28%] right-[42%] w-80 h-80 bg-gradient-to-br from-amber-300/15 to-purple-400/15 rounded-full blur-3xl animate-float"
          style={{ animationDelay: '2.2s' }}
        />
      </div>

      {/* ---------- Radial glow behind card ---------- */}
      <div className="fixed inset-0 -z-20 flex items-center justify-center pointer-events-none" aria-hidden="true">
        <div className="w-[640px] h-[640px] rounded-full bg-[radial-gradient(circle,rgba(245,194,66,0.10)_0%,transparent_60%)] blur-2xl" />
      </div>

      {/* ---------- Floating decorative notes ---------- */}
      <div className="fixed inset-0 -z-10 overflow-hidden pointer-events-none select-none" aria-hidden="true">
        <span className="absolute top-[12%] left-[10%] text-5xl text-amber-300/20 animate-float" style={{ animationDelay: '0s' }}>♪</span>
        <span className="absolute top-[22%] right-[14%] text-6xl text-purple-300/15 animate-float" style={{ animationDelay: '1.2s' }}>♫</span>
        <span className="absolute bottom-[18%] left-[16%] text-7xl text-amber-200/15 animate-float" style={{ animationDelay: '2.4s' }}>✝</span>
        <span className="absolute top-[52%] right-[6%] text-4xl text-emerald-300/15 animate-float" style={{ animationDelay: '0.8s' }}>♪</span>
        <span className="absolute bottom-[32%] right-[20%] text-5xl text-purple-200/15 animate-float" style={{ animationDelay: '3s' }}>♫</span>
        <span className="absolute top-[68%] left-[38%] text-6xl text-amber-300/10 animate-float" style={{ animationDelay: '1.8s' }}>✝</span>
      </div>

      {/* ---------- Glass login card ---------- */}
      <div className="glass animate-scale-in w-full max-w-md rounded-3xl p-8 sm:p-10 relative shadow-2xl">
        {/* Top animated church icon badge */}
        <div className="flex justify-center -mt-20 mb-3">
          <div className="relative w-24 h-24">
            {/* Pulsing ring around the badge */}
            <div className="absolute -inset-1 rounded-full animate-ring-pulse" aria-hidden="true" />
            {/* Gold gradient circular badge with pulse-glow */}
            <div className="relative w-24 h-24 rounded-full bg-gradient-to-br from-amber-300 via-amber-400 to-amber-600 flex items-center justify-center shadow-2xl shadow-amber-500/40 animate-pulse-glow">
              <span className="text-5xl drop-shadow-lg select-none" aria-hidden="true">🕊️</span>
            </div>
          </div>
        </div>

        {/* Title + tagline */}
        <div className="text-center mb-7">
          <h1 className="text-3xl font-extrabold text-gradient-gold inline-block animate-float">
            تطبيق الشمامسة
          </h1>
          <p className="mt-2 text-sm text-slate-400">نظام إدارة خورس الشمامسة الذكي</p>
          <div className="mt-3 flex justify-center">
            <span className="badge-gold">
              <Sparkles className="w-3 h-3" />
              إصدار فاخر
            </span>
          </div>
        </div>

        {/* ---------- Form ---------- */}
        <form className="space-y-5" onSubmit={handleSubmit}>
          {/* Error message (animated red glass) */}
          {error && (
            <div className="flex items-start gap-2 p-3 rounded-xl bg-red-500/10 border border-red-500/30 text-red-200 text-sm animate-fade-in-up backdrop-blur-sm">
              <AlertCircle className="w-5 h-5 flex-shrink-0 mt-0.5 text-red-300" />
              <span>{error}</span>
            </div>
          )}

          {/* Username field (floating label + icon prefix) */}
          <div className="relative">
            <input
              ref={usernameRef}
              id="username"
              name="username"
              type="text"
              required
              dir="ltr"
              placeholder=" "
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="input-premium peer pt-5 pb-2 placeholder-transparent text-left"
              style={{ paddingLeft: '2.75rem', paddingRight: '0.75rem' }}
            />
            <User className="absolute left-3.5 top-1/2 -translate-y-1/2 w-5 h-5 text-slate-400 peer-focus:text-amber-400 transition-colors duration-200 pointer-events-none z-10" />
            <label htmlFor="username" className={floatLabelBase}>
              اسم المستخدم أو البريد الإلكتروني
            </label>
          </div>

          {/* Password field (floating label + icon prefix + eye toggle) */}
          <div className="relative">
            <input
              id="password"
              name="password"
              type={showPassword ? 'text' : 'password'}
              required
              dir="ltr"
              placeholder=" "
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              onKeyDown={onPasswordKeyDown}
              className="input-premium peer pt-5 pb-2 placeholder-transparent text-left"
              style={{ paddingLeft: '2.75rem', paddingRight: '2.75rem' }}
            />
            <Lock className="absolute left-3.5 top-1/2 -translate-y-1/2 w-5 h-5 text-slate-400 peer-focus:text-amber-400 transition-colors duration-200 pointer-events-none z-10" />
            <label htmlFor="password" className={floatLabelBase}>
              كلمة المرور
            </label>
            <button
              type="button"
              onClick={() => setShowPassword((s) => !s)}
              className="absolute right-3 top-1/2 -translate-y-1/2 p-1 text-slate-400 hover:text-amber-400 transition-colors z-10"
              aria-label={showPassword ? 'إخفاء كلمة المرور' : 'إظهار كلمة المرور'}
              tabIndex={-1}
            >
              {showPassword ? <EyeOff className="w-5 h-5" /> : <Eye className="w-5 h-5" />}
            </button>
          </div>

          {/* Remember me + forgot password row */}
          <div className="flex items-center justify-between text-sm pt-1">
            <label className="flex items-center gap-2 cursor-pointer select-none text-slate-300 hover:text-slate-200 transition-colors">
              <input
                type="checkbox"
                checked={rememberMe}
                onChange={toggleRememberMe}
                className="w-4 h-4 rounded border-slate-600 bg-slate-800 text-amber-400 focus:ring-1 focus:ring-amber-400 focus:ring-offset-0 cursor-pointer"
              />
              <span>تذكّرني</span>
            </label>
            <button
              type="button"
              tabIndex={-1}
              className="text-amber-400/80 hover:text-amber-300 transition-colors text-xs"
            >
              نسيت كلمة المرور؟
            </button>
          </div>

          {/* Submit button (gold glow) */}
          <button
            type="submit"
            disabled={loading}
            className="btn-glow btn-gold w-full flex items-center justify-center gap-2 py-3.5 text-base"
          >
            {loading ? (
              <>
                <Loader2 className="w-5 h-5 animate-spin" />
                <span>جاري التحقق...</span>
              </>
            ) : (
              <>
                <Crown className="w-5 h-5" />
                <span>تسجيل الدخول</span>
              </>
            )}
          </button>
        </form>

        {/* ---------- Footer ---------- */}
        <div className="mt-8 text-center space-y-1">
          <p className="text-xs text-slate-500">
            © 2026 كنيسة السيدة العذراء مريم — خورس الشمامسة
          </p>
          <p className="text-[10px] text-slate-600">
            PWA v2.0 — Gamified Edition
          </p>
        </div>
      </div>
    </div>
  );
};
