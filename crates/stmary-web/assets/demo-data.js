// ============================================================================
// demo-data.js — deterministic in-memory dataset for demo mode (plan §3.1
// manifest, binding). Dates are computed relative to "today" so every edge
// state (birthday today, current monthKey, Friday weekKey, 4-week streaks) is
// reproducible on any date the demo is opened. All passwords: 123456.
// ============================================================================
export function buildDataset() {
  const now = new Date();
  const dt = (dayOffset, h = 9, m = 0) => {
    const t = new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset, h, m);
    return t.toISOString();
  };
  const date = (dayOffset) => dt(dayOffset).slice(0, 10);
  const monthKey = (offset = 0) => {
    const t = new Date(now.getFullYear(), now.getMonth() + offset, 1);
    return t.toISOString().slice(0, 7);
  };
  // Friday-based liturgical week key (Friday -> Thursday; afetqadHelper parity).
  const weekKey = (dayOffset = 0) => {
    const t = new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset);
    t.setDate(t.getDate() - ((t.getDay() - 5 + 7) % 7));
    return t.toISOString().slice(0, 10);
  };
  const isoWeek = (dayOffset = 0) => {
    const t = new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset);
    const d = new Date(Date.UTC(t.getFullYear(), t.getMonth(), t.getDate()));
    const day = d.getUTCDay() || 7;
    d.setUTCDate(d.getUTCDate() + 4 - day);
    const y1 = new Date(Date.UTC(d.getUTCFullYear(), 0, 1));
    const w = Math.ceil((((d - y1) / 86400000) + 1) / 7);
    return d.getUTCFullYear() + '-W' + String(w).padStart(2, '0');
  };

  // ---- users: 5 role users + 9 deacons (edge cases marked) ------------------
  const U = {
    admin: { id: 'u_admin', username: 'admin', email: 'admin@deacons-app.local', role: 'admin', fullName: 'أبونا مينا عبد المسيح', groupId: 'main', adminOfGroupIds: [], createdAt: dt(-400), currentXP: 0, badges: [] },
    chorus: { id: 'u_chorus', username: 'kirlus', email: 'kirlus@deacons-app.local', role: 'chorus_admin', fullName: 'كيرلس جورج', groupId: 'chorus_11', assignedGroupIds: ['chorus_11', 'chorus_12'], createdAt: dt(-300), badges: [] },
    assist: { id: 'u_assist', username: 'bishoy', email: 'bishoy@deacons-app.local', role: 'assistant', fullName: 'بيشوي رمزي', groupId: 'chorus_11', createdAt: dt(-280), badges: [] },
    mina: { id: 'u_mina', username: 'mina', email: 'mina@deacons-app.local', role: 'deacon', fullName: 'مينا عبد الملك', groupId: 'chorus_11', grade: 'اللغة العربية', birthDate: date(0), ownPhone: '01012345678', teamId: 'team_1', areaId: 'area_1', serviceStartDate: date(-390), totalXP: 4850, currentLevel: 8, longestStreak: 9, currentStreak: 6, badges: ['first_attendance', 'streak_7', 'perfect_quiz', 'level_5'], createdAt: dt(-390), lastActiveDate: date(0) },
    parent: { id: 'u_parent', username: 'p_mina', email: 'p_mina@deacons-app.local', role: 'parent', fullName: 'والد مينا', parentOfDeaconId: 'u_mina', groupId: 'chorus_11', createdAt: dt(-380), badges: [] },
    beshoy: { id: 'u_beshoy', username: 'beshoy2', email: 'beshoy2@deacons-app.local', role: 'deacon', fullName: 'بيشوي ثابت', groupId: 'chorus_11', grade: 'اللغة الإنجليزية', birthDate: date(30), teamId: 'team_1', totalXP: 2400, currentLevel: 5, currentStreak: 3, badges: ['first_attendance', 'streak_7'], createdAt: dt(-350) },
    kerlosLocked: { id: 'u_kerlos', username: 'kerlos', email: 'kerlos@deacons-app.local', role: 'deacon', fullName: 'كيرلس سمير', groupId: 'chorus_11', birthDate: date(120), totalXP: 0, currentLevel: 1, badges: [], currentStreak: 0, createdAt: dt(-40) }, // all badges locked
    filop: { id: 'u_filop', username: 'filopateer', email: 'filopateer@deacons-app.local', role: 'deacon', fullName: 'فيلوباتير صبحي', groupId: 'chorus_12', grade: 'اللغة العربية', totalXP: 3200, currentLevel: 6, badges: ['first_attendance', 'subscription_3m'], createdAt: dt(-330) },
    marco: { id: 'u_marco', username: 'marco', email: 'marco@deacons-app.local', role: 'deacon', fullName: 'مرقس عادل', groupId: 'chorus_12', totalXP: 1500, currentLevel: 4, badges: ['first_attendance'], createdAt: dt(-300) },
    yousef: { id: 'u_yousef', username: 'yousef', email: 'yousef@deacons-app.local', role: 'deacon', fullName: 'يوسف إبراهيم', groupId: 'chorus_12', totalXP: 700, currentLevel: 2, badges: ['first_attendance'], createdAt: dt(-200) },
    abanoub: { id: 'u_abanoub', username: 'abanoub', email: 'abanoub@deacons-app.local', role: 'deacon', fullName: 'أبانوب وليد', groupId: 'chorus_13', totalXP: 300, currentLevel: 1, badges: ['first_attendance'], createdAt: dt(-150) }, // sole member of "empty" khorus
    peter: { id: 'u_peter', username: 'peter', email: 'peter@deacons-app.local', role: 'deacon', fullName: 'بطرس مجدي', groupId: 'main', totalXP: 200, currentLevel: 1, badges: [], createdAt: dt(-500) }, // legacy main-group user
  };
  for (const u of Object.values(U)) u.tempPassword = '123456';

  const collections = {
    groups: {
      main: { name: 'الخورس الرئيسي', code: 'main', order: 0, description: 'الخورس الافتراضي (قبل تقسيم الخوارس الثلاثة)', color: '#4f46e5', icon: '🕊️', active: true, createdAt: dt(-500), createdBy: 'u_admin', adminIds: [], servantIds: [], settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true } },
      chorus_11: { name: 'الخورس الحادي عشر', code: 'chorus_11', order: 11, color: '#3B82F6', icon: '🕊️', active: true, createdAt: dt(-450), createdBy: 'u_admin', adminIds: ['u_chorus'], adminNames: ['كيرلس جورج'], servantIds: ['u_assist'], servantNames: ['بيشوي رمزي'], settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true } },
      chorus_12: { name: 'الخورس الثاني عشر', code: 'chorus_12', order: 12, color: '#8B5CF6', icon: '🎶', active: true, createdAt: dt(-450), createdBy: 'u_admin', adminIds: ['u_chorus'], adminNames: ['كيرلس جورج'], servantIds: [], servantNames: [], settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true } },
      chorus_13: { name: 'الخورس الثالث عشر', code: 'chorus_13', order: 13, color: '#EC4899', icon: '⭐', active: true, createdAt: dt(-450), createdBy: 'u_admin', adminIds: [], servantIds: [], settings: { monthlySubscriptionAmount: 30, subscriptionPoints: 300, afteqadCallPoints: 50, enableInterGroupCompetitions: true } },
    },
    users: Object.fromEntries(Object.values(U).map((u) => [u.id, u])),
    admin: { admin: { role: 'admin', createdAt: dt(-500) }, kirlus: { role: 'admin', createdAt: dt(-300) } },
    activity_types: {
      at_mass: { name: 'القداس', defaultPoints: 100, requiresApproval: false, active: true, icon: '⛪', category: 'liturgy', groupId: 'chorus_11' },
      at_class: { name: 'الحصة', defaultPoints: 80, requiresApproval: false, active: true, icon: '📖', category: 'study', groupId: 'chorus_11' },
      at_vespers: { name: 'العشية', defaultPoints: 50, requiresApproval: false, active: true, icon: '🌆', category: 'liturgy', groupId: 'chorus_11' },
      at_tasbeha: { name: 'التسبحة', defaultPoints: 50, requiresApproval: false, active: true, icon: '🎵', category: 'hymns', groupId: 'chorus_11' },
      at_other: { name: 'نشاط آخر', defaultPoints: 10, requiresApproval: true, active: true, icon: '✨', category: 'other', groupId: 'chorus_11' },
    },
    points_log: {},
    attendance_records: {},
    subscriptions: {
      // Doc id follows the live convention `${deaconId}_${monthKey}` so the
      // deacon dashboard's current-month subscription listener finds it.
      ['u_mina_' + monthKey(0)]: { deaconId: 'u_mina', deaconName: 'مينا عبد الملك', groupId: 'chorus_11', monthKey: monthKey(0), year: now.getFullYear(), month: now.getMonth() + 1, amount: 30, paid: true, paidAt: dt(-5, 10), recordedBy: 'u_assist', recordedByName: 'بيشوي رمزي', notes: '' },
      sub2: { deaconId: 'u_beshoy', deaconName: 'بيشوي ثابت', groupId: 'chorus_11', monthKey: monthKey(0), year: now.getFullYear(), month: now.getMonth() + 1, amount: 30, paid: false, notes: '' },
      sub3: { deaconId: 'u_filop', deaconName: 'فيلوباتير صبحي', groupId: 'chorus_12', monthKey: monthKey(-1), year: new Date(now.getFullYear(), now.getMonth() - 1).getFullYear(), month: new Date(now.getFullYear(), now.getMonth() - 1).getMonth() + 1, amount: 30, paid: true, paidAt: dt(-35, 10), recordedBy: 'u_assist', recordedByName: 'بيشوي رمزي', notes: 'دفع الشهر الماضي' },
    },
    notifications_inbox: {
      inb1: { userId: 'u_mina', title: 'رفع نقاط', body: 'تمت إضافة 100 نقطة لحضورك قداس الأحد', colorTag: 'green', read: false, createdAt: dt(-1, 11), groupId: 'chorus_11', isAward: true, data: { points: 100 } },
      inb2: { userId: 'u_mina', title: 'تذكير أسبوعي', body: 'لا تنسَ حضور تدريب التسبحة يوم الجمعة', colorTag: 'yellow', read: false, createdAt: dt(-2, 8), isRecurring: true },
      inb3: { userId: 'u_mina', title: 'إشعار عام', body: 'تم إعلان المسابقة الشهرية بين الخوارس', colorTag: 'blue', read: true, createdAt: dt(-8, 12), groupId: 'chorus_11' },
      inb4: { userId: 'u_beshoy', title: 'الاشتراك الشهري', body: 'يرجى سداد الاشتراك الشهري (30 جنيه)', colorTag: 'red', read: false, createdAt: dt(-3, 9) },
    },
    afetqad_assignments: {
      afq1: { deaconId: 'u_mina', deaconName: 'مينا عبد الملك', weekKey: weekKey(0), task: 'اتصال أفإقاد', targetId: 'u_beshoy', targetName: 'بيشوي ثابت', status: 'completed', completedAt: dt(-2, 18), callNotes: 'كان مشغولًا وسيتواصل غدًا', pointsAwarded: true, pointsAwardedAt: dt(-2, 18), pointsLogId: 'afteqad_reward_afq1_u_mina', awardedPoints: 50, attendanceDate: date(-2), groupId: 'chorus_11' },
      afq2: { deaconId: 'u_filop', deaconName: 'فيلوباتير صبحي', weekKey: weekKey(0), task: 'اتصال أفإقاد', targetId: 'u_marco', targetName: 'مرقس عادل', status: 'pending', groupId: 'chorus_12' },
      afq3: { deaconId: 'u_mina', deaconName: 'مينا عبد الملك', weekKey: weekKey(0), task: 'اتصال أفإقاد', targetId: 'u_kerlos', targetName: 'كيرلس سمير', status: 'pending', groupId: 'chorus_11' },
    },
    quizzes: {
      q_tasbeha: { title: 'اختبار التسبحة الأولى', description: 'أسئمة على تسبحة نصف الليل', subject: 'hymns', groupId: 'chorus_11', active: true, createdBy: 'u_assist', createdByName: 'بيشوي رمزي', startDate: dt(-7), endDate: dt(7), timeLimitMinutes: 15, passingPercentage: 60, pointsReward: 100, shuffleQuestions: true, showResultsImmediately: true, showCorrectAnswers: true, allowRetake: false, totalPoints: 250, questions: [
        { id: 'q1', type: 'single_choice', prompt: 'كم مرة يتكرر "كيرياليسون" في التسبحة؟', options: [{ id: 'o1', text: '12' }, { id: 'o2', text: '24' }, { id: 'o3', text: '41' }], correctOptionIds: ['o3'], points: 100, timerSeconds: 60 },
        { id: 'q2', type: 'true_false', prompt: 'التسبحة تُقال في صلاة نصف الليل', options: [{ id: 't', text: 'صح' }, { id: 'f', text: 'خطأ' }], correctOptionIds: ['t'], points: 50, timerSeconds: 45 },
        { id: 'q3', type: 'text_short', prompt: 'ما معنى "أوجاتيسون"؟', points: 100, timerSeconds: 90, explanation: 'معناها يا ملك السلام' },
      ] },
      q_history: { title: 'تاريخ الكنيسة — الشهداء', subject: 'patrology', groupId: 'chorus_11', active: false, createdBy: 'u_admin', createdByName: 'أبونا مينا', startDate: dt(-30), endDate: dt(-15), passingPercentage: 60, pointsReward: 50, totalPoints: 100, questions: [
        { id: 'q1', type: 'single_choice', prompt: 'في أي قرن استشهد القديس جاورجيوس؟', options: [{ id: 'o1', text: 'الثالث' }, { id: 'o2', text: 'الرابع' }], correctOptionIds: ['o2'], points: 100 },
      ] },
      q_coptic: { title: 'اللغة القبطية — مستوى متقدم', subject: 'coptic', groupId: 'chorus_11', active: true, createdBy: 'u_assist', startDate: dt(3), endDate: dt(17), passingPercentage: 70, pointsReward: 150, totalPoints: 200, questions: [
        { id: 'q1', type: 'single_choice', prompt: 'معنى "إم إبشويس"؟', options: [{ id: 'o1', text: 'في المسيح' }, { id: 'o2', text: 'يا المسيح' }], correctOptionIds: ['o1'], points: 200 },
      ] },
    },
    quiz_submissions: {
      q_history_u_mina: { quizId: 'q_history', deaconId: 'u_mina', score: 100, totalPoints: 100, percentage: 100, passed: true, pointsAwarded: true, submittedAt: dt(-20, 20), answers: { q1: 'o2' } },
    },
    study_materials: {
      sm_hymns: { groupId: 'all', subject: 'hymns', title: 'التسبحة الأولى', description: 'شرح كامل لتسبحة نصف الليل', audioUrl: '', content: 'شرح مبسط...', targetStage: 'beginner', createdBy: 'u_assist', createdByName: 'بيشوي رمزي', createdAt: dt(-60), order: 1 },
      sm_rituals: { groupId: 'all', subject: 'rituals', title: 'طقس القداس الإلهي', description: 'خطوات القداس بالتفصيل', content: '...', targetStage: 'intermediate', createdBy: 'u_chorus', createdAt: dt(-55), order: 2 },
      sm_coptic: { groupId: 'all', subject: 'coptic', title: 'قراءة القبطية', description: 'أساسيات النطق', content: '...', targetStage: 'beginner', createdBy: 'u_chorus', createdAt: dt(-50), order: 3 },
      sm_bible: { groupId: 'all', subject: 'bible', title: 'سفر المزامير', description: 'تسبيح داود النبي', content: '...', targetStage: 'advanced', createdBy: 'u_admin', createdAt: dt(-45), order: 4 },
      sm_creed: { groupId: 'all', subject: 'creed', title: 'قانون الإيمان', description: 'شرح قانون الإيمان', content: '...', targetStage: 'beginner', createdBy: 'u_assist', createdAt: dt(-40), order: 5 },
      sm_patrology: { groupId: 'all', subject: 'patrology', title: 'آباء الكنيسة', description: 'سير الآباء', content: '...', targetStage: 'intermediate', createdBy: 'u_admin', createdAt: dt(-35), order: 6 },
      sm_spiritual: { groupId: 'all', subject: 'spiritual', title: 'الروحيات', description: 'كلمات روحية للشباب', content: '...', targetStage: 'beginner', createdBy: 'u_admin', createdAt: dt(-30), order: 7 },
    },
    teams: { team_1: { name: 'فريق الملائكة', description: 'الفريق الأول', memberIds: ['u_mina', 'u_beshoy'], teamMonthlyPoints: 0, groupId: 'chorus_11' } },
    areas: { area_1: { name: 'منطقة البلد', description: 'المنطقة الأولى', groupId: 'chorus_11' } },
    home_visits: { hv1: { deaconId: 'u_abanoub', deaconName: 'أبانوب وليد', visitDate: date(-10), visitorId: 'u_assist', visitorName: 'بيشوي رمزي', notes: 'زيارة دورية', groupId: 'chorus_13' } },
    monthly_winners: {
      mw_last: { monthKey: monthKey(-1), groupId: 'chorus_11', declaredBy: 'الخورس الحادي عشر', declaredAt: dt(-20), top3: [
        { deaconId: 'u_mina', deaconName: 'مينا عبد الملك', rank: 1, totalPoints: 620 },
        { deaconId: 'u_beshoy', deaconName: 'بيشوي ثابت', rank: 2, totalPoints: 410 },
        { deaconId: 'u_kerlos', deaconName: 'كيرلس سمير', rank: 3, totalPoints: 90 },
      ] },
    },
    group_competitions: {
      comp1: { name: 'مسابقة الخوارس الشهرية', startDate: dt(-30), endDate: dt(12), participatingGroupIds: ['chorus_11', 'chorus_12'], scoringMode: 'sum', includedCategories: ['attendance', 'points'], categoryWeights: { attendance: 1, points: 1 }, active: true, finalizedAt: dt(-1), finalizedRankings: [
        { groupId: 'chorus_11', rank: 1, score: 910 },
        { groupId: 'chorus_12', rank: 2, score: 640 },
      ] },
      comp2: { name: 'مسابقة الألحان المفتوحة', description: 'مسابقة مفتوحة بين الخوارس الثلاثة على إتقان الألحان', startDate: dt(-10), participatingGroupIds: [], scoringMode: 'average_per_deacon', includedCategories: ['points'], categoryWeights: { points: 1 }, active: true },
    },
    group_competition_participants: {
      gcp1: { competitionId: 'comp1', groupId: 'chorus_11', score: 910, lastUpdated: dt(-1) },
      gcp2: { competitionId: 'comp1', groupId: 'chorus_12', score: 640, lastUpdated: dt(-1) },
      gcp3: { competitionId: 'comp2', groupId: 'chorus_11', score: 380, lastUpdated: dt(-2) },
      gcp4: { competitionId: 'comp2', groupId: 'chorus_12', score: 420, lastUpdated: dt(-2) },
      gcp5: { competitionId: 'comp2', groupId: 'chorus_13', score: 150, lastUpdated: dt(-2) },
    },
    registration_requests: {
      rr1: { deaconId: 'u_kerlos', deaconName: 'كيرلس سمير', activityTypeId: 'at_other', activityName: 'نشاط آخر', notes: 'طلب حضور نشاط الكورال', date: date(2), status: 'pending', groupId: 'chorus_11' },
      rr2: { fullName: 'كيرلس فايز', phone: '01098765432', grade: 'اللغة العربية', birthDate: date(-5840), area: 'منطقة البلد', notes: 'رغبة في الانضمام للخورس', status: 'pending', createdAt: dt(-4, 14) },
    },
    notifications_scheduled: { ns1: { title: 'إشعار صباح الخميس', body: 'تذكير بحضور الحصة', sendAt: dt(1, 8), sent: false, audience: 'deacons', specificUserId: '', colorTag: 'blue', groupId: 'chorus_11' } },
    recurring_notifications: { rn1: { title: 'تذكير التسبحة', body: 'اجتماع التسبحة يوم الجمعة', dayOfWeek: 5, time: '18:00', audience: 'deacons', colorTag: 'yellow', active: true, lastDispatchedWeekKey: isoWeek(-7), lastDispatchedAt: dt(-7, 18), createdAt: dt(-90), createdBy: 'u_assist', groupId: 'chorus_11' } },
    notifications: { n1: { title: 'بث عام', body: 'بداية المسابقة الشهرية', createdAt: dt(-30), createdBy: 'u_admin', audience: 'all', groupId: 'chorus_11' } },
    system_settings: { general_config: { subscriptionPoints: 300, afteqadCallPoints: 50, subscriptionAmount: 30, updatedAt: dt(-100), updatedBy: 'u_admin' } },
  };

  // ---- ≥30 points_log over 4 weeks + ≥20 attendance_records (looped) --------
  const deacons = ['u_mina', 'u_beshoy', 'u_filop', 'u_marco', 'u_yousef'];
  const activities = ['at_mass', 'at_class'];
  const names = { u_mina: 'مينا عبد الملك', u_beshoy: 'بيشوي ثابت', u_filop: 'فيلوباتير صبحي', u_marco: 'مرقس عادل', u_yousef: 'يوسف إبراهيم' };
  let n = 0;
  for (let w = 3; w >= 0; w--) {
    for (const uid of deacons) {
      for (const at of activities) {
        const day = -7 * w - (at === 'at_mass' ? 0 : 2);
        const d = date(day);
        const pts = at === 'at_mass' ? 100 : 80;
        collections.attendance_records[uid + '_' + at + '_' + d] = {
          deaconId: uid, activityTypeId: at, activityName: at === 'at_mass' ? 'القداس' : 'الحصة',
          date: dt(day, 8), monthKey: d.slice(0, 7), recordedBy: 'u_assist', recordedByName: 'بيشوي رمزي',
          status: 'confirmed', timestamp: dt(day, 8), groupId: uid.startsWith('u_fil') || uid === 'u_marco' || uid === 'u_yousef' ? 'chorus_12' : 'chorus_11',
        };
        collections.points_log['att_pt_' + uid + '_' + at + '_' + d] = {
          deaconId: uid, reason: 'حضور ' + (at === 'at_mass' ? 'القداس' : 'الحصة'), points: pts,
          date: dt(day, 8), addedBy: 'u_assist', addedByName: 'بيشوي رمزي', monthKey: d.slice(0, 7),
          activityTypeId: at, groupId: collections.attendance_records[uid + '_' + at + '_' + d].groupId, source: 'attendance',
        };
        n++;
      }
    }
  }
  collections.points_log['afteqad_reward_afq1_u_mina'] = { deaconId: 'u_mina', reason: 'مكافأة اتصال أفإقاد', points: 50, date: dt(-2, 18), addedBy: 'u_assist', monthKey: date(0).slice(0, 7), activityTypeId: 'manual', afteqadAssignmentId: 'afq1', groupId: 'chorus_11', source: 'afteqad' };
  collections.points_log['sub_points_u_mina_' + monthKey(0)] = { deaconId: 'u_mina', reason: 'الاشتراك الشهري', points: 300, date: dt(-5, 10), addedBy: 'u_assist', monthKey: monthKey(0), activityTypeId: 'subscription', groupId: 'chorus_11', source: 'subscription' };
  collections.points_log['manual_pt_1'] = { deaconId: 'u_kerlos', reason: 'مشاركة في Cleaning day', points: 15, date: dt(-9, 17), addedBy: 'u_assist', addedByName: 'بيشوي رمزي', monthKey: date(-9).slice(0, 7), activityTypeId: 'manual', groupId: 'chorus_11', source: 'manual' };

  // auth account registry (password 123456 for all)
  const authUsers = Object.values(U).map((u) => ({ uid: u.id, email: u.email, password: '123456' }));

  return { collections, authUsers, generated: { pointsLog: n } };
}
