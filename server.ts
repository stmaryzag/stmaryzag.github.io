import 'dotenv/config';
import express from 'express';
import path from 'path';
import { createServer as createViteServer } from 'vite';
import helmet from 'helmet';
import cors from 'cors';
import rateLimit from 'express-rate-limit';

const ONESIGNAL_APP_ID = 'a38b4e47-cdad-4c82-8382-62d2cf71ae98';
// SECURITY: the REST API key must ONLY come from the environment variable.
// A hardcoded fallback key would leak production secrets into the bundle/repo.
const ONESIGNAL_REST_API_KEY = process.env.ONESIGNAL_REST_API_KEY || '';
const FIREBASE_API_KEY = "AIzaSyC-eTvrgJ6TkNyQ4GcMEEK-4VjAZtbRej4"; // Used for token verification

async function startServer() {
  const app = express();
  const PORT = 3000;

  app.set('trust proxy', 1);

  app.use(helmet({
    contentSecurityPolicy: false // Required so Vite HMR and inline scripts can run
  }));
  app.use(cors());
  app.use(express.json());

  const pushLimiter = rateLimit({
    windowMs: 1 * 60 * 1000, // 1 minute
    max: 20, // limit each IP to 20 requests per windowMs
    message: { success: false, error: 'Too many push requests' }
  });

  // Server-side route to proxy push notifications to OneSignal (bypasses CORS completely)
  app.post('/api/onesignal/push', pushLimiter, async (req, res) => {
    try {
      const authHeader = req.headers.authorization;
      if (!authHeader || !authHeader.startsWith('Bearer ')) {
        return res.status(401).json({ success: false, error: 'Unauthorized: No token provided' });
      }
      
      const token = authHeader.split('Bearer ')[1];
      const verifyRes = await fetch(`https://identitytoolkit.googleapis.com/v1/accounts:lookup?key=${FIREBASE_API_KEY}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ idToken: token })
      });
      
      if (!verifyRes.ok) {
        return res.status(401).json({ success: false, error: 'Unauthorized: Invalid token' });
      }

      // Guard: refuse to dispatch when the REST API key is not configured.
      if (!ONESIGNAL_REST_API_KEY) {
        return res.status(503).json({
          success: false,
          error: 'Server misconfiguration: ONESIGNAL_REST_API_KEY is not set. Set it in the environment and restart the server.'
        });
      }

      const { title, body, externalUserIds, includedSegments, filters, url, data } = req.body;

      const payload: Record<string, any> = {
        app_id: ONESIGNAL_APP_ID,
        headings: { ar: title, en: title },
        contents: { ar: body, en: body },
        // iOS specific badge updates
        ios_badgeType: 'Increase',
        ios_badgeCount: 1,
      };

      // Always try to set a URL so tapping on mobile opens the PWA instead of doing nothing
      const clickUrl = url || req.headers.origin || req.headers.referer;
      if (clickUrl) {
        payload.url = clickUrl;
      }

      if (data) payload.data = data;

      if (filters && filters.length > 0) {
        payload.filters = filters;
      } else if (externalUserIds && externalUserIds.length > 0) {
        // Target specific user IDs registered with OneSignal login
        payload.include_external_user_ids = externalUserIds;
        payload.channel_for_external_user_ids = 'push';
      } else if (includedSegments && includedSegments.length > 0) {
        payload.included_segments = includedSegments;
      } else {
        payload.included_segments = ['Subscribed Users'];
      }

      console.log('🚀 Express Server Sending OneSignal Push Payload:', payload);

      // Call OneSignal REST API server-to-server with 'Key' auth header
      let response = await fetch('https://onesignal.com/api/v1/notifications', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json; charset=utf-8',
          'Authorization': `Key ${ONESIGNAL_REST_API_KEY}`
        },
        body: JSON.stringify(payload)
      });

      let result = await response.json();

      // If 'Key' auth header returned 401 or 400 (auth issue), retry with 'Basic' auth header
      if ((!response.ok) && ONESIGNAL_REST_API_KEY) {
        console.warn('OneSignal returned non-200 with Key auth, trying Basic auth fallback...', result);
        const fallbackResponse = await fetch('https://onesignal.com/api/v1/notifications', {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json; charset=utf-8',
            'Authorization': `Basic ${ONESIGNAL_REST_API_KEY}`
          },
          body: JSON.stringify(payload)
        });
        if (fallbackResponse.ok) {
          result = await fallbackResponse.json();
        }
      }

      console.log('✅ OneSignal Server Final Response:', result);

      return res.json({ success: true, result });
    } catch (error: any) {
      console.error('❌ Error in server OneSignal push handler:', error);
      return res.status(500).json({ success: false, error: error.message });
    }
  });

  // Vite middleware for development
  if (process.env.NODE_ENV !== 'production') {
    const vite = await createViteServer({
      server: { middlewareMode: true },
      appType: 'spa',
    });
    app.use(vite.middlewares);
  } else {
    const distPath = path.join(process.cwd(), 'dist');
    app.use(express.static(distPath));
    app.get('*', (req, res) => {
      res.sendFile(path.join(distPath, 'index.html'));
    });
  }

  app.listen(PORT, '0.0.0.0', () => {
    console.log(`Server running on http://localhost:${PORT}`);
  });
}

startServer();
