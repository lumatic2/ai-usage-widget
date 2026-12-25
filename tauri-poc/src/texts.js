// The words of the widget and of its settings window. Panel names and the labels on
// the bars are the same in both languages.
const TEXTS = {
  en: {
    'button.settings': 'Settings',
    nothing: 'Nothing to show. See the settings',
    'button.hide': 'Hide – its icon at the end of the taskbar (maybe behind ^) brings it back',
    'codex.notConfigured': 'not configured',
    'codex.runCli': 'run codex CLI',
    'codex.expired': 'session expired',
    'claude.notSignedIn': 'not signed in',
    'claude.expired': 'login expired',
    'claude.runCli': 'run Claude Code',
    'gemini.none': 'no quota data',
    'gemini.failed': 'quota unavailable',
    duration: (d, h, m) => (d > 0 ? `${d}d ${h}h` : h > 0 ? `${h}h ${m}m` : `${m}m`),
    reset: (left) => `reset ${left}`,
    resetAt: (time) => `Resets ${time}`,
    age: (age) => `${age} ago`,
    'pc.noReading': 'no reading',
    'pc.waiting': (n, longest) => `${n} waiting for memory · ${longest}`,
    'pc.gpu': (temperature, load) => `Temperature ${temperature}, load ${load}`,

    'firstRun.title': 'Fuel Light — first run',
    'firstRun.lede': 'This widget reads your local AI usage data.',
    'firstRun.detailIntro': 'On every refresh it reads:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex login)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code> (Claude Code login)',
    'firstRun.itemOrca': 'if Orca is installed: which account it has selected, and that account\'s login',
    'firstRun.detailPromise': 'They are used only to ask Anthropic and OpenAI for your limits, and never sent anywhere else. The widget keeps no copy of them. It renews an expired Codex login in place.',
    'firstRun.quit': 'Quit',
    'firstRun.continue': 'Continue',
    'firstRun.panelsTitle': 'Which panels?',
    'firstRun.panelsDetail': 'You can change this later: the gear on the widget opens the settings.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude only',
    'firstRun.codexOnly': 'Codex only',

    'settings.shown': 'Shown on the widget',
    'settings.fiveHour': '5-hour',
    'settings.weekly': 'Weekly',
    'settings.models': 'Per model',
    'settings.ram': 'RAM',
    'settings.waiting': 'Waiting tasks',
    'settings.pcUsers': 'Biggest users of the PC',
    'settings.none': 'Off',
    'settings.alsoShown': 'Also show',
    'settings.account': 'Account',
    'settings.reset': 'Time to reset',
    'settings.look': 'Look',
    'settings.numbers': 'Numbers',
    'settings.used': 'Used',
    'settings.left': 'Left',
    'settings.size': 'Size',
    'settings.small': 'Small',
    'settings.medium': 'Medium',
    'settings.large': 'Large',
    'settings.xlarge': 'X-Large',
    'settings.language': 'Language',
    'settings.onTop': 'Always on top of other windows',
    'settings.general': 'Account and start',
    'settings.claudeAccount': 'Claude account',
    'settings.sourceAuto': 'Auto (selected in Orca)',
    'settings.sourceCli': 'Claude Code login',
    'settings.startup': 'Start with Windows',
    'settings.quit': 'Quit widget'
  },
  ko: {
    'button.settings': '설정',
    nothing: '보일 것이 없습니다. 설정에서 고르세요',
    'button.hide': '숨기기 – 작업 표시줄 끝의 아이콘(안 보이면 ^ 안)을 누르면 다시 나옵니다',
    'codex.notConfigured': '미설정',
    'codex.runCli': 'codex CLI 실행',
    'codex.expired': '세션 만료',
    'claude.notSignedIn': '로그인 필요',
    'claude.expired': '로그인 만료',
    'claude.runCli': 'Claude Code 실행',
    'gemini.none': '한도 정보 없음',
    'gemini.failed': '한도를 읽지 못함',
    duration: (d, h, m) => (d > 0 ? `${d}일 ${h}시간` : h > 0 ? `${h}시간 ${m}분` : `${m}분`),
    reset: (left) => `리셋 ${left}`,
    resetAt: (time) => `${time}에 리셋`,
    age: (age) => `${age} 전`,
    'pc.noReading': '측정 없음',
    'pc.waiting': (n, longest) => `메모리 기다리는 작업 ${n}개 · ${longest}`,
    'pc.gpu': (temperature, load) => `온도 ${temperature}, 사용률 ${load}`,

    'firstRun.title': 'Fuel Light — 첫 실행',
    'firstRun.lede': '이 위젯은 로컬 AI 사용량 데이터를 읽습니다.',
    'firstRun.detailIntro': '갱신할 때마다 다음을 읽습니다:',
    'firstRun.itemCodex': '<code>~/.codex/auth.json</code> (Codex 로그인)',
    'firstRun.itemClaude': '<code>~/.claude/.credentials.json</code> (Claude Code 로그인)',
    'firstRun.itemOrca': 'Orca가 설치돼 있으면 선택된 계정과 그 계정의 로그인',
    'firstRun.detailPromise': '이 로그인은 Anthropic과 OpenAI에 한도를 물을 때만 쓰고, 다른 곳으로 보내지 않습니다. 위젯이 따로 저장하지도 않습니다. 만료된 Codex 로그인은 원래 파일에서 갱신합니다.',
    'firstRun.quit': '종료',
    'firstRun.continue': '계속',
    'firstRun.panelsTitle': '어떤 패널을 보여드릴까요?',
    'firstRun.panelsDetail': '나중에 위젯의 톱니 아이콘을 눌러 바꿀 수 있습니다.',
    'firstRun.bothPanels': 'Claude + Codex',
    'firstRun.claudeOnly': 'Claude만',
    'firstRun.codexOnly': 'Codex만',

    'settings.shown': '위젯에 보일 것',
    'settings.fiveHour': '5시간',
    'settings.weekly': '주간',
    'settings.models': '모델별',
    'settings.ram': '램',
    'settings.waiting': '기다리는 작업',
    'settings.pcUsers': 'PC를 많이 쓰는 곳',
    'settings.none': '안 보기',
    'settings.alsoShown': '함께 보일 것',
    'settings.account': '계정',
    'settings.reset': '리셋까지 남은 시간',
    'settings.look': '모양',
    'settings.numbers': '숫자',
    'settings.used': '쓴 만큼',
    'settings.left': '남은 만큼',
    'settings.size': '크기',
    'settings.small': '작게',
    'settings.medium': '보통',
    'settings.large': '크게',
    'settings.xlarge': '아주 크게',
    'settings.language': '언어',
    'settings.onTop': '항상 다른 창 위에',
    'settings.general': '계정과 시작',
    'settings.claudeAccount': 'Claude 계정',
    'settings.sourceAuto': '자동 (Orca에서 고른 계정)',
    'settings.sourceCli': 'Claude Code 로그인',
    'settings.startup': 'Windows와 함께 시작',
    'settings.quit': '위젯 끄기'
  }
};

let language = 'en';

function t(key, ...values) {
  const text = TEXTS[language][key];
  return typeof text === 'function' ? text(...values) : text;
}

// Also fills in the words of the page itself.
function setLanguage(next) {
  language = next in TEXTS ? next : 'en';
  document.documentElement.lang = language;
  for (const element of document.querySelectorAll('[data-text]')) element.textContent = t(element.dataset.text);
  for (const element of document.querySelectorAll('[data-html]')) element.innerHTML = t(element.dataset.html);
  for (const element of document.querySelectorAll('[data-title]')) {
    element.title = t(element.dataset.title);
    element.setAttribute('aria-label', element.title);
  }
}
