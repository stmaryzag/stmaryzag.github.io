import { UserData } from '../types';
import { auth } from '../lib/firebase';

export const ONESIGNAL_APP_ID = 'a38b4e47-cdad-4c82-8382-62d2cf71ae98';

/**
 * OneSignal Web SDK v16 is loaded in index.html via the official
 * "Custom Code" setup (OneSignalSDK.page.js + window.OneSignalDeferred),
 * and initializes itself with ONESIGNAL_APP_ID, the Workbox PWA service
 * worker (sw.js) and the notify button at page load.
 *
 * These helpers therefore only WAIT for that global SDK to be ready —
 * they never call init() again (double init is not allowed by the SDK).
 *
 * Deferred-queue note (verified against the v16 bundle): after the SDK
 * finishes initializing it replaces OneSignalDeferred.push with a
 * function that awaits init and then EXECUTES the pushed callback —
 * so pushing a marker function is a reliable "init finished" signal.
 */

declare global {
  interface Window {
    OneSignal?: any;
    OneSignalDeferred?: Array<(api: any) => void | Promise<void>>;
  }
}

let readyPromise: Promise<any | null> | null = null;

/**
 * Wait for the global OneSignal SDK (injected by index.html) to be loaded
 * and initialized. Resolves with the SDK object, or null when unavailable
 * (blocked CDN, non-browser context, or timeout — never throws).
 */
const waitForOneSignal = (timeoutMs: number = 10000): Promise<any | null> => {
  if (typeof window === 'undefined') return Promise.resolve(null);
  if (window.OneSignal && readyPromise) return readyPromise;

  const p = new Promise<any | null>((resolve) => {
    const startedAt = Date.now();

    const finish = (sdk: any) => {
      // SDK object exists — also wait (bounded) for the deferred init
      // callback to be executed so init() has truly completed before
      // any login/addTags/requestPermission call is made on it.
      const initDone = new Promise<void>((res) => {
        let settled = false;
        const settle = () => { if (!settled) { settled = true; res(); } };
        try {
          (window.OneSignalDeferred || []).push(() => settle());
        } catch { settle(); }
        setTimeout(settle, 2000); // safety cap
      });
      initDone.then(() => resolve(sdk)).catch(() => resolve(sdk));
    };

    const tick = () => {
      if (window.OneSignal) return finish(window.OneSignal);
      if (Date.now() - startedAt > timeoutMs) return resolve(null);
      setTimeout(tick, 150);
    };
    tick();
  });

  // If the SDK never appeared (timeout — e.g. slow CDN), forget the cached
  // null so a later call can retry once the script finally loads.
  p.then((sdk) => { if (!sdk) readyPromise = null; });

  readyPromise = p;
  return p;
};

/**
 * Public initializer kept for backward compatibility with call sites.
 * Returns true when the SDK (initialized from index.html) is ready.
 */
export const initOneSignal = async (): Promise<boolean> => {
  const os = await waitForOneSignal();
  if (!os) {
    console.warn('OneSignal SDK is not available on this page (blocked or unsupported browser).');
    return false;
  }
  console.log('✅ OneSignal Web SDK ready (initialized from index.html custom-code setup).');
  return true;
};

/**
 * Identify user with OneSignal (login), set tags and role for targeting
 */
export const identifyOneSignalUser = async (user: UserData) => {
  try {
    const os = await waitForOneSignal();
    if (!os || !user?.id) return;

    // Login with user ID as external_id
    await os.login(user.id);

    // Set user tags for smart segment filtering
    const tags: Record<string, string> = {
      role: user.role || 'deacon',
      username: user.username || '',
      fullName: user.fullName || '',
    };

    if (user.grade) tags.grade = user.grade;
    if (user.teamId) tags.teamId = user.teamId;
    if (user.assignedAssistantId) tags.assignedAssistantId = user.assignedAssistantId;

    await os.User.addTags(tags);
    console.log(`✅ OneSignal identified user: ${user.fullName} (${user.role})`);
  } catch (err) {
    console.warn('Error identifying OneSignal user:', err);
  }
};

/**
 * Logout from OneSignal session on sign out
 */
export const logoutOneSignalUser = async () => {
  try {
    const os = await waitForOneSignal(4000);
    if (os) {
      await os.logout();
    }
  } catch (err) {
    console.warn('Error logging out from OneSignal:', err);
  }
};

/**
 * Request notification permission from browser
 */
export const requestPushPermission = async (): Promise<boolean> => {
  try {
    const os = await waitForOneSignal();
    if (!os) return false;
    const granted = await os.Notifications.requestPermission();
    return !!granted;
  } catch (err) {
    console.warn('Error requesting push permission:', err);
    return false;
  }
};

/**
 * Check if push notifications are enabled on this device
 */
export const isPushPermissionGranted = (): boolean => {
  try {
    if (typeof window !== 'undefined' && 'Notification' in window) {
      return Notification.permission === 'granted';
    }
  } catch (e) {
    // fallback
  }
  return false;
};

/**
 * Send push notification via server API proxy directly to devices or users!
 */
export const sendOneSignalPush = async (params: {
  externalUserIds?: string[];
  includedSegments?: string[];
  filters?: any[];
  title: string;
  body: string;
  url?: string;
  data?: Record<string, any>;
}) => {
  try {
    console.log('🚀 Dispatching OneSignal Push request via backend proxy...');

    // Get Firebase Auth token to authorize the request
    const user = auth.currentUser;
    const token = user ? await user.getIdToken() : '';

    // Call server endpoint (avoids CORS and protects API keys)
    const res = await fetch('/api/onesignal/push', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${token}`
      },
      body: JSON.stringify(params)
    });

    if (res.ok) {
      const data = await res.json();
      console.log('✅ Server Push Response:', data);
      return data.result || data;
    }

    console.warn('Backend proxy returned status:', res.status);
    throw new Error('Failed to dispatch push notification via backend proxy.');
  } catch (err) {
    console.error('❌ Error in sendOneSignalPush:', err);
    return null;
  }
};
